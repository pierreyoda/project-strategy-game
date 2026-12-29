//! The default AI's economy: what it builds and raises, on the land it has, with what it holds.

mod common;

use asterra_core::{
    game::{
        ai::ControllerSlot,
        commands::GameCommand,
        events::GameEvent,
        journal::TurnChanges,
        rng::GameSeed,
        session::GameSession,
        state::{World, WorldMut},
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        districts::{District, DistrictRules, DistrictSite, DistrictTerms},
        effects::{Modifier, Stat},
        ids::{BuildingId, NationId, SettlementId, SimulationID, UnitId},
        market::{Good, MarketRules, Rate},
        military::{Unit, UnitTemplate},
        nations::Nation,
        outposts::OutpostLevel,
        people::{
            mayors::MayorRules,
            names::{Culture, LeaderNames},
            rules::PeopleRules,
            traits::{Trait, TraitKind},
        },
        resources::{
            Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit, ResourceQuantity,
        },
        roads::{self, planning::RoadRules},
        settlements::{
            DistrictCap, Settlement, SettlementLevel, SettlementLevels, SettlementStage,
        },
        strength::Recovery,
    },
};
use asterra_scripting::{ScriptEngine, ScriptKind, ScriptLimits, ScriptSource};

use common::{DEFAULT_AI, ai_modules};

const SEED: GameSeed = 20_261_103;

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// Its settlement stands here; the deposit, when there is one, in the ring it owns around it.
const SETTLEMENT: (i16, i16) = (8, 6);
const DEPOSIT: (i16, i16) = (9, 6);

/// An AI script of a single file, to look at a game with.
fn probe(source: &str) -> ScriptSource {
    ScriptSource::new("probe", ScriptKind::Ai, [("probe.rhai", source)])
}

fn level(
    credits: ResourceQuantity,
    turns: u16,
    upkeep: ResourceQuantity,
    made: (Resource, ResourceQuantity),
) -> BuildingLevel {
    BuildingLevel {
        cost: [(Resource::Credits, credits)].into(),
        turns,
        maintenance: [(Resource::Credits, upkeep)].into(),
        production: [made].into(),
        housing: 0,
        stores: Default::default(),
        outpost: None,
        sprite: String::new(),
    }
}

/// An AI script, with the modules it may import.
fn with_modules(script: ScriptSource) -> Vec<ScriptSource> {
    ai_modules().into_iter().chain([script]).collect()
}

/// `level`, drawing `demand` electricity on top of its upkeep.
fn drawing(demand: ResourceQuantity, mut level: BuildingLevel) -> BuildingLevel {
    if demand > 0 {
        level.maintenance.insert(Resource::Electricity, demand);
    }
    level
}

struct Game {
    session: GameSession,
    ai: NationId,
    scout: UnitId,
}

/// A unit of food feeds 100 people, who grow by a tenth a turn. Without any people, as in most games
/// here, it changes nothing.
const PEOPLE: PeopleRules = PeopleRules {
    per_food: 100,
    per_water: 0,
    per_credit: 0,
    growth: 10,
    leaving: 5,
    fewest: 1,
    district_housing: 0,
    founders: 0,
};

/// Districts at 100 credits each, laid out in a turn.
#[derive(Debug)]
struct FlatDistricts;

impl DistrictRules for FlatDistricts {
    fn terms(&self, _: &DistrictSite) -> Result<DistrictTerms, String> {
        Ok(DistrictTerms {
            cost: [(Resource::Credits, 100)].into(),
            turns: 1,
        })
    }
}

/// `game_with`, the ring laid out as districts.
fn game(credits: ResourceQuantity, deposit: bool) -> Game {
    game_with(credits, deposit, true)
}

/// `powered_game` where nothing draws electricity and there is none without a plant.
fn game_with(credits: ResourceQuantity, deposit: bool, laid_out: bool) -> Game {
    powered_game(credits, deposit, laid_out, 0, 0)
}

/// The player in the north-west; the scripted nation in the south-east, settled at `SETTLEMENT` with
/// the ring around it its own - and laid out as districts if asked - a scout, and `credits`; and a
/// metals deposit at `DEPOSIT` if asked.
///
/// A mine is built in 2 turns for 100 credits and raised to level 2 in 1 for 150, upkeep 1 then 2;
/// a plant is built in 1 for 300, upkeep 1; a district is laid out in 1 for 100. A mine draws `draw`
/// electricity per level, a plant makes 2, and the scripted nation has `base` without one.
fn powered_game(
    credits: ResourceQuantity,
    deposit: bool,
    laid_out: bool,
    draw: ResourceQuantity,
    base: ResourceQuantity,
) -> Game {
    game_offering(credits, deposit, laid_out, draw, base, vec![], None)
}

/// `powered_game` whose scenario offers `more` buildings, the scripted nation holding 100 of a
/// resource and making `income` of it every turn.
fn game_offering(
    credits: ResourceQuantity,
    deposit: bool,
    laid_out: bool,
    draw: ResourceQuantity,
    base: ResourceQuantity,
    more: Vec<BuildingTemplate>,
    income: Option<(Resource, ResourceQuantity)>,
) -> Game {
    let untouched = |_: &mut WorldMut<'_>, _: SettlementId| {};
    game_set_up(
        credits,
        deposit.then_some(DEPOSIT),
        laid_out,
        (draw, base),
        more,
        income,
        SettlementLevels::default(),
        untouched,
    )
}

/// `game_offering` with a table of what settlements take and have at each level, and whatever `set_up`
/// makes of the scripted nation's foothold before the game starts. `power` is what a mine draws, then
/// what the nation has.
#[allow(clippy::too_many_arguments)]
fn game_set_up(
    credits: ResourceQuantity,
    deposit: Option<(i16, i16)>,
    laid_out: bool,
    (draw, base): (ResourceQuantity, ResourceQuantity),
    more: Vec<BuildingTemplate>,
    income: Option<(Resource, ResourceQuantity)>,
    levels: SettlementLevels,
    set_up: impl FnOnce(&mut WorldMut<'_>, SettlementId),
) -> Game {
    game_ruled_by(
        |_| {},
        credits,
        deposit,
        laid_out,
        (draw, base),
        more,
        income,
        levels,
        set_up,
    )
}

/// `game_set_up` in a scenario with more `rules`: roads to lay, or a market.
#[allow(clippy::too_many_arguments)]
fn game_ruled_by(
    rules: impl FnOnce(&mut World),
    credits: ResourceQuantity,
    deposit: Option<(i16, i16)>,
    laid_out: bool,
    (draw, base): (ResourceQuantity, ResourceQuantity),
    more: Vec<BuildingTemplate>,
    income: Option<(Resource, ResourceQuantity)>,
    levels: SettlementLevels,
    set_up: impl FnOnce(&mut WorldMut<'_>, SettlementId),
) -> Game {
    let shape = RectangularHexMapShape::new(12, 10);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let scout = UnitTemplate::new(
        SimulationID::new_abstract_id("scout"),
        "scout".to_string(),
        2,
        1,
        4,
        Recovery::All,
    );
    world.register_building_template(BuildingTemplate::new(
        SimulationID::new_abstract_id("mine"),
        "mine".to_string(),
        Some(Resource::Metals),
        vec![
            drawing(draw, level(100, 2, 1, (Resource::Metals, 4))),
            drawing(2 * draw, level(150, 1, 2, (Resource::Metals, 6))),
        ],
    ));
    world.register_building_template(BuildingTemplate::new(
        SimulationID::new_abstract_id("plant"),
        "plant".to_string(),
        None,
        vec![level(300, 1, 1, (Resource::Electricity, 2))],
    ));
    for template in more {
        world.register_building_template(template);
    }

    let player = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("player"),
        "Player".to_string(),
    ));
    let ai = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("scripted"),
        "Scripted".to_string(),
    ));
    world.place_unit(Unit::recruit(&scout, player, at(1, 1)));
    let scripted_scout = world.place_unit(Unit::recruit(&scout, ai, at(7, 7)));
    if let Some((col, row)) = deposit {
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 500);
        world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(col, row),
            stock,
            600,
        ));
    }

    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    let settled = at(SETTLEMENT.0, SETTLEMENT.1);
    let foothold = gate.insert_settlement(Settlement::found("Foothold".to_string(), ai, settled));
    let ring: Vec<CubeCoords> = gate
        .world()
        .tiles_within(settled, 1)
        .into_iter()
        .filter_map(|index| gate.world().tile_coords(index))
        .collect();
    for coords in ring {
        let ground = gate.tile_mut(coords).unwrap().artificial_mut();
        ground.set_owner(Some(ai));
        if laid_out && coords != settled {
            ground.set_district(Some(District::laid_out(foothold)));
        }
    }
    let nation = gate.nation_mut(ai).unwrap();
    nation.set_power_supply(base);
    nation.resources_mut().replenish(Resource::Credits, credits);
    if let Some((resource, income)) = income {
        nation.resources_mut().replenish(resource, 100);
        nation.resources_mut().set_income(resource, income);
    }
    set_up(&mut gate, foothold);

    rules(&mut world);
    world.set_settlement_levels(levels);
    world.set_people_rules(PEOPLE);
    world.register_unit_template(scout);
    world.set_district_rules(Box::new(FlatDistricts));
    let mut session = GameSession::new(world, SEED, player);
    let engine = ScriptEngine::load_with(
        &with_modules(ScriptSource::new(
            "default_ai",
            ScriptKind::Ai,
            DEFAULT_AI.iter().copied(),
        )),
        ScriptLimits::default(),
    )
    .expect("the default AI loads");
    session.set_controller(
        ai,
        ControllerSlot::Ai(Box::new(engine.controller_for(ai, SEED).unwrap())),
    );
    session.drain_events();
    Game {
        session,
        ai,
        scout: scripted_scout,
    }
}

/// Resolve a whole turn, and hand back what happened during it.
fn end_turn(session: &mut GameSession) -> Vec<GameEvent> {
    session.begin_turn().expect("the player has no buildings");
    for _ in 0..256 {
        if let TurnProgress::Done { .. } = session.step(StepBudget::default()) {
            return session.drain_events();
        }
    }
    panic!("the turn never finished");
}

/// What the scripted nation ordered in a turn: `("construct", building)` or `("upgrade", building)`.
fn ordered(ai: NationId, events: &[GameEvent]) -> Vec<(&'static str, BuildingId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::ConstructionStarted {
                nation, building, ..
            } if nation == ai => Some(("construct", building)),
            GameEvent::UpgradeStarted {
                nation, building, ..
            } if nation == ai => Some(("upgrade", building)),
            _ => None,
        })
        .collect()
}

fn template_of(session: &GameSession, building: BuildingId) -> String {
    format!(
        "{}",
        session
            .world()
            .buildings()
            .get(building)
            .unwrap()
            .template()
    )
}

fn tile_of(session: &GameSession, building: BuildingId) -> CubeCoords {
    session
        .world()
        .buildings()
        .get(building)
        .unwrap()
        .position()
}

#[test]
fn test_it_builds_a_mine_on_its_deposit_once_it_can_keep_it_up() {
    // 100 for the mine, and 10 turns of its upkeep of 1 to keep in hand: 110
    let Game {
        mut session, ai, ..
    } = game(109, true);
    assert!(
        ordered(ai, &end_turn(&mut session)).is_empty(),
        "one credit short"
    );

    let Game {
        mut session, ai, ..
    } = game(110, true);
    let orders = ordered(ai, &end_turn(&mut session));
    let [("construct", mine)] = orders.as_slice() else {
        panic!("a construction, got {orders:?}");
    };
    assert_eq!(template_of(&session, *mine), "abstract:mine");
    assert_eq!(
        tile_of(&session, *mine),
        at(DEPOSIT.0, DEPOSIT.1),
        "on its deposit"
    );
}

#[test]
fn test_it_runs_one_works_at_a_time_raising_what_it_has_first() {
    let Game {
        mut session,
        ai,
        scout,
    } = game(10_000, true);
    let start = session.world().units().get(scout).unwrap().position();

    // turn 1: the mine is ordered, and its first turn of works passes
    let orders = ordered(ai, &end_turn(&mut session));
    let [("construct", mine)] = orders.as_slice() else {
        panic!("the mine first, got {orders:?}");
    };
    let mine = *mine;
    assert_eq!(template_of(&session, mine), "abstract:mine");
    assert_ne!(
        session.world().units().get(scout).unwrap().position(),
        start,
        "and its scout still scouts"
    );

    // turn 2: its works are under way, so nothing else starts; they complete
    assert!(ordered(ai, &end_turn(&mut session)).is_empty());
    assert_eq!(session.world().buildings().get(mine).unwrap().level(), 1);

    // turn 3: raising the mine comes before building anything new
    assert_eq!(ordered(ai, &end_turn(&mut session)), [("upgrade", mine)]);
    assert_eq!(session.world().buildings().get(mine).unwrap().level(), 2);

    // turn 4: the mine at its last level, a plant on free land - not the settlement's tile
    let orders = ordered(ai, &end_turn(&mut session));
    let [("construct", plant)] = orders.as_slice() else {
        panic!("a plant, got {orders:?}");
    };
    assert_eq!(template_of(&session, *plant), "abstract:plant");
    let site = tile_of(&session, *plant);
    assert!(site != at(SETTLEMENT.0, SETTLEMENT.1) && site != at(DEPOSIT.0, DEPOSIT.1));
}

#[test]
fn test_without_a_deposit_of_its_own_it_builds_what_needs_none() {
    let Game {
        mut session, ai, ..
    } = game(10_000, false);

    let orders = ordered(ai, &end_turn(&mut session));
    let [("construct", plant)] = orders.as_slice() else {
        panic!("a plant, got {orders:?}");
    };
    assert_eq!(template_of(&session, *plant), "abstract:plant");
    let site = tile_of(&session, *plant);
    let owner = session.world().tile(site).unwrap().artificial().owner();
    assert_eq!(owner, Some(ai), "on its own land");
    assert_ne!(site, at(SETTLEMENT.0, SETTLEMENT.1));
}

/// What the scripted nation ordered over `turns` turns, by template: `"construct mine"`.
fn orders_over(session: &mut GameSession, ai: NationId, turns: usize) -> Vec<String> {
    let mut orders = Vec::new();
    for _ in 0..turns {
        let events = end_turn(session);
        for (order, building) in ordered(ai, &events) {
            let template = template_of(session, building);
            orders.push(format!(
                "{order} {}",
                template.trim_start_matches("abstract:")
            ));
        }
    }
    orders
}

#[test]
fn test_it_builds_a_plant_before_a_mine_it_could_not_power() {
    let Game {
        mut session, ai, ..
    } = powered_game(10_000, true, true, 1, 0);
    // the plant's 2 are enough for the mine, then for its second level
    assert_eq!(
        orders_over(&mut session, ai, 4),
        ["construct plant", "construct mine", "upgrade mine"]
    );
}

#[test]
fn test_it_builds_a_mine_it_can_power_without_holding_any_electricity() {
    let Game {
        mut session, ai, ..
    } = powered_game(10_000, true, true, 1, 1);
    // its last unit goes to the mine: raising it takes a plant first
    assert_eq!(
        orders_over(&mut session, ai, 4),
        ["construct mine", "construct plant", "upgrade mine"]
    );
}

fn on_a_district(id: &str, level: BuildingLevel) -> BuildingTemplate {
    BuildingTemplate::new(
        SimulationID::new_abstract_id(id),
        id.to_string(),
        None,
        vec![level],
    )
}

/// A workshop and a recycling plant, built in a turn for 100 credits and drawing 1 electricity each.
fn industries() -> Vec<BuildingTemplate> {
    vec![
        on_a_district(
            "workshop",
            drawing(1, level(100, 1, 1, (Resource::Credits, 5))),
        ),
        on_a_district(
            "recycling_plant",
            drawing(1, level(100, 1, 1, (Resource::Metals, 3))),
        ),
    ]
}

/// A plant burning 2 oil a turn for 5 electricity, built in a turn for 300 credits: a better one than
/// the plant every game here offers.
fn oil_plant() -> BuildingTemplate {
    let mut level = level(300, 1, 1, (Resource::Electricity, 5));
    level.maintenance.insert(Resource::Oil, 2);
    on_a_district("oil_plant", level)
}

#[test]
fn test_with_electricity_to_spare_it_builds_what_uses_it_what_earns_credits_first() {
    let Game {
        mut session, ai, ..
    } = game_offering(10_000, false, true, 0, 2, industries(), None);
    // and a plant only once there is none left for the next one
    assert_eq!(
        orders_over(&mut session, ai, 4),
        [
            "construct workshop",
            "construct recycling_plant",
            "construct plant",
            "construct workshop"
        ]
    );
}

#[test]
fn test_it_builds_one_of_each_before_it_raises_any() {
    let Game {
        mut session, ai, ..
    } = game_offering(10_000, true, true, 1, 10, industries(), None);
    // the mine takes two turns
    assert_eq!(
        orders_over(&mut session, ai, 5),
        [
            "construct mine",
            "construct workshop",
            "construct recycling_plant",
            "upgrade mine"
        ]
    );
}

#[test]
fn test_short_of_electricity_it_builds_a_plant_first() {
    let Game {
        mut session, ai, ..
    } = game_offering(10_000, false, true, 0, 0, industries(), None);
    assert_eq!(
        orders_over(&mut session, ai, 2),
        ["construct plant", "construct workshop"]
    );
}

#[test]
fn test_it_builds_the_strongest_plant_its_income_can_feed() {
    for (oil, plant) in [
        (None, "construct plant"),
        // it would burn what is in stock, then go out
        (Some((Resource::Oil, 1)), "construct plant"),
        (Some((Resource::Oil, 2)), "construct oil_plant"),
    ] {
        let mut offered = industries();
        offered.push(oil_plant());
        let Game {
            mut session, ai, ..
        } = game_offering(10_000, false, true, 0, 0, offered, oil);
        assert_eq!(orders_over(&mut session, ai, 1), [plant], "{oil:?}");
    }
}

#[test]
fn test_it_reads_its_power_and_switches_its_buildings() {
    let Game {
        mut session, ai, ..
    } = powered_game(10_000, true, true, 2, 3);
    // the default AI's mine, built over two turns
    assert_eq!(orders_over(&mut session, ai, 2), ["construct mine"]);
    let engine = ScriptEngine::load(&[probe(
        r#"
            fn plan(view, orders, rng) {
                let power = view.power;
                let mine = view.buildings[0];
                print(`${power.supply} ${power.demand} ${power.balance} ${power.coming} ${mine.switched_off}`);
                if view.turn == 3 {
                    orders.upgrade_building(mine.id);
                    orders.switch_buildings([mine.id], false);
                } else if view.turn == 4 {
                    orders.switch_buildings([mine.id], true);
                } else {
                    orders.switch_buildings(["the mine"], true);
                }
            }
        "#,
    )])
    .unwrap();
    session.set_controller(
        ai,
        ControllerSlot::Ai(Box::new(engine.controller_for(ai, SEED).unwrap())),
    );
    let mut said = Vec::new();
    for _ in 0..3 {
        said.extend(
            end_turn(&mut session)
                .into_iter()
                .filter_map(|event| match event {
                    GameEvent::ControllerLog { message, .. } => Some(message),
                    _ => None,
                }),
        );
    }
    assert_eq!(said[0], "3 2 1 0 false");
    assert_eq!(said[1], "3 0 3 0 true", "off, it draws nothing");
    assert_eq!(said[2], "3 4 -1 0 false", "raised meanwhile, and short");
    assert!(
        said[3].contains("a building is told by its ID, got the mine"),
        "{}",
        said[3]
    );
}

#[test]
fn test_it_sees_its_economy_as_its_nation_knows_it() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`territory ${view.territory.len()}`);
            print(`deposit ${view.deposit(axial(0, 0))}`);
            let deposit = view.deposit(offset(9, 6));
            print(`metals ${deposit.resource} ${deposit.level} ${deposit.stock}`);
            print(`credits ${view.stockpile.credits}`);
            let ids = [];
            for template in view.templates { ids.push(template.id); }
            print(`templates ${ids}`);
            let mine = view.templates[0];
            print(`mine ${mine.deposit} ${mine.levels[1].cost.credits} ${mine.levels[1].turns}`);
            print(`buildings ${view.buildings.len()}`);
            let foothold = view.settlements[0];
            let terms = foothold.district_terms;
            print(`districts ${foothold.districts.len()} ${foothold.districts[0].works} ${terms.cost.credits} ${terms.turns}`);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(500, true);
    let engine = ScriptEngine::load(&[probe(script)]).unwrap();
    session.set_controller(
        ai,
        ControllerSlot::Ai(Box::new(engine.controller_for(ai, SEED).unwrap())),
    );

    let said: Vec<String> = end_turn(&mut session)
        .into_iter()
        .filter_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [
            "territory 7",
            // the player's corner: never explored, so no deposit it knows of
            "deposit ",
            "metals metals 3 500",
            "credits 500",
            "templates [\"mine\", \"plant\"]",
            "mine metals 150 1",
            "buildings 0",
            // its whole ring, all laid out; the next would cost 100 and take a turn
            "districts 6  100 1",
        ]
    );
}

#[test]
fn test_without_a_free_district_it_lays_one_out_then_builds_on_it() {
    let Game {
        mut session, ai, ..
    } = game_with(10_000, false, false);
    let foothold = session.world().settlements().ids().next().unwrap();

    // turn 1: nowhere to build its plant, so it lays a district out, which takes the turn
    let events = end_turn(&mut session);
    assert!(ordered(ai, &events).is_empty(), "nothing built yet");
    assert!(events.contains(&GameEvent::Log {
        nation: Some(ai),
        message: "Foothold lays out a district.".to_string(),
    }));
    let districts = session.world().districts_of(foothold);
    let [(site, district)] = districts.as_slice() else {
        panic!("one district, got {districts:?}");
    };
    assert!(district.is_laid_out());
    let site = *site;

    // turn 2: the plant goes on it
    let orders = ordered(ai, &end_turn(&mut session));
    let [("construct", plant)] = orders.as_slice() else {
        panic!("a plant, got {orders:?}");
    };
    assert_eq!(template_of(&session, *plant), "abstract:plant");
    assert_eq!(tile_of(&session, *plant), site);
}

#[test]
fn test_with_the_tiles_next_to_it_built_on_it_goes_on_to_those_around_them_and_no_further() {
    let Game { mut session, .. } = game_with(20_000, false, false);
    let foothold = session.world().settlements().ids().next().unwrap();
    let rings = |session: &GameSession| {
        let world = session.world();
        let districts = world.districts_of(foothold);
        let around = |ring| {
            districts
                .iter()
                .filter(|(tile, _)| {
                    world
                        .shape()
                        .distance(at(SETTLEMENT.0, SETTLEMENT.1), *tile)
                        == ring
                })
                .count()
        };
        (around(1), around(2), districts.len())
    };
    // one works at a time: a district, then the plant that stands on it
    for turn in 0..50 {
        let events = end_turn(&mut session);
        let refused = events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }));
        assert!(!refused, "turn {turn}: {events:?}");
        let (next_to_it, around_those, all) = rings(&session);
        assert!(around_those == 0 || next_to_it == 6, "turn {turn}");
        assert_eq!(all, next_to_it + around_those, "turn {turn}");
    }
    assert_eq!(rings(&session), (6, 12, 18));
}

#[test]
fn test_its_income_is_what_the_turn_does_to_its_stockpile_buildings_and_all() {
    // the default AI builds its mine on turn 1 out of 110 credits; it works from turn 3
    let Game {
        mut session, ai, ..
    } = game(110, true);
    end_turn(&mut session);
    end_turn(&mut session);
    let engine = ScriptEngine::load(&[probe(
        r#"
            fn plan(view, orders, rng) {
                print(`income ${view.income.metals} ${view.income.credits} ${view.income.food}`);
                print(`stockpile ${view.stockpile.metals} ${view.stockpile.credits}`);
            }
        "#,
    )])
    .unwrap();
    session.set_controller(
        ai,
        ControllerSlot::Ai(Box::new(engine.controller_for(ai, SEED).unwrap())),
    );

    let said: Vec<String> = end_turn(&mut session)
        .into_iter()
        .filter_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [
            // the mine's 4 metals and its credit of upkeep; nothing changes food, so it is not in
            "income 4 -1 ",
            // no metals held yet: the mine has not made any
            "stockpile  10",
        ]
    );
    let stockpile = session.world().nations().get(ai).unwrap().resources();
    assert_eq!(
        (
            stockpile.quantity_of(Resource::Metals),
            stockpile.quantity_of(Resource::Credits)
        ),
        (4, 9),
        "as foretold"
    );
}

/// The industries, and `more`.
fn industries_and(more: BuildingTemplate) -> Vec<BuildingTemplate> {
    let mut offered = industries();
    offered.push(more);
    offered
}

/// A farm, built in a turn for 100 credits and making 5 food.
fn farm() -> BuildingTemplate {
    on_a_district("farm", level(100, 1, 1, (Resource::Food, 5)))
}

/// Homes for 500 people, built in a turn for 100 credits.
fn habitat() -> BuildingTemplate {
    let mut level = level(100, 1, 1, (Resource::Food, 0));
    level.production.clear();
    level.housing = 500;
    on_a_district("habitat", level)
}

/// A foothold of at most `districts` districts and `housing` people, and a colony without limits for
/// those of 200 people, at 300 credits and 2 turns.
fn levels(districts: u8, housing: u32) -> SettlementLevels {
    SettlementLevels::new(vec![
        SettlementLevel {
            districts: DistrictCap::flat(districts),
            housing,
            ..SettlementLevel::default()
        },
        SettlementLevel {
            people: 200,
            cost: [(Resource::Credits, 300)].into(),
            turns: 2,
            ..SettlementLevel::default()
        },
    ])
}

/// 100 people in the foothold.
fn a_hundred_people(gate: &mut WorldMut<'_>, foothold: SettlementId) {
    gate.set_population(foothold, 100);
}

/// 200 people in the foothold, as many as the colony takes, with food in stock for the whole of a test:
/// they stay, but have none to grow on.
fn enough_people(gate: &mut WorldMut<'_>, foothold: SettlementId) {
    gate.set_population(foothold, 200);
    let ai = gate.world().settlements().get(foothold).unwrap().owner();
    let nation = gate.nation_mut(ai).unwrap();
    nation.resources_mut().replenish(Resource::Food, 1_000);
}

/// A building of the scripted nation's at level 1, on a district of its ring.
fn standing(gate: &mut WorldMut<'_>, foothold: SettlementId, id: &str) -> BuildingId {
    let site = at(7, 6);
    let ai = gate.world().settlements().get(foothold).unwrap().owner();
    let ground = gate.tile_mut(site).unwrap().artificial_mut();
    ground.set_district(Some(District::laid_out(foothold)));
    let template = SimulationID::new_abstract_id(id);
    let mut building = Building::order(template, ai, foothold, site, 1);
    building.advance_works();
    gate.insert_building(building)
}

/// What the scripted nation's foothold is, past the start of the game.
fn stage_of(session: &GameSession) -> SettlementStage {
    let settlements = session.world().settlements();
    settlements.iter().next().unwrap().1.stage()
}

#[test]
fn test_it_builds_what_keeps_its_people_from_growing_before_anything_else() {
    // a hundred people eat 1 food a turn: with 1 coming in there is none to grow on
    for (food, first) in [(1, "construct farm"), (9, "construct workshop")] {
        let Game {
            mut session, ai, ..
        } = game_set_up(
            10_000,
            None,
            true,
            (0, 5),
            industries_and(farm()),
            Some((Resource::Food, food)),
            SettlementLevels::default(),
            a_hundred_people,
        );
        assert_eq!(orders_over(&mut session, ai, 1), [first], "{food} food");
    }

    // housing, once the foothold is full and its districts could never house a colony's worth
    let Game {
        mut session, ai, ..
    } = game_set_up(
        10_000,
        None,
        true,
        (0, 5),
        industries_and(habitat()),
        Some((Resource::Food, 9)),
        levels(6, 100),
        a_hundred_people,
    );
    assert_eq!(orders_over(&mut session, ai, 1), ["construct habitat"]);
}

#[test]
fn test_it_keeps_its_last_district_for_a_farm() {
    let played = |offered: Vec<BuildingTemplate>| {
        let Game {
            mut session, ai, ..
        } = game_set_up(
            10_000,
            None,
            false,
            (0, 5),
            offered,
            Some((Resource::Food, 9)),
            levels(1, 1_000),
            a_hundred_people,
        );
        // before there are enough people for the colony, which has all the districts it wants
        orders_over(&mut session, ai, 3)
    };
    let workshop = || industries().swap_remove(0);
    assert_eq!(played(vec![workshop()]), ["construct workshop"]);
    assert!(played(vec![workshop(), farm()]).is_empty());
}

#[test]
fn test_an_industry_makes_room_for_what_its_people_want() {
    let mut workshop = None;
    let Game {
        mut session, ai, ..
    } = game_set_up(
        10_000,
        None,
        false,
        (0, 5),
        industries_and(farm()),
        Some((Resource::Food, 1)),
        levels(1, 1_000),
        |gate, foothold| {
            a_hundred_people(gate, foothold);
            workshop = Some(standing(gate, foothold, "workshop"));
        },
    );
    let events = end_turn(&mut session);
    let demolished = GameEvent::BuildingDemolished {
        nation: ai,
        building: workshop.unwrap(),
    };
    assert!(events.contains(&demolished), "got {events:?}");
    let orders = ordered(ai, &events);
    let [("construct", built)] = orders.as_slice() else {
        panic!("a farm in its place, got {orders:?}");
    };
    assert_eq!(template_of(&session, *built), "abstract:farm");
    assert_eq!(tile_of(&session, *built), at(7, 6));
}

#[test]
fn test_it_raises_its_settlement_once_enough_people_live_there() {
    let raised_after = |people: u32, credits: ResourceQuantity, turns: usize| {
        let Game { mut session, .. } = game_set_up(
            credits,
            None,
            true,
            (0, 0),
            vec![],
            Some((Resource::Food, 9)),
            levels(6, 1_000),
            |gate, foothold| gate.set_population(foothold, people),
        );
        for _ in 0..turns {
            end_turn(&mut session);
        }
        stage_of(&session)
    };
    // 2 turns of works, the first being the one it is ordered in
    assert_eq!(raised_after(200, 300, 1), SettlementStage::Foothold);
    assert_eq!(raised_after(200, 300, 2), SettlementStage::Colony);
    assert_eq!(raised_after(200, 299, 2), SettlementStage::Foothold);
    // 182, then 200 of them, a turn later
    assert_eq!(raised_after(182, 300, 2), SettlementStage::Foothold);
    assert_eq!(raised_after(182, 300, 3), SettlementStage::Colony);
}

#[test]
fn test_it_saves_up_for_its_settlement_rather_than_build() {
    // 250 credits and 20 more a turn: enough for a workshop now, and for the colony in 3 turns
    let Game {
        mut session, ai, ..
    } = game_set_up(
        150,
        None,
        true,
        (0, 5),
        industries(),
        Some((Resource::Credits, 20)),
        levels(6, 1_000),
        enough_people,
    );
    assert!(orders_over(&mut session, ai, 5).is_empty());
    assert_eq!(stage_of(&session), SettlementStage::Colony);
}

#[test]
fn test_it_switches_off_an_industry_its_next_level_would_come_sooner_without() {
    // the smelter uses up the 2 metals coming in, and the colony takes 50 more than the 100 it holds
    let mut smelter = level(100, 1, 0, (Resource::Credits, 5));
    smelter.maintenance = [(Resource::Metals, 2)].into();
    let mut table = levels(6, 1_000);
    let mut colony = table.of(SettlementStage::Colony).clone();
    colony.cost = [(Resource::Metals, 150)].into();
    table = SettlementLevels::new(vec![table.of(SettlementStage::Foothold).clone(), colony]);

    let mut works = None;
    let Game { mut session, .. } = game_set_up(
        0,
        None,
        true,
        (0, 5),
        vec![on_a_district("smelter", smelter)],
        Some((Resource::Metals, 2)),
        table,
        |gate, foothold| {
            enough_people(gate, foothold);
            works = Some(standing(gate, foothold, "smelter"));
        },
    );
    let smelter = works.unwrap();
    end_turn(&mut session);
    let is_off = |session: &GameSession| {
        let buildings = session.world().buildings();
        buildings.get(smelter).unwrap().switched_off()
    };
    assert!(is_off(&session));
    // 2 more a turn from then on: 25 turns, the colony is paid for, and it works again
    for _ in 0..30 {
        end_turn(&mut session);
    }
    assert_eq!(stage_of(&session), SettlementStage::Colony);
    assert!(!is_off(&session));
}

#[test]
fn test_it_pulls_down_a_mine_that_has_nothing_left_to_dig() {
    let mut mine = None;
    // on a district, where there never was a deposit: like one that ran out
    let Game { mut session, .. } = game_set_up(
        0,
        None,
        true,
        (0, 0),
        vec![],
        None,
        SettlementLevels::default(),
        |gate, foothold| mine = Some(standing(gate, foothold, "mine")),
    );
    end_turn(&mut session);
    let buildings = session.world().buildings();
    assert!(buildings.get(mine.unwrap()).is_none());
}

#[test]
fn test_it_sees_its_people_and_what_its_settlement_takes_next() {
    let script = r#"
        fn plan(view, orders, rng) {
            let foothold = view.settlements[0];
            print(`${foothold.stage} ${foothold.people} ${foothold.change} ${foothold.housing} ${foothold.wants} ${foothold.works}`);
            print(`${foothold.level.housing} ${foothold.level.districts.to} ${foothold.level.electricity}`);
            print(`${foothold.most_districts} ${foothold.more_districts_at} ${foothold.district_sites.len()}`);
            let next = foothold.next_level;
            if next != () {
                print(`${next.stage} ${next.people} ${next.cost.credits} ${next.turns} ${next.electricity}`);
                orders.upgrade_settlement(foothold.id);
            }
            print(`${foothold.district_housing} ${view.templates[0].levels[0].housing} ${view.buildings[0].settlement}`);
            orders.demolish_building(view.buildings[0].id);
        }
    "#;
    let mut standing_plant = None;
    let Game {
        mut session, ai, ..
    } = game_set_up(
        500,
        None,
        true,
        (0, 1),
        vec![habitat()],
        Some((Resource::Food, 2)),
        levels(6, 150),
        |gate, foothold| {
            gate.set_population(foothold, 199);
            standing_plant = Some(standing(gate, foothold, "plant"));
        },
    );
    let engine = ScriptEngine::load(&[probe(script)]).unwrap();
    session.set_controller(
        ai,
        ControllerSlot::Ai(Box::new(engine.controller_for(ai, SEED).unwrap())),
    );
    let events = end_turn(&mut session);
    let said: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        [
            // more of them than it houses: some leave
            "foothold 199 -9 150 [\"housing\"] ",
            "150 6 0",
            // all six laid out: the twelve around those are next, once it is a colony
            "6  12",
            "colony 200 300 2 0",
            "0 500 0",
        ]
    );
    let refused = events.iter().find_map(|event| match event {
        GameEvent::CommandRejected { reason, .. } => Some(reason.as_str()),
        _ => None,
    });
    assert!(
        refused.is_some_and(|reason| reason.contains('1')),
        "{refused:?}"
    );
    let demolished = GameEvent::BuildingDemolished {
        nation: ai,
        building: standing_plant.unwrap(),
    };
    assert!(events.contains(&demolished));
}

/// A camp that opens the land next to it, at 100 credits, and a depot that carries supply 3 points on, at
/// 50: both built in a turn, for an upkeep of 1.
fn camp_and_depot() -> Vec<BuildingTemplate> {
    let outpost = |id: &str, credits: ResourceQuantity, does: OutpostLevel| {
        BuildingTemplate::new(
            SimulationID::new_abstract_id(id),
            id.to_string(),
            None,
            vec![BuildingLevel {
                cost: [(Resource::Credits, credits)].into(),
                turns: 1,
                maintenance: [(Resource::Credits, 1)].into(),
                production: Default::default(),
                housing: 0,
                stores: Default::default(),
                outpost: Some(does),
                sprite: String::new(),
            }],
        )
    };
    let watching = OutpostLevel::default();
    vec![
        outpost(
            "camp",
            100,
            OutpostLevel {
                opens: true,
                ..watching
            },
        ),
        outpost(
            "depot",
            50,
            OutpostLevel {
                supply: Some(3),
                ..watching
            },
        ),
    ]
}

/// A foothold supplied up to `supply` points around, and a colony of 200 people that takes metals.
fn wanting_metals(supply: u8) -> SettlementLevels {
    let supplied = SettlementLevel {
        supply: Some(supply),
        ..SettlementLevel::default()
    };
    let colony = SettlementLevel {
        people: 200,
        cost: [(Resource::Metals, 500)].into(),
        turns: 2,
        ..supplied.clone()
    };
    SettlementLevels::new(vec![supplied, colony])
}

/// The scripted nation with `credits`, `wanting_metals`: the only ones there are lie at `deposit`, beyond
/// its land.
fn game_beyond(credits: ResourceQuantity, supply: u8, deposit: (i16, i16)) -> Game {
    game_set_up(
        credits,
        Some(deposit),
        false,
        (0, 0),
        camp_and_depot(),
        None,
        wanting_metals(supply),
        |_, _| {},
    )
}

/// What the scripted nation builds over `turns`, but for the plants it builds for want of anything else:
/// by template, with their tiles.
fn built_over(session: &mut GameSession, ai: NationId, turns: usize) -> Vec<(String, CubeCoords)> {
    let mut built = Vec::new();
    for turn in 0..turns {
        let events = end_turn(session);
        let refused = events.iter().any(|event| {
            matches!(event, GameEvent::CommandRejected { nation, .. } if *nation == ai)
                || matches!(event, GameEvent::ControllerLog { .. })
        });
        assert!(!refused, "turn {turn}: {events:?}");
        for (order, building) in ordered(ai, &events) {
            let template = template_of(session, building).replace("abstract:", "");
            if order == "construct" && template != "plant" {
                built.push((template, tile_of(session, building)));
            }
        }
    }
    built
}

fn names(built: &[(String, CubeCoords)]) -> Vec<&str> {
    built
        .iter()
        .map(|(template, _)| template.as_str())
        .collect()
}

#[test]
fn test_it_opens_the_land_around_a_deposit_beyond_its_own() {
    // out of the settlement's sight: a unit has to go there first
    let deposit = (4, 6);
    let Game {
        mut session, ai, ..
    } = game_beyond(10_000, 3, deposit);
    let built = built_over(&mut session, ai, 40);
    assert_eq!(names(&built), ["camp", "mine"]);
    let shape = session.world().shape();
    let deposit = at(deposit.0, deposit.1);
    assert_eq!(shape.distance(built[0].1, deposit), 1, "the camp beside it");
    assert_eq!(built[1].1, deposit);
}

#[test]
fn test_it_lays_a_district_out_on_a_deposit_its_settlement_grows_up_to() {
    // two tiles away, where no outpost can stand: every tile before it has its district
    let deposit = (6, 6);
    let Game {
        mut session, ai, ..
    } = game_set_up(
        10_000,
        Some(deposit),
        true,
        (0, 0),
        camp_and_depot(),
        None,
        wanting_metals(3),
        |_, _| {},
    );
    let built = built_over(&mut session, ai, 10);
    assert_eq!(names(&built), ["mine"]);
    let deposit = at(deposit.0, deposit.1);
    assert_eq!(built[0].1, deposit);
    let ground = session.world().tile(deposit).unwrap().artificial();
    assert_eq!(ground.owner(), Some(ai), "it is its land now");
    assert!(ground.district().is_some());
}

#[test]
fn test_it_carries_supply_to_a_deposit_out_of_reach() {
    // the settlement's own range ends 3 tiles away, and no outpost stands nearer
    let deposit = (2, 6);
    let Game {
        mut session, ai, ..
    } = game_beyond(10_000, 3, deposit);
    let built = built_over(&mut session, ai, 60);
    assert_eq!(names(&built), ["depot", "camp", "mine"]);
    assert_eq!(built[2].1, at(deposit.0, deposit.1));
}

#[test]
fn test_it_holds_the_price_of_the_mine_before_it_builds_a_camp_for_it() {
    // 100 each for the camp and the mine, and 10 turns of the upkeep of both to keep in hand
    for (credits, expected) in [(219, vec![]), (220, vec!["camp", "mine"])] {
        let Game {
            mut session, ai, ..
        } = game_beyond(credits, 3, (4, 6));
        let built = built_over(&mut session, ai, 40);
        assert_eq!(names(&built), expected, "with {credits} credits");
    }
}

#[test]
fn test_it_pulls_down_a_camp_with_nothing_left_beside_it() {
    let mut camp = None;
    let Game { mut session, .. } = game_set_up(
        1_000,
        None,
        false,
        (0, 0),
        camp_and_depot(),
        None,
        SettlementLevels::default(),
        |gate, foothold| {
            let ai = gate.world().settlements().get(foothold).unwrap().owner();
            let template = SimulationID::new_abstract_id("camp");
            let mut building = Building::order(template, ai, Seat::Alone, at(5, 6), 1);
            building.advance_works();
            camp = Some(gate.insert_building(building));
        },
    );
    end_turn(&mut session);
    let buildings = session.world().buildings();
    assert!(buildings.get(camp.unwrap()).is_none());
}

/// 10 credits a tile, a tile a turn.
fn cheap_roads() -> RoadRules {
    RoadRules {
        cost: [(Resource::Credits, 10)].into(),
        rough: 2,
        tiles_per_turn: 1,
    }
}

/// Every tile roads and streets lead to from the scripted nation's settlement.
fn linked_to_its_settlement(session: &GameSession) -> Vec<CubeCoords> {
    let world = session.world();
    let mut linked = vec![at(SETTLEMENT.0, SETTLEMENT.1)];
    let mut next = 0;
    while next < linked.len() {
        let from = linked[next];
        next += 1;
        for edge in roads::EDGES {
            if let Some(to) = roads::across(world.shape(), from, edge)
                && roads::is_linked(world, from, edge)
                && !linked.contains(&to)
            {
                linked.push(to);
            }
        }
    }
    linked
}

/// Mountains in between its settlement and the deposit, but for the northernmost row.
const RIDGE: [(i16, i16); 9] = [
    (6, 1),
    (6, 2),
    (6, 3),
    (6, 4),
    (6, 5),
    (6, 6),
    (6, 7),
    (6, 8),
    (6, 9),
];

#[test]
fn test_with_nothing_else_to_build_it_links_its_camp_and_its_mine_around_the_mountains() {
    let deposit = (4, 3);
    let ridge = |gate: &mut WorldMut<'_>, _: SettlementId| {
        for (col, row) in RIDGE {
            let ground = gate.tile_mut(at(col, row)).unwrap().natural_mut();
            ground.set_terrain(TerrainKind::Mountains);
        }
    };
    let Game {
        mut session, ai, ..
    } = game_ruled_by(
        |world| world.set_road_rules(cheap_roads()),
        10_000,
        Some(deposit),
        false,
        (0, 0),
        camp_and_depot(),
        None,
        wanting_metals(7),
        ridge,
    );
    let built = built_over(&mut session, ai, 50);
    assert_eq!(names(&built), ["camp", "mine"]);
    let linked = linked_to_its_settlement(&session);
    for (name, tile) in &built {
        assert!(linked.contains(tile), "the {name}: {linked:?}");
    }
    for (col, row) in RIDGE {
        let ground = session.world().tile(at(col, row)).unwrap();
        assert_eq!(ground.artificial().exits(), 0, "none over a mountain");
    }
    let nation = session.world().nations().get(ai).unwrap();
    assert!(nation.road_works().is_empty(), "nor more than it takes");
}

#[test]
fn test_it_lays_no_road_that_would_keep_its_settlement_waiting_long() {
    // enough people live there: the colony waits for its price alone, which a road takes from
    let wait = |gate: &mut WorldMut<'_>, foothold: SettlementId| {
        enough_people(gate, foothold);
        standing(gate, foothold, "workshop");
        // and a mine it has yet to link
        let ai = gate.world().settlements().get(foothold).unwrap().owner();
        let template = SimulationID::new_abstract_id("mine");
        let site = at(DEPOSIT.0, DEPOSIT.1);
        let mut mine = Building::order(template, ai, foothold, site, 1);
        mine.advance_works();
        gate.insert_building(mine);
    };
    // a tile of road, on the 4 credits a turn it makes: its price is 13 turns' worth of them, or 3
    for (to_raise, price, laid) in [(true, 50, 0), (true, 10, 1), (false, 50, 1)] {
        let mut levels = levels(1, 1_000);
        if !to_raise {
            levels = SettlementLevels::new(vec![levels.of(SettlementStage::Foothold).clone()]);
        }
        let Game {
            mut session, ai, ..
        } = game_ruled_by(
            |world| {
                world.set_road_rules(RoadRules {
                    cost: [(Resource::Credits, price)].into(),
                    ..cheap_roads()
                });
            },
            80,
            Some(DEPOSIT),
            false,
            (0, 5),
            industries(),
            Some((Resource::Credits, 1)),
            levels,
            wait,
        );
        let begun = (0..20)
            .flat_map(|_| end_turn(&mut session))
            .filter(|event| {
                matches!(event, GameEvent::Log { nation, message }
                    if *nation == Some(ai) && message == "A road is begun.")
            })
            .count();
        assert_eq!(begun, laid, "to raise: {to_raise}, for {price} credits");
    }
}

/// Metals by 10 at 52 and 28, and vehicles at 110 and 15.
fn open_market(world: &mut World) {
    let good = |lot, buy, sell| Good { lot, buy, sell };
    world.set_market_rules(MarketRules {
        goods: [
            (Resource::Metals, good(10, 52, 28)),
            (Resource::Vehicles, good(1, 110, 15)),
        ]
        .into(),
        step: Rate::percent(2),
        recovery: 5,
        lowest: Rate::percent(20),
        highest: Rate::percent(300),
    });
}

/// What the scripted nation traded, and whether it raised its settlement, over two turns: it has nothing to
/// build, `credits` and the 100 of a resource an `income` comes with, and as many people as the colony takes,
/// which costs 300 credits and `metals`.
fn trades(
    credits: ResourceQuantity,
    metals: ResourceQuantity,
    income: (Resource, ResourceQuantity),
    market: bool,
) -> Vec<String> {
    let colony = SettlementLevel {
        people: 200,
        cost: [(Resource::Credits, 300), (Resource::Metals, metals)].into(),
        turns: 2,
        ..SettlementLevel::default()
    };
    let nowhere = SettlementLevel {
        districts: DistrictCap::flat(0),
        ..SettlementLevel::default()
    };
    let Game {
        mut session, ai, ..
    } = game_ruled_by(
        |world| {
            if market {
                open_market(world);
            }
        },
        credits,
        None,
        false,
        (0, 0),
        vec![],
        Some(income),
        SettlementLevels::new(vec![nowhere, colony]),
        |gate, foothold| {
            enough_people(gate, foothold);
            let nation = gate.nation_mut(ai_of(gate, foothold)).unwrap();
            nation.resources_mut().replenish(Resource::Metals, 100);
            nation.resources_mut().replenish(Resource::Vehicles, 20);
        },
    );
    for _ in 0..2 {
        let events = end_turn(&mut session);
        let refused = |event: &GameEvent| matches!(event, GameEvent::CommandRejected { .. });
        assert!(!events.iter().any(refused), "{events:?}");
    }
    session
        .command_log()
        .iter()
        .filter(|logged| logged.nation == ai)
        .filter_map(|logged| match &logged.command {
            GameCommand::Trade { lots } => Some(format!("{lots:?}")),
            GameCommand::UpgradeSettlement { .. } => Some("raised".to_string()),
            _ => None,
        })
        .collect()
}

fn ai_of(gate: &WorldMut<'_>, foothold: SettlementId) -> NationId {
    gate.world().settlements().get(foothold).unwrap().owner()
}

#[test]
fn test_it_buys_the_metals_its_next_level_waits_for() {
    // 100 metals short at 2 a turn: 50 turns to wait, or 565 credits
    let income = (Resource::Metals, 2);
    assert_eq!(trades(1_000, 300, income, true), ["{Metals: 10}", "raised"]);
    assert!(trades(1_000, 300, income, false).is_empty());
    // 159 credits for 30 of them: 35 turns to wait still, for a mine it might have had instead
    assert!(trades(460, 300, income, true).is_empty());
}

#[test]
fn test_it_sells_the_metals_it_has_to_spare_for_its_next_level() {
    // 100 credits short at 1 a turn, and 4 lots of metals bring in 108 of them
    let income = (Resource::Credits, 1);
    assert_eq!(trades(100, 50, income, true), ["{Metals: -4}", "raised"]);
    // it needs all of them, and has nothing else it would sell
    assert!(trades(100, 100, income, true).is_empty());
}

/// Where the scripted nation's second settlement stands, away from the first.
const SECOND: (i16, i16) = (3, 3);

/// A second settlement for the scripted nation, with the ring around it its own and `districts` laid out there.
fn settle_again(gate: &mut WorldMut<'_>, districts: &[(i16, i16)]) -> SettlementId {
    let (_, first) = gate.world().settlements().iter().next().unwrap();
    let ai = first.owner();
    let seat = at(SECOND.0, SECOND.1);
    let second = gate.insert_settlement(Settlement::found("Second".to_string(), ai, seat));
    for tile in gate.world().tiles_within(seat, 1) {
        let tile = gate.world().tile_coords(tile).unwrap();
        let ground = gate.tile_mut(tile).unwrap().artificial_mut();
        ground.set_owner(Some(ai));
    }
    for &(col, row) in districts {
        let ground = gate.tile_mut(at(col, row)).unwrap().artificial_mut();
        ground.set_district(Some(District::laid_out(second)));
    }
    second
}

/// Give the scripted nation that second settlement under a mayor who doubles the credits it makes: its first one,
/// founded before anyone had a mayor, has none.
fn settle_a_merchant(world: &mut World) {
    world.register_trait(Trait {
        id: SimulationID::new_abstract_id("merchant"),
        name: "Merchant".to_string(),
        kind: TraitKind::Ability,
        effects: [(Stat::Production(Resource::Credits), Modifier::percent(100))]
            .into_iter()
            .collect(),
        excludes: Vec::new(),
        weight: 1,
    });
    let traits = vec![vec![TraitKind::Ability]];
    world.set_mayor_rules(MayorRules { traits }, SEED);
    let names = |name: &str| vec![name.to_string()];
    let culture = Culture {
        id: SimulationID::new_abstract_id("settlers"),
        places: names("Landfall"),
        leaders: LeaderNames {
            women: names("Ada"),
            men: names("Ada"),
            last: names("Reyes"),
        },
    };
    world.set_cultures([culture], SEED);
    let (_, first) = world.settlements().iter().next().unwrap();
    let ai = first.owner();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(world, &mut changes);
    let nation = gate.nation_mut(ai).unwrap();
    nation.set_culture(Some(SimulationID::new_abstract_id("settlers")));
    settle_again(&mut gate, &[(3, 2), (3, 4)]);
}

#[test]
fn test_with_two_settlements_an_industry_goes_where_it_makes_the_most() {
    let Game {
        mut session, ai, ..
    } = game_ruled_by(
        settle_a_merchant,
        10_000,
        None,
        true,
        (0, 2),
        industries(),
        None,
        SettlementLevels::default(),
        |_, _| {},
    );
    let built = built_over(&mut session, ai, 2);
    assert_eq!(names(&built), ["workshop", "recycling_plant"]);
    let shape = session.world().shape();
    let (seat, first) = (at(SECOND.0, SECOND.1), at(SETTLEMENT.0, SETTLEMENT.1));
    assert_eq!(shape.distance(built[0].1, seat), 1, "under the merchant");
    assert_eq!(shape.distance(built[1].1, first), 1, "all the same there");
}

#[test]
fn test_each_settlement_keeps_room_for_homes_of_its_own() {
    // one district each: a habitat takes the first one's, and houses nobody of the second
    let game = |habitat_there: bool| {
        let Game {
            mut session, ai, ..
        } = game_set_up(
            10_000,
            None,
            false,
            (0, 5),
            industries_and(habitat()),
            None,
            levels(1, 100),
            |gate, foothold| {
                standing(gate, foothold, "habitat");
                let second =
                    settle_again(gate, &[(3, 2), (3, 4)][..if habitat_there { 2 } else { 1 }]);
                gate.set_population(second, 50);
                if habitat_there {
                    let ai = gate.world().settlements().get(second).unwrap().owner();
                    let template = SimulationID::new_abstract_id("habitat");
                    let mut homes = Building::order(template, ai, second, at(3, 4), 1);
                    homes.advance_works();
                    gate.insert_building(homes);
                }
            },
        );
        orders_over(&mut session, ai, 2)
    };
    assert_eq!(game(false), [""; 0], "kept for a habitat");
    assert_eq!(game(true)[0], "construct workshop");
}

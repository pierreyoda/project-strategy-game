//! The default AI's economy: what it builds and raises, on the land it has, with what it holds.

use project_x_core::{
    game::{
        ai::ControllerSlot,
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
        tile::HexMapTile,
    },
    simulation::{
        buildings::{BuildingLevel, BuildingTemplate},
        districts::{District, DistrictRules, DistrictSite, DistrictTerms},
        ids::{BuildingId, NationId, SimulationID, UnitId},
        military::{Unit, UnitTemplate},
        nations::Nation,
        resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit},
        settlements::Settlement,
        strength::Recovery,
    },
};
use project_x_scripting::{ScriptEngine, ScriptKind, ScriptLimits, ScriptSource};

const SEED: GameSeed = 20_261_103;
const DEFAULT_AI: &str = include_str!("../../scripts/ai/default.rhai");

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// Its settlement stands here; the deposit, when there is one, in the ring it owns around it.
const SETTLEMENT: (i16, i16) = (8, 6);
const DEPOSIT: (i16, i16) = (9, 6);

fn level(credits: u16, turns: u16, upkeep: u16, made: (Resource, u16)) -> BuildingLevel {
    BuildingLevel {
        cost: [(Resource::Credits, credits)].into(),
        turns,
        maintenance: [(Resource::Credits, upkeep)].into(),
        production: [made].into(),
        housing: 0,
        sprite: String::new(),
    }
}

/// `level`, drawing `demand` electricity on top of its upkeep.
fn drawing(demand: u16, mut level: BuildingLevel) -> BuildingLevel {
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
fn game(credits: u16, deposit: bool) -> Game {
    game_with(credits, deposit, true)
}

/// `powered_game` where nothing draws electricity and there is none without a plant.
fn game_with(credits: u16, deposit: bool, laid_out: bool) -> Game {
    powered_game(credits, deposit, laid_out, 0, 0)
}

/// The player in the north-west; the scripted nation in the south-east, settled at `SETTLEMENT` with
/// the ring around it its own - and laid out as districts if asked - a scout, and `credits`; and a
/// metals deposit at `DEPOSIT` if asked.
///
/// A mine is built in 2 turns for 100 credits and raised to level 2 in 1 for 150, upkeep 1 then 2;
/// a plant is built in 1 for 300, upkeep 1; a district is laid out in 1 for 100. A mine draws `draw`
/// electricity per level, a plant makes 2, and the scripted nation has `base` without one.
fn powered_game(credits: u16, deposit: bool, laid_out: bool, draw: u16, base: u16) -> Game {
    game_offering(credits, deposit, laid_out, draw, base, vec![], None)
}

/// `powered_game` whose scenario offers `more` buildings, the scripted nation holding 100 of a
/// resource and making `income` of it every turn.
fn game_offering(
    credits: u16,
    deposit: bool,
    laid_out: bool,
    draw: u16,
    base: u16,
    more: Vec<BuildingTemplate>,
    income: Option<(Resource, u16)>,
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
    if deposit {
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 500);
        world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(DEPOSIT.0, DEPOSIT.1),
            stock,
            600,
        ));
    }

    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    let settled = at(SETTLEMENT.0, SETTLEMENT.1);
    let outpost = gate.insert_settlement(Settlement::found("Outpost".to_string(), ai, settled));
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
            ground.set_district(Some(District::laid_out(outpost)));
        }
    }
    let nation = gate.nation_mut(ai).unwrap();
    nation.set_power_supply(base);
    nation.resources_mut().replenish(Resource::Credits, credits);
    if let Some((resource, income)) = income {
        nation.resources_mut().replenish(resource, 100);
        nation.resources_mut().set_income(resource, income);
    }

    world.register_unit_template(scout);
    world.set_district_rules(Box::new(FlatDistricts));
    let mut session = GameSession::new(world, SEED, player);
    let engine = ScriptEngine::load_with(
        &[ScriptSource {
            name: "default_ai".to_string(),
            kind: ScriptKind::Ai,
            source: DEFAULT_AI.to_string(),
        }],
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
    let engine = ScriptEngine::load(&[ScriptSource {
        name: "probe".to_string(),
        kind: ScriptKind::Ai,
        source: r#"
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
        "#
        .to_string(),
    }])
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
            let outpost = view.settlements[0];
            let terms = outpost.district_terms;
            print(`districts ${outpost.districts.len()} ${outpost.districts[0].works} ${terms.cost.credits} ${terms.turns}`);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(500, true);
    let engine = ScriptEngine::load(&[ScriptSource {
        name: "probe".to_string(),
        kind: ScriptKind::Ai,
        source: script.to_string(),
    }])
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
    let outpost = session.world().settlements().ids().next().unwrap();

    // turn 1: nowhere to build its plant, so it lays a district out, which takes the turn
    let events = end_turn(&mut session);
    assert!(ordered(ai, &events).is_empty(), "nothing built yet");
    assert!(events.contains(&GameEvent::Log {
        nation: Some(ai),
        message: "Outpost lays out a district.".to_string(),
    }));
    let districts = session.world().districts_of(outpost);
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
fn test_its_income_is_what_the_turn_does_to_its_stockpile_buildings_and_all() {
    // the default AI builds its mine on turn 1 out of 110 credits; it works from turn 3
    let Game {
        mut session, ai, ..
    } = game(110, true);
    end_turn(&mut session);
    end_turn(&mut session);
    let engine = ScriptEngine::load(&[ScriptSource {
        name: "probe".to_string(),
        kind: ScriptKind::Ai,
        source: r#"
            fn plan(view, orders, rng) {
                print(`income ${view.income.metals} ${view.income.credits} ${view.income.food}`);
                print(`stockpile ${view.stockpile.metals} ${view.stockpile.credits}`);
            }
        "#
        .to_string(),
    }])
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

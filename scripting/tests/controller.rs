//! An AI script playing a nation, through the very turn loop a game runs.

mod common;

use asterra_core::{
    game::{
        ai::ControllerSlot,
        charge::{Charge, Share},
        commands::GameCommand,
        events::{EventBuffer, GameEvent},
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
        combat::{Armor, ByOdds, CombatRules, Cover, Shortage},
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        districts::District,
        economy::ConstructionCosts,
        effects::{Modifier, Project, Stat},
        experience::{Bonuses, Deed, ExperienceRules, Fighter, Tier, Tiers},
        ids::{NationId, SettlementId, SimulationID, UnitId},
        market::{Good, MarketRules, Rate},
        military::{self, Recruitment, Unit, UnitTemplate},
        nations::Nation,
        outposts::{OutpostLevel, OutpostRules},
        people::{
            mayors::MayorRules,
            names::{Culture, LeaderNames},
            rules::PeopleRules,
            traits::{Trait, TraitKind},
        },
        research::{Technologies, Technology, Unlock},
        resources::{Resource, ResourceDataStore},
        roads::planning::RoadRules,
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        storage::Storage,
        strength::{Damage, Recovery},
    },
};
use asterra_scripting::{ScriptEngine, ScriptError, ScriptKind, ScriptLimits, ScriptSource};

use common::{DEFAULT_AI, source_of, with_modules};

const SEED: GameSeed = 20_261_031;
const SCRIPT_NAME: &str = "under_test";

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// A flat world: the player's scout in the north-west, the scripted nation's two in the south-east,
/// out of sight of one another.
struct Game {
    session: GameSession,
    ai: NationId,
    player_scout: UnitId,
    scouts: [UnitId; 2],
}

/// What everyone has: it goes two tiles a turn and sees one tile away.
fn scout_template() -> UnitTemplate {
    let id = SimulationID::new_abstract_id("scout");
    UnitTemplate::new(id, "scout".to_string(), 2, 1, 4, Recovery::All)
}

fn game(script: &str, limits: ScriptLimits) -> Game {
    game_with(script, limits, |_, _, _| {})
}

/// `game`, with `setup` given the world once its units are in: the world, the player, and the
/// scripted nation's scouts.
fn game_with(
    script: &str,
    limits: ScriptLimits,
    setup: impl FnOnce(&mut World, NationId, [UnitId; 2]),
) -> Game {
    let shape = RectangularHexMapShape::new(12, 10);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let scout = scout_template();
    // free and quick, for the scripts that build
    world.register_building_template(BuildingTemplate::new(
        SimulationID::new_abstract_id("hut"),
        "hut".to_string(),
        None,
        vec![BuildingLevel {
            cost: Default::default(),
            turns: 1,
            maintenance: Default::default(),
            production: Default::default(),
            housing: 0,
            stores: Default::default(),
            outpost: None,
            sprite: "hut_1".to_string(),
        }],
    ));

    let player = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("player"),
        "Player".to_string(),
    ));
    let ai = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("scripted"),
        "Scripted".to_string(),
    ));
    let player_scout = world.place_unit(Unit::recruit(&scout, player, at(1, 1)));
    let scouts = [(8, 6), (9, 7)]
        .map(|(col, row)| world.place_unit(Unit::recruit(&scout, ai, at(col, row))));

    world.register_unit_template(scout);
    setup(&mut world, player, scouts);
    let mut session = GameSession::new(world, SEED, player);
    let engine = ScriptEngine::load_with(
        &with_modules([ScriptSource::new(SCRIPT_NAME, ScriptKind::Ai, script)]),
        limits,
    )
    .expect("the script loads");
    let controller = engine
        .controller_for(ai, SEED)
        .expect("an AI script was given");
    session.set_controller(ai, ControllerSlot::Ai(Box::new(controller)));
    session.drain_events();

    Game {
        session,
        ai,
        player_scout,
        scouts,
    }
}

/// What is taken is taken whole.
#[derive(Debug)]
struct Kept;

impl ConquestRules for Kept {
    fn aftermath(&self, _: &TakenSettlement) -> Result<Aftermath, String> {
        Ok(Aftermath {
            leaving: 0,
            buildings: BuildingsFate::Kept,
        })
    }
}

/// Resolve a whole turn, and hand back what happened during it.
fn end_turn(session: &mut GameSession) -> Vec<GameEvent> {
    session.begin_turn();
    for _ in 0..256 {
        if let TurnProgress::Done { .. } = session.step(StepBudget::default()) {
            return session.drain_events();
        }
    }
    panic!("the turn never finished");
}

fn position(session: &GameSession, unit: UnitId) -> CubeCoords {
    session.world().units().get(unit).unwrap().position()
}

/// What the scripted nation's controller logged, in order.
fn logged_by(nation: NationId, events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::ControllerLog {
                nation: by,
                controller,
                message,
            } if *by == nation => {
                assert_eq!(controller, SCRIPT_NAME, "named after its script");
                Some(message.clone())
            }
            _ => None,
        })
        .collect()
}

fn rejections(events: &[GameEvent]) -> Vec<&GameEvent> {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::CommandRejected { .. }))
        .collect()
}

#[test]
// it builds nothing here: there is no land of its own to build on
fn test_the_default_ai_sends_every_scout_somewhere_new() {
    let Game {
        mut session,
        ai,
        player_scout,
        scouts,
    } = game_with(source_of(DEFAULT_AI), ScriptLimits::default(), |_, _, _| {});
    let before = scouts.map(|scout| position(&session, scout));
    let player_before = position(&session, player_scout);

    for turn in 0..3 {
        let events = end_turn(&mut session);
        assert!(rejections(&events).is_empty(), "turn {turn}: {events:?}");
        assert!(logged_by(ai, &events).is_empty(), "turn {turn}: {events:?}");
    }

    for (scout, from) in scouts.iter().zip(before) {
        assert_ne!(position(&session, *scout), from, "{scout:?} never left");
    }
    assert_eq!(
        position(&session, player_scout),
        player_before,
        "not the script's unit"
    );
    // the orders went through the player's path, log included
    let ordered = session
        .command_log()
        .iter()
        .filter(|logged| logged.nation == ai)
        .filter(|logged| matches!(logged.command, GameCommand::MoveUnit { .. }))
        .count();
    assert!(
        ordered >= 6,
        "two scouts, three turns, a few tiles at a time"
    );
}

#[test]
fn test_a_script_that_never_ends_is_stopped_and_its_earlier_orders_stand() {
    let script = r#"
        fn plan(view, orders, rng) {
            let scout = view.units[0];
            orders.move_unit(scout.id, view.path_to(scout.id, view.neighbors(scout.tile)[0]));
            loop {}
        }
    "#;
    let limits = ScriptLimits {
        runaway_operations: 100_000,
    };
    let Game {
        mut session,
        ai,
        scouts,
        ..
    } = game(script, limits);
    let from = position(&session, scouts[0]);

    let events = end_turn(&mut session);

    assert_eq!(
        logged_by(ai, &events),
        [ScriptError::Runaway {
            script: SCRIPT_NAME.to_string(),
            operations: 100_000,
        }
        .to_string()]
    );
    assert_ne!(
        position(&session, scouts[0]),
        from,
        "the order before the loop went through"
    );
}

#[test]
fn test_a_failing_script_is_logged_after_what_it_printed() {
    let script = r#"
        fn plan(view, orders, rng) {
            print("planning");
            let scout = view.units[1];
            orders.move_unit(scout.id, view.path_to(scout.id, view.neighbors(scout.tile)[0]));
            throw "out of ideas";
        }
    "#;
    let Game {
        mut session,
        ai,
        scouts,
        ..
    } = game(script, ScriptLimits::default());
    let from = position(&session, scouts[1]);

    let events = end_turn(&mut session);

    let log = logged_by(ai, &events);
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0], "planning");
    assert!(
        log[1].starts_with(&format!("script `{SCRIPT_NAME}` failed: "))
            && log[1].contains("out of ideas"),
        "{}",
        log[1]
    );
    assert_ne!(
        position(&session, scouts[1]),
        from,
        "the order before the error went through"
    );
    // and the next turn runs the script again, from scratch
    assert_eq!(logged_by(ai, &end_turn(&mut session)).len(), 2);
}

#[test]
fn test_a_script_cannot_see_through_the_fog() {
    let script = r#"
        fn plan(view, orders, rng) {
            let own = view.units[0].tile;
            print(`${view.terrain(own)} ${view.visibility(own)} ${view.vegetation(own)}`);
            // where the player's scout stands, far out of sight
            let far = offset(1, 1);
            print(`${view.terrain(far)} ${view.visibility(far)} ${view.vegetation(far)}`);
            print(`${view.foreign_units.len()} foreign units`);
            // and beyond the pole, which is no error, only nothing to know
            print(`${view.terrain(offset(3, -1))} ${view.visibility(offset(3, -1))}`);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(script, ScriptLimits::default());

    let events = end_turn(&mut session);

    assert_eq!(
        logged_by(ai, &events),
        [
            "flat visible none",
            "unknown unexplored unknown",
            "0 foreign units",
            "unknown unexplored"
        ]
    );
}

#[test]
fn test_a_script_reads_the_strength_of_every_unit_in_sight() {
    let script = r#"
        fn plan(view, orders, rng) {
            let own = view.units[0].strength;
            print(`${own.companies} ${own.active} ${own.suppressed} ${own.lost}`);
            let seen = view.foreign_units[0].strength;
            print(`${view.foreign_units.len()}: ${seen.companies} ${seen.active} ${seen.suppressed} ${seen.lost}`);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, scouts| {
        let scout = world
            .unit_template(&SimulationID::new_abstract_id("scout"))
            .unwrap();
        // a scout of the player's, right next to the scripted nation's first
        let unit = Unit::recruit(scout, player, at(7, 6));
        let watched = world.place_unit(unit);
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let mut events = EventBuffer::new();
        let mut hit = |unit, lost, suppressed| {
            military::damage_unit(&mut gate, unit, Damage { lost, suppressed }, &mut events);
        };
        hit(scouts[0], 1, 1);
        hit(watched, 1, 2);
    });

    // its own turn begins before it plans: what it had suppressed is back, what it lost is not. The player's
    // recovers once it is the player's turn
    let events = end_turn(&mut session);
    assert_eq!(logged_by(ai, &events), ["4 3 0 1", "1: 4 1 2 1"]);
}

#[test]
fn test_a_script_builds_by_the_rules_a_player_builds_by() {
    let script = r#"
        fn plan(view, orders, rng) {
            let scout = view.units[0];
            // the scout stands on a district of the nation's settlement
            orders.construct_building("hut", scout.tile);
            // and the player's corner is not the nation's land
            orders.construct_building("hut", offset(1, 1));
        }
    "#;
    let Game {
        mut session,
        ai,
        scouts,
        ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let scout = world.units().get(scouts[0]).unwrap();
        let (ai, tile) = (scout.owner(), scout.position());
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let camp = gate.insert_settlement(Settlement::found("Camp".to_string(), ai, at(9, 6)));
        let ground = gate.tile_mut(tile).unwrap().artificial_mut();
        ground.set_owner(Some(ai));
        ground.set_district(Some(District::laid_out(camp)));
    });
    let tile = position(&session, scouts[0]);

    let events = end_turn(&mut session);

    let world = session.world();
    let built = world.tile(tile).unwrap().artificial().buildings();
    assert_eq!(built.len(), 1, "{events:?}");
    let hut = world.buildings().get(built[0]).unwrap();
    // ordered while the AI planned, then built by the same turn's Economy phase: a hut takes one
    assert_eq!((hut.owner(), hut.level()), (ai, 1), "ordered, then built");
    assert!(events.iter().any(
        |event| matches!(event, GameEvent::ConstructionStarted { nation, .. } if *nation == ai)
    ));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::BuildingCompleted { nation, level: 1, .. } if *nation == ai))
    );
    assert_eq!(
        rejections(&events),
        [&GameEvent::CommandRejected {
            nation: ai,
            reason: "cannot build here: the tile is not the nation's land".to_string(),
        }]
    );
}

/// 40 credits more for each outpost owned.
#[derive(Debug)]
struct Rising;

impl OutpostRules for Rising {
    fn surcharge(&self, owned: u32) -> Result<ConstructionCosts, String> {
        Ok([(Resource::Credits, 40 * owned)].into())
    }
}

#[test]
fn test_a_script_reads_its_supply_and_builds_outposts_within_it() {
    let script = r#"
        fn plan(view, orders, rng) {
            let depot = view.outpost_templates[0];
            let does = depot.levels[0].outpost;
            print(`${depot.id} ${does.supply} ${does.sight} ${does.opens_land} ${does.stops_rivals}`);
            print(`${view.templates.map(|template| template.id)} ${view.outpost_surcharge}`);
            // all it supplies, and what a scout sees of it but for the tiles next to the settlement
            print(`${view.supply.len()} ${view.outpost_sites.len()}`);
            let near = offset(8, 6);
            let far = offset(2, 2);
            print(`${view.supplied(near)} ${view.supplied(far)} ${view.entry_cost(near)}`);
            print(`${view.owner(offset(11, 6)) == view.nation} ${view.owner(near) == ()}`);
            for outpost in view.outposts {
                print(`${outpost.level} ${outpost.settlement == ()} ${outpost.cut_off} ${outpost.works}`);
            }
            if view.outposts.is_empty() {
                orders.build_outpost("depot", near);
                print(`${orders.builds_on(near)} ${orders.builds_on(far)}`);
                orders.build_outpost("depot", far);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(3),
            ..SettlementLevel::default()
        }]));
        world.set_outpost_rules(Box::new(Rising));
        world.register_building_template(BuildingTemplate::new(
            SimulationID::new_abstract_id("depot"),
            "depot".to_string(),
            None,
            vec![BuildingLevel {
                cost: Default::default(),
                turns: 1,
                maintenance: Default::default(),
                production: Default::default(),
                housing: 0,
                stores: Default::default(),
                outpost: Some(OutpostLevel {
                    supply: Some(2),
                    ..OutpostLevel::default()
                }),
                sprite: String::new(),
            }],
        ));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        gate.insert_settlement(Settlement::found("Camp".to_string(), ai, at(11, 6)));
        let ground = gate.tile_mut(at(11, 6)).unwrap().artificial_mut();
        ground.set_owner(Some(ai));
    });

    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        [
            "depot 2 2 false false",
            "[\"hut\"] #{\"credits\": 0}",
            "23 16",
            "true false 1",
            "true true",
            "true false",
        ]
    );
    assert_eq!(
        rejections(&events),
        [&GameEvent::CommandRejected {
            nation: ai,
            reason: "cannot build here: the tile is out of sight".to_string(),
        }]
    );

    // built by the same turn's Economy phase, and carrying supply on by its Logistics phase
    let log = logged_by(ai, &end_turn(&mut session));
    assert_eq!(log[1], "[\"hut\"] #{\"credits\": 40}");
    assert_eq!(log.last().unwrap(), "1 true false ", "{log:?}");
}

#[test]
fn test_numbers_a_script_makes_up_are_errors_not_panics() {
    // each of these reaches a `core` constructor that asserts on what it is given, unless checked
    for (call, expected) in [
        ("orders.move_unit(-1, [])", "-1 is not a unit ID"),
        (
            "orders.move_unit(99999999999, [])",
            "99999999999 is not a unit ID",
        ),
        ("orders.upgrade_building(-4)", "-4 is not a building ID"),
        (
            "orders.lay_out_district(-2, #{ q: 0, r: 0 })",
            "-2 is not a settlement ID",
        ),
        (
            "orders.construct_building(\"farm\", #{ q: 1 })",
            "coordinates need an integer `r`",
        ),
        (
            "orders.build_outpost(\"fort\", #{ r: 1 })",
            "coordinates need an integer `q`",
        ),
        (
            "orders.move_unit(0, [#{ q: \"east\", r: 0 }])",
            "coordinates need an integer `q`",
        ),
        ("orders.move_unit(0, [42])", "a path is made of coordinates"),
        ("orders.lay_road([42])", "a path is made of coordinates"),
        (
            "orders.lay_road([#{ q: 0 }])",
            "coordinates need an integer `r`",
        ),
        (
            "view.road_to(#{ q: 0 }, offset(1, 1))",
            "coordinates need an integer `r`",
        ),
        (
            "view.terrain(axial(20000, 20000))",
            "20000 is out of bounds",
        ),
        (
            "view.path_to(0, #{ r: 3 })",
            "coordinates need an integer `q`",
        ),
        (
            "orders.trade(#{ gold: 1 })",
            "a trade names `gold`, which is no resource",
        ),
        (
            "view.quote(#{ metals: 1.5 })",
            "a trade's `metals` is no count of lots: 1.5",
        ),
        ("rng.range(5, 5)", "cannot draw from the empty range 5..5"),
    ] {
        let script = format!("fn plan(view, orders, rng) {{ {call}; }}");
        let Game {
            mut session, ai, ..
        } = game(&script, ScriptLimits::default());

        let log = logged_by(ai, &end_turn(&mut session));

        assert_eq!(log.len(), 1, "{call}: {log:?}");
        assert!(log[0].contains(expected), "{call}: {}", log[0]);
    }
}

#[test]
fn test_a_script_draws_from_its_own_nation_stream() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`${rng.range(0, 1000000)} ${rng.range(0, 1000000)}`);
        }
    "#;
    let draws = || {
        let Game {
            mut session, ai, ..
        } = game(script, ScriptLimits::default());
        let first = logged_by(ai, &end_turn(&mut session));
        let second = logged_by(ai, &end_turn(&mut session));
        (first, second)
    };

    let (first, second) = draws();
    assert_eq!(
        draws(),
        (first.clone(), second.clone()),
        "same seed, same numbers"
    );
    assert_ne!(
        first, second,
        "the stream carries on from one turn to the next"
    );
}

#[test]
fn test_a_script_lays_a_road_and_reads_what_it_takes_to_go_along_it() {
    let script = r#"
        fn plan(view, orders, rng) {
            let home = offset(11, 6);
            let end = offset(8, 6);
            let road = view.road_to(home, end);
            if road == () {
                print("no road left to lay");
            } else {
                print(`${road.path.len()} ${road.tiles} ${road.cost} ${road.turns}`);
            }
            print(`${view.step_cost(home, offset(10, 6))} ${view.step_cost(offset(9, 6), end)}`);
            print(`${view.step_cost(home, end)} ${view.road_to(home, offset(9, 5))}`);
            for works in view.road_works {
                print(`${works.path.len()} ${works.works}`);
            }
            if view.turn == 1 {
                orders.lay_road(road.path);
                orders.lay_road([home, offset(10, 6), offset(9, 5)]);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.set_road_rules(RoadRules {
            cost: [(Resource::Credits, 5)].into(),
            rough: 2,
            tiles_per_turn: 1,
        });
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let nation = gate.nation_mut(ai).unwrap();
        nation.resources_mut().replenish(Resource::Credits, 100);
        gate.insert_settlement(Settlement::found("Camp".to_string(), ai, at(11, 6)));
        let ground = gate.tile_mut(at(11, 6)).unwrap().artificial_mut();
        ground.set_owner(Some(ai));
        let peak = gate.tile_mut(at(9, 5)).unwrap().natural_mut();
        peak.set_terrain(TerrainKind::Mountains);
    });

    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        ["4 3 #{\"credits\": 15} 3", "1.0 1.0", " "]
    );
    assert_eq!(
        rejections(&events),
        [&GameEvent::CommandRejected {
            nation: ai,
            reason: "cannot build here: a road cannot cross mountains".to_string(),
        }]
    );
    // the turn it was ordered in laid its first tile
    let log = logged_by(ai, &end_turn(&mut session));
    assert_eq!(
        log,
        [
            "no road left to lay",
            "0.5 1.0",
            " ",
            "3 #{\"turns_left\": 2, \"turns_total\": 3}"
        ]
    );
}

#[test]
fn test_a_script_sees_its_mayor_and_what_things_come_to_under_them() {
    let script = r#"
        fn forge(templates) { templates.find(|template| template.id == "forge").levels[0] }

        fn plan(view, orders, rng) {
            let town = view.settlements[0];
            print(`${town.mayor.name} ${town.mayor.traits}`);
            let defined = forge(view.templates);
            let own = forge(view.templates_of(town.id));
            print(`${defined.cost.credits} ${defined.turns} ${defined.production.metals}`);
            print(`${own.cost.credits} ${own.turns} ${own.production.metals}`);
            print(`${view.templates_of(()).len()} ${town.level.housing} ${town.district_housing}`);
            view.templates_of(99);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            housing: 1_000,
            ..SettlementLevel::default()
        }]));
        world.register_building_template(BuildingTemplate::new(
            SimulationID::new_abstract_id("forge"),
            "forge".to_string(),
            None,
            vec![BuildingLevel {
                cost: [(Resource::Credits, 40)].into(),
                turns: 3,
                maintenance: Default::default(),
                production: [(Resource::Metals, 5)].into(),
                housing: 0,
                stores: Default::default(),
                outpost: None,
                sprite: String::new(),
            }],
        ));
        world.register_trait(Trait {
            id: SimulationID::new_abstract_id("smith"),
            name: "Smith".to_string(),
            kind: TraitKind::Ability,
            effects: [
                (Stat::Cost(Project::Building), Modifier::percent(-25)),
                (Stat::Turns(Project::Building), Modifier::units(-1)),
                (Stat::Production(Resource::Metals), Modifier::percent(50)),
                (Stat::Housing, Modifier::percent(10)),
            ]
            .into_iter()
            .collect(),
            excludes: Vec::new(),
            weight: 1,
        });
        let rules = MayorRules {
            traits: vec![vec![TraitKind::Ability]],
        };
        world.set_mayor_rules(rules, SEED);
        let culture = Culture {
            id: SimulationID::new_abstract_id("settlers"),
            places: vec!["Landfall".to_string()],
            leaders: LeaderNames {
                women: vec!["Ada".to_string()],
                men: vec!["Ada".to_string()],
                last: vec!["Reyes".to_string()],
            },
        };
        world.set_cultures([culture], SEED);
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let nation = gate.nation_mut(ai).unwrap();
        nation.set_culture(Some(SimulationID::new_abstract_id("settlers")));
        gate.insert_settlement(Settlement::found("Forgetown".to_string(), ai, at(9, 6)));
    });
    let events = end_turn(&mut session);
    let said = logged_by(ai, &events);
    assert_eq!(
        said[..4],
        [
            r#"Ada Reyes ["smith"]"#,
            "40 3 5",
            // 7 and a half, to the nearest whole
            "30 2 8",
            "0 1100 0",
        ]
    );
    assert!(said[4].contains("settlement 99 is none of the nation's"));
}

#[test]
fn test_a_script_founds_settlements_and_names_them_or_not() {
    let script = r#"
        fn plan(view, orders, rng) {
            if view.settlements.is_empty() {
                orders.found_settlement(view.units[0].id, "Outreach");
                orders.found_settlement(view.units[1].id);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        let culture = Culture {
            id: SimulationID::new_abstract_id("settlers"),
            places: vec!["Landfall".to_string()],
            leaders: LeaderNames::default(),
        };
        world.set_cultures([culture], SEED);
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let nation = gate.nation_mut(ai).unwrap();
        nation.set_culture(Some(SimulationID::new_abstract_id("settlers")));
    });
    let events = end_turn(&mut session);
    assert!(rejections(&events).is_empty());
    let settlements = session.world().settlements().iter();
    let founded: Vec<(&str, NationId)> = settlements
        .map(|(_, settlement)| (settlement.name(), settlement.owner()))
        .collect();
    assert_eq!(founded, [("Outreach", ai), ("Landfall", ai)]);
}

/// A building that costs nothing and takes a turn, with `outpost` and `stores` at its only level.
fn free(id: &str, outpost: Option<OutpostLevel>, stores: Storage) -> BuildingTemplate {
    let level = BuildingLevel {
        cost: Default::default(),
        turns: 1,
        maintenance: Default::default(),
        production: Default::default(),
        housing: 0,
        stores,
        outpost,
        sprite: String::new(),
    };
    let id = SimulationID::new_abstract_id(id);
    let kind = id.to_string();
    BuildingTemplate::new(id, kind, None, vec![level])
}

#[test]
fn test_a_script_raises_divisions_and_builds_beside_its_outposts() {
    let script = r#"
        fn plan(view, orders, rng) {
            let town = view.settlements[0];
            print(`${view.storage} ${town.recruits} ${town.raising}`);
            print(`${view.outposts.len()} ${view.units.map(|unit| unit.template)}`);
            for silo in view.outbuildings {
                let depot = view.outposts.find(|outpost| outpost.id == silo.beside);
                print(`${silo.template} ${view.distance(silo.tile, depot.tile)} ${silo.settlement == ()}`);
            }
            if !view.outbuildings.is_empty() {
                return;
            }
            let guard = view.unit_templates.find(|template| template.id == "guard");
            print(`${guard.upkeep} ${guard.raised} ${guard.disbanded}`);
            let silo = view.outbuilding_templates[0];
            print(`${silo.id} ${silo.beside} ${silo.levels[0].stores} ${view.templates_of(()).len()}`);
            let sites = view.outbuilding_sites(silo.id);
            orders.construct_building(silo.id, sites[0]);
            orders.raise_unit(town.id, "guard");
            orders.raise_unit(town.id, "guard");
            orders.disband_unit(view.units[0].id);
            view.outbuilding_sites("depot");
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(4),
            recruits_above: Some(100),
            ..SettlementLevel::default()
        }]));
        world.set_storage([(Resource::Oil, 10)].into());
        let guard = SimulationID::new_abstract_id("guard");
        world.register_unit_template(
            UnitTemplate::new(guard, "guard".to_string(), 2, 1, 4, Recovery::All)
                .kept_for([(Resource::Credits, 1)].into())
                .giving_back([(Resource::SmallArms, 5)].into())
                .raised_for(Recruitment {
                    cost: Default::default(),
                    people: 50,
                    turns: 1,
                }),
        );
        let depot = SimulationID::new_abstract_id("depot");
        let carries = Some(OutpostLevel::default());
        world.register_building_template(free("depot", carries, Storage::new()));
        world.register_building_template(
            free("silo", None, [(Resource::Oil, 20)].into()).beside(depot.clone()),
        );
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let town = Settlement::found("Camp".to_string(), ai, at(11, 6));
        let town = gate.insert_settlement(town);
        gate.set_population(town, 170);
        let mut standing = Building::order(depot, ai, Seat::Alone, at(8, 6), 1);
        standing.advance_works();
        gate.insert_building(standing);
    });

    let events = end_turn(&mut session);
    let log = logged_by(ai, &events);
    assert_eq!(
        log[..4],
        [
            "#{\"oil\": 10} 70 ",
            "1 [\"scout\", \"scout\"]",
            "#{\"credits\": 1} #{\"cost\": #{}, \"people\": 50, \"turns\": 1} #{\"small_arms\": 5}",
            "silo depot #{\"oil\": 20} 2",
        ]
    );
    assert!(log[4].contains("`depot` goes with no outpost"), "{log:?}");
    assert_eq!(
        rejections(&events),
        [&GameEvent::CommandRejected {
            nation: ai,
            reason: "no division: the settlement is raising one already".to_string(),
        }],
        "what it ordered before it stopped goes through"
    );

    // built and raised by the same turn's Economy phase
    assert_eq!(
        logged_by(ai, &end_turn(&mut session)),
        [
            "#{\"oil\": 30} 20 ",
            // which took the ID of the one disbanded
            "1 [\"guard\", \"scout\"]",
            "silo 1 true",
        ]
    );
}

#[test]
fn test_a_script_reads_the_market_and_trades_at_it() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`${view.market}`);
            print(`${view.quote(#{ metals: 7, oil: -2 })}`);
            // more than it can pay for, more than it has room for, and nothing the market trades
            print(`${view.quote(#{ metals: 30 })}|${view.quote(#{ oil: 3 })}|${view.quote(#{ food: 1 })}|`);
            // what it would come to for all that
            let price = view.price(#{ metals: 30 });
            print(`${price != () && price.credits > view.stockpile.credits}|${view.price(#{ food: 1 })}|`);
            if view.turn < 3 {
                orders.trade(#{ metals: 7, oil: -2 });
            }
            print(orders.count);
        }
    "#;
    let logged_with = |rules: Option<MarketRules>| {
        let Game {
            mut session, ai, ..
        } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
            let ai = world.units().get(scouts[0]).unwrap().owner();
            let mut changes = TurnChanges::new();
            let mut gate = WorldMut::new(world, &mut changes);
            let purse = gate.nation_mut(ai).unwrap().resources_mut();
            purse.replenish(Resource::Credits, 1_000);
            purse.replenish(Resource::Oil, 90);
            world.set_storage([(Resource::Oil, 100)].into());
            if let Some(rules) = rules {
                world.set_market_rules(rules);
            }
        });
        let events = end_turn(&mut session);
        let told = logged_by(ai, &events);
        (told, rejections(&events).len(), session, ai)
    };

    let good = |lot, buy, sell| Good { lot, buy, sell };
    let (told, refused, session, ai) = logged_with(Some(MarketRules {
        goods: [
            (Resource::Metals, good(10, 52, 28)),
            (Resource::Oil, good(5, 40, 10)),
        ]
        .into(),
        step: Rate::percent(2),
        recovery: 5,
        lowest: Rate::percent(20),
        highest: Rate::percent(300),
    }));
    assert_eq!(
        told,
        [
            r#"#{"metals": #{"buy": 52, "lot": 10, "room": 4294967295, "sell": 28}, "oil": #{"buy": 40, "lot": 5, "room": 10, "sell": 10}}"#,
            r#"#{"credits": 365, "metals": -70, "oil": 10}"#,
            "|||",
            "true||",
            "1",
        ]
    );
    assert_eq!(refused, 0);
    let held = session.world().nations().get(ai).unwrap().resources();
    let held =
        [Resource::Credits, Resource::Metals, Resource::Oil].map(|good| held.quantity_of(good));
    assert_eq!(held, [635, 70, 80], "what the quote said");

    let (told, refused, ..) = logged_with(None);
    assert_eq!(told, ["", "", "|||", "false||", "1"], "no market");
    assert_eq!(refused, 1, "and nothing to trade at");
}

#[test]
fn test_a_script_reads_what_there_is_to_research_and_orders_it() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`${view.research}`);
            for technology in view.technologies { print(`${technology}`); }
            let hut = view.outpost_templates[0];
            print(`${hut.unlocked}|${hut.levels[0].outpost.sight}|${view.unit_templates[0].unlocked}`);
            print(`${view.research_route("steel")}`);
            if view.turn == 1 { orders.research(view.research_route("steel")); }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let named = SimulationID::new_abstract_id;
        let post = free(
            "post",
            Some(OutpostLevel {
                sight: 1,
                ..OutpostLevel::default()
            }),
            Storage::new(),
        );
        let level = post.first_level().clone();
        let levels = vec![level.clone(), level];
        world.register_building_template(BuildingTemplate::new(
            named("post"),
            "post".to_string(),
            None,
            levels,
        ));
        let ai = world.units().get(scouts[0]).unwrap().owner();
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let town = Settlement::found("Town".to_string(), ai, at(8, 6));
        let town = gate.insert_settlement(town);
        gate.set_population(town, 2_500);
        world.set_people_rules(PeopleRules {
            per_research: 1_000,
            ..PeopleRules::default()
        });
        let technologies = vec![
            Technology {
                id: named("optics"),
                name: "Optics".to_string(),
                tier: 1,
                needs: vec![],
                cost: 2,
                unlocks: vec![Unlock::Unit {
                    template: named("scout"),
                }],
                effects: [(Stat::Sight, Modifier::units(1))].into_iter().collect(),
            },
            Technology {
                id: named("steel"),
                name: "Steel".to_string(),
                tier: 2,
                needs: vec![named("optics")],
                cost: 40,
                unlocks: vec![Unlock::Building {
                    template: named("post"),
                    level: 2,
                }],
                effects: [(Stat::Production(Resource::Metals), Modifier::percent(10))]
                    .into_iter()
                    .collect(),
            },
        ];
        world.set_technologies(Technologies::new(technologies).unwrap());
    });
    let first = logged_by(ai, &end_turn(&mut session));
    let second = logged_by(ai, &end_turn(&mut session));

    let optics = |known: &str, left: &str| {
        format!(
            r#"#{{"buildings": [], "cost": 2, "effects": [#{{"figure": "sight", "of": (), "percent": 0, "units": 1}}], "id": "optics", "known": {known}, "left": {left}, "name": "Optics", "needs": [], "tier": 1, "units": ["scout"]}}"#
        )
    };
    let steel = |left: &str| {
        format!(
            r#"#{{"buildings": [#{{"level": 2, "template": "post"}}], "cost": 40, "effects": [#{{"figure": "production", "of": "metals", "percent": 10, "units": 0}}], "id": "steel", "known": false, "left": {left}, "name": "Steel", "needs": ["optics"], "tier": 2, "units": []}}"#
        )
    };
    assert_eq!(
        first,
        [
            r#"#{"lost": 0.0, "points": 2.5, "queue": []}"#.to_string(),
            optics("false", "2.0"),
            steel("40.0"),
            "1|1|false".to_string(),
            r#"["optics", "steel"]"#.to_string(),
        ]
    );
    assert_eq!(
        second,
        [
            r#"#{"lost": 0.0, "points": 2.5, "queue": ["steel"]}"#.to_string(),
            optics("true", "0.0"),
            steel("39.5"),
            "1|2|true".to_string(),
            r#"["steel"]"#.to_string(),
        ]
    );
}

#[test]
fn test_a_script_finds_a_way_around_mountains_for_a_unit_and_over_them_for_supply() {
    let script = r#"
        fn plan(view, orders, rng) {
            let west = offset(7, 6);
            for climbs in [true, false] {
                let across = view.ways_to([offset(9, 6)], 16, climbs);
                let onto = view.ways_to([offset(8, 6)], 16, climbs);
                let back = view.ways_from([offset(8, 6)], 16, climbs);
                print(`${across.at(west)} ${onto.at(west)} ${back.at(west)}`);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, _, _| {
        // a range all the way down the map, under the first scout
        let kinds: Vec<_> = (0..120)
            .map(|index| match index % 12 {
                8 => TerrainKind::Mountains,
                _ => TerrainKind::Flat,
            })
            .collect();
        world.paint_terrain(&kinds);
    });
    let events = end_turn(&mut session);
    // onto the peak for three points, then one more; and one alone down from it, for whoever is up there
    assert_eq!(logged_by(ai, &events), ["8 6 2", "  2"], "{events:?}");
}

#[test]
fn test_a_script_weighs_an_attack_makes_it_and_replaces_what_was_lost() {
    let script = r#"
        fn plan(view, orders, rng) {
            for attacked in view.units_attacked {
                print(`${attacked.id} ${attacked.type} ${attacked.attacks} ${attacked.lost} ${attacked.fell_back}`);
            }
            for unit in view.units {
                print(`${unit.id} ${unit.strength.lost} ${unit.has_attacked} ${unit.dug_in} ${unit.turns_unsupplied} ${unit.replacement}`);
                if unit.replacement != () {
                    orders.replace_company(unit.id);
                }
                for enemy in view.foreign_units {
                    let forecast = view.forecast(unit.id, enemy.id);
                    if forecast != () {
                        print(`${enemy.template} ${forecast}`);
                        orders.attack(unit.id, enemy.id);
                        // once a turn, and no more
                        orders.attack(unit.id, enemy.id);
                    }
                }
            }
            let guard = view.unit_templates.find(|template| template.id == "guard");
            print(`${guard.attack} ${guard.defence} ${guard.armored} ${guard.climbs}`);
        }
    "#;
    let guard = || {
        UnitTemplate::new(
            SimulationID::new_abstract_id("guard"),
            "guard_division".to_string(),
            2,
            1,
            4,
            Recovery::All,
        )
        .fighting(6, 2)
        .with_armor()
        .raised_for(Recruitment {
            cost: [(Resource::Credits, 10)].into(),
            people: 40,
            turns: 1,
        })
    };
    let mut target = None;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.register_unit_template(guard());
        // no swing: three to one always costs the defender a company, and never makes it leave
        world.set_combat_rules(
            CombatRules {
                swing: [0, 0, 100, 0, 0],
                attacker_loses: ByOdds::default(),
                defender_loses: ByOdds([1; 13]),
                defender_suppressed: ByOdds::default(),
                falls_back: ByOdds::default(),
                overruns: ByOdds::default(),
                cover: Cover::default(),
                armor: Armor::default(),
                pack: 0,
                zone_companies: 3,
                shortage: Shortage {
                    no_attack: 9,
                    suppressed: 9,
                    losing: 9,
                    loses: 1,
                },
            },
            SEED,
        );
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(4),
            recruits_above: Some(100),
            ..SettlementLevel::default()
        }]));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        for scout in scouts {
            gate.remove_unit(scout);
        }
        let town = gate.insert_settlement(Settlement::found("Camp".to_string(), ai, at(7, 6)));
        gate.set_population(town, 170);
        let stock = gate.nation_mut(ai).unwrap().resources_mut();
        stock.replenish(Resource::Credits, 50);
        let mut worn = Unit::recruit(&guard(), ai, at(8, 6));
        worn.strength_mut().take(Damage {
            lost: 1,
            suppressed: 0,
        });
        gate.insert_unit(worn);
        target = Some(gate.insert_unit(Unit::recruit(&guard(), player, at(9, 6))));
    });
    let target = target.unwrap();

    let events = end_turn(&mut session);
    let id = 2;
    assert_eq!(
        logged_by(ai, &events),
        [
            format!(
                "{id} 1 false true 0 #{{\"cost\": #{{\"credits\": 3}}, \"experience\": 0, \"people\": 10, \"settlement\": 0}}"
            ),
            // three companies of 6 against four of 2
            "guard #{\"attacker_loses\": [#{\"companies\": 0, \"percent\": 100}], \"cornered\": false, \
             \"defender_loses\": [#{\"companies\": 1, \"percent\": 100}], \"destroyed\": 0, \
             \"falls_back\": 0, \"odds\": 2, \"overruns\": 0}"
                .to_string(),
            "6 2 true false".to_string(),
        ]
    );
    assert_eq!(rejections(&events).len(), 1, "{events:?}");
    let left = session.world().units().get(target).unwrap().strength();
    assert_eq!(left.lost(), 1);
}

#[test]
fn test_a_script_is_told_what_divisions_learned() {
    #[derive(Debug)]
    struct Untaught;
    impl ExperienceRules for Untaught {
        fn earned(&self, _: &Fighter, _: &Deed) -> Result<u32, String> {
            Ok(0)
        }
        fn reinforced(&self, fighter: &Fighter) -> Result<u32, String> {
            Ok(fighter.experience)
        }
    }
    let script = r#"
        fn plan(view, orders, rng) {
            let old = view.tiers[1];
            print(`${view.tiers.len()} ${old.id} ${old.name} ${old.from} ${old.chevrons} ${old.bonuses}`);
            for unit in view.units {
                print(`${unit.id} ${unit.experience} ${unit.tier} ${unit.dug_in}`);
            }
            for unit in view.board.mine {
                print(`${unit.id} ${unit.tier} ${unit.dug_in}`);
            }
            // how far a rival's is from the next is not its to know
            for unit in view.foreign_units + view.sightings {
                print(`${unit.tier} ${unit.experience}`);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, scouts| {
        let tier = |id: &str, from, bonuses| Tier {
            id: id.to_string(),
            name: id.to_uppercase(),
            from,
            chevrons: 1,
            bonuses,
        };
        let learned = Bonuses {
            attack: 2,
            digs_in_at_once: true,
            ..Bonuses::default()
        };
        let tiers = Tiers::new(vec![
            tier("new", 0, Bonuses::default()),
            tier("old", 50, learned),
        ]);
        world.set_experience(tiers.expect("they go up"), Box::new(Untaught));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        gate.unit_mut(scouts[0]).unwrap().set_experience(60);
        gate.remove_unit(scouts[1]);
        let mut rival = Unit::recruit(&scout_template(), player, at(8, 6));
        rival.set_experience(49);
        gate.insert_unit(rival);
    });
    assert_eq!(
        logged_by(ai, &end_turn(&mut session)),
        [
            "2 old OLD 50 1 #{\"attack\": 2, \"defence\": 0, \"digs_in_at_once\": true, \"movement\": 0, \
             \"overruns\": 0, \"recovery\": 0, \"shortage\": #{\"losing\": 0, \"no_attack\": 0, \
             \"suppressed\": 0}, \"sight\": 0}",
            "1 60 old true",
            "1 old true",
            "new ",
            "new ",
        ]
    );
}

#[test]
fn test_a_script_is_told_of_what_rivals_have_on_ground_it_explored() {
    let script = r#"
        fn plan(view, orders, rng) {
            for seat in view.foreign_settlements {
                print(`${seat.name} ${seat.stage} ${seat.owner} ${seat.tile == offset(8, 5)}`);
            }
            for outpost in view.foreign_outposts {
                print(`${outpost.template} ${outpost.level} ${outpost.tile == offset(9, 6)}`);
            }
            print(`${view.settlements_lost.len()} lost`);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, _| {
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        // one next to a scout, and one nobody has seen
        for (name, col, row) in [("Near", 8, 5), ("Far", 2, 1)] {
            let seat = Settlement::found(name.to_string(), player, at(col, row));
            gate.insert_settlement(seat);
        }
        let camp = SimulationID::new_abstract_id("camp");
        for (col, row) in [(9, 6), (2, 3)] {
            let order = Building::order(camp.clone(), player, Seat::Alone, at(col, row), 1);
            gate.insert_building(order);
        }
    });
    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        ["Near foothold 0 true", "camp 0 true", "0 lost"],
        "{events:?}"
    );
}

#[test]
fn test_a_script_looks_again_at_what_its_orders_came_to() {
    let script = r#"
        fn plan(view, orders, rng) {
            let scout = view.units[0];
            print(`${view.turn} ${view.step}: ${scout.movement_left.to_int()} left, sees ${view.foreign_units.len()}`);
            let goal = offset(4, 6);
            for next in view.neighbors(scout.tile) {
                if scout.movement_left > 0 && view.distance(next, goal) < view.distance(scout.tile, goal) {
                    orders.move_unit(scout.id, [next]);
                }
            }
            // nothing ordered the last time: there is nothing new to see
            orders.look_again();
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, _| {
        world.place_unit(Unit::recruit(&scout_template(), player, at(5, 6)));
    });
    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        [
            "1 1: 2 left, sees 0",
            "1 2: 1 left, sees 0",
            "1 3: 0 left, sees 1"
        ],
        "{events:?}"
    );
    assert!(rejections(&events).is_empty(), "{events:?}");
}

#[test]
fn test_a_script_that_fails_is_not_asked_again() {
    let script = r#"
        fn plan(view, orders, rng) {
            let scout = view.units[0];
            orders.look_again();
            orders.move_unit(scout.id, view.path_to(scout.id, view.neighbors(scout.tile)[0]));
            throw `step ${view.step}`;
        }
    "#;
    let Game {
        mut session,
        ai,
        scouts,
        ..
    } = game(script, ScriptLimits::default());
    let from = position(&session, scouts[0]);
    let events = end_turn(&mut session);
    let said = logged_by(ai, &events);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("step 1"), "{said:?}");
    assert_ne!(position(&session, scouts[0]), from, "its orders stand");
}

#[test]
fn test_a_script_finds_again_what_it_remembered_and_only_plain_data() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`${view.memory.goal} ${view.memory.turns}`);
            orders.remember("turns", (view.memory.turns ?? 0) + 1);
            switch view.turn {
                1 => orders.remember("goal", #{ tile: view.units[0].tile, kind: "claim" }),
                2 => {
                    orders.remember("goal", ());
                    orders.remember("rng", [rng]);
                }
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(script, ScriptLimits::default());
    let said: Vec<_> = (0..3)
        .map(|_| logged_by(ai, &end_turn(&mut session)))
        .collect();
    assert_eq!(said[0], [" "]);
    assert_eq!(
        said[1][0],
        "#{\"kind\": \"claim\", \"tile\": #{\"q\": 5, \"r\": 6}} 1"
    );
    assert!(
        said[1][1].contains("only numbers, text, lists and maps are remembered, not a Rng"),
        "{said:?}"
    );
    assert_eq!(said[2], [" 2"], "what it did before the error stands");
}

#[test]
fn test_a_script_is_told_where_it_last_saw_a_unit() {
    let script = r#"
        fn plan(view, orders, rng) {
            for unit in view.sightings {
                print(`${unit.template} ${unit.strength.active} ${unit.tile == offset(7, 6)} `
                    + `${unit.turns_ago} ${unit.in_sight} ${unit.has_left}`);
            }
            if view.turn == 1 {
                orders.move_unit(view.units[0].id, [offset(9, 6), offset(10, 6)]);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, _| {
        world.place_unit(Unit::recruit(&scout_template(), player, at(7, 6)));
    });
    let said: Vec<_> = (0..3)
        .map(|_| logged_by(ai, &end_turn(&mut session)))
        .collect();
    assert_eq!(said[0], ["scout 4 true 0 true false"]);
    assert_eq!(said[1], ["scout 4 true 1 false false"]);
    assert_eq!(said[2], ["scout 4 true 2 false false"]);
}

/// Two towns of the scripted nation, "Camp" with a scout of its on its district and "Town" to the west, and what
/// plays it given a charge out of them and the two scouts.
fn in_charge_of(
    script: &str,
    charge: impl FnOnce([SettlementId; 2], [UnitId; 2]) -> Charge,
) -> Game {
    let mut towns = Vec::new();
    let mut game = game_with(script, ScriptLimits::default(), |world, _, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        for (name, seat, district) in [("Camp", at(9, 6), at(8, 6)), ("Town", at(3, 6), at(3, 7))] {
            let town = gate.insert_settlement(Settlement::found(name.to_string(), ai, seat));
            let ground = gate.tile_mut(district).unwrap().artificial_mut();
            ground.set_owner(Some(ai));
            ground.set_district(Some(District::laid_out(town)));
            towns.push(town);
        }
    });
    let source = ScriptSource::new(SCRIPT_NAME, ScriptKind::Ai, script);
    let engine = ScriptEngine::load(&[source]).expect("it loaded once");
    let controller = engine.controller_for(game.ai, SEED).expect("an AI script");
    let controller = controller.with_charge(charge([towns[0], towns[1]], game.scouts));
    let slot = ControllerSlot::Ai(Box::new(controller));
    game.session.set_controller(game.ai, slot);
    game
}

#[test]
fn test_a_script_in_charge_of_part_of_a_nation_orders_that_part_alone() {
    let script = r#"
        fn plan(view, orders, rng) {
            let mine = view.settlements[0];
            let other = view.fellow_settlements[0];
            print(`${view.settlements.len()} ${mine.name}, ${view.fellow_settlements.len()} ${other.name}`);
            let scout = view.units[0];
            let fellow = view.fellow_units[0];
            print(`${view.units.len()} and ${view.fellow_units.len()}, ${fellow.tile == offset(9, 7)}`);
            // its own to order
            orders.move_unit(scout.id, [offset(7, 6)]);
            orders.construct_building("hut", offset(8, 6));
            // and not
            orders.move_unit(fellow.id, [offset(9, 8)]);
            orders.construct_building("hut", offset(3, 7));
            orders.upgrade_settlement(other.id);
            orders.build_outpost("hut", offset(7, 7));
            orders.trade(#{ metals: 1 });
        }
    "#;
    let Game {
        mut session,
        ai,
        scouts,
        ..
    } = in_charge_of(script, |[camp, _], [first, _]| Charge {
        settlements: Share::Only([camp].into()),
        units: Share::Only([first].into()),
    });

    let events = end_turn(&mut session);

    assert_eq!(logged_by(ai, &events), ["1 Camp, 1 Town", "1 and 1, true"]);
    assert_eq!(position(&session, scouts[0]), at(7, 6));
    assert_eq!(position(&session, scouts[1]), at(9, 7));
    let huts: Vec<_> = session.world().buildings().iter().collect();
    assert_eq!(huts.len(), 1);
    assert_eq!(huts[0].1.position(), at(8, 6));
    let reasons = rejections(&events);
    let reasons: Vec<_> = reasons
        .iter()
        .map(|event| match event {
            GameEvent::CommandRejected { reason, .. } => reason.as_str(),
            _ => "",
        })
        .collect();
    let whole = "only what runs the whole nation can order it";
    assert_eq!(reasons.len(), 5, "{reasons:?}");
    assert!(
        reasons[..3]
            .iter()
            .all(|reason| reason.ends_with("is in someone else's charge")),
        "{reasons:?}"
    );
    assert_eq!(reasons[3..], [whole, whole]);
}

#[test]
fn test_a_script_in_charge_of_units_alone_has_no_settlement_nor_building() {
    let script = r#"
        fn plan(view, orders, rng) {
            print(`${view.units.len()} ${view.settlements.len()} ${view.fellow_settlements.len()}`);
            print(`${view.buildings.len()}`);
            if view.turn == 1 { orders.construct_building("hut", offset(8, 6)); }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = in_charge_of(script, |_, _| Charge {
        settlements: Share::Only([].into()),
        units: Share::All,
    });
    let events = end_turn(&mut session);
    assert_eq!(logged_by(ai, &events), ["2 0 2", "0"]);
    assert_eq!(rejections(&events).len(), 1);
}

#[test]
fn test_a_script_plays_a_turn_out_before_it_orders_it() {
    let script = r#"
        // whatever attacks there are, or a step towards the camp
        fn options(board, unit) {
            let options = board.attacks(unit.id);
            for spot in board.reachable(unit.id) {
                if spot.tile == offset(6, 6) {
                    options.push(#{ to: spot.tile });
                }
            }
            options
        }
        fn judge(board, tally) {
            1000 * tally.taken.len() + 10 * tally.destroyed + tally.inflicted - tally.lost
        }
        fn plan(view, orders, rng) {
            let board = view.board;
            let best = board.search(#{
                units: view.units.map(|unit| unit.id),
                options: options,
                judge: judge,
                keep: 8
            });
            print(`${best.score} ${best.tally.destroyed} ${best.tally.taken.map(|prize| prize.from)}`);
            print(`${view.shortage.no_attack} turns without supply`);
            print(`${board.theirs.len()} then ${best.board.theirs.len()} of theirs, ${best.board.mine.len()} of mine`);
            for step in best.steps {
                if !step.path.is_empty() {
                    orders.move_unit(step.unit, step.path);
                }
                if step.attack != () {
                    orders.attack(step.unit, step.attack);
                }
                print(`${step.unit}: ${step.path.len()} tiles, attacks ${step.attack}`);
            }
        }
    "#;
    let guard = || {
        let id = SimulationID::new_abstract_id("guard");
        UnitTemplate::new(id, "guard_division".to_string(), 2, 2, 4, Recovery::All).fighting(6, 2)
    };
    let mut camp = None;
    let Game {
        mut session, ai, ..
    } = game_with(script, ScriptLimits::default(), |world, player, scouts| {
        let ai = world.units().get(scouts[0]).unwrap().owner();
        world.register_unit_template(guard());
        // the attacker loses nothing, and the defender a company each time
        world.set_combat_rules(
            CombatRules {
                swing: [0, 0, 100, 0, 0],
                attacker_loses: ByOdds::default(),
                defender_loses: ByOdds([1; 13]),
                defender_suppressed: ByOdds::default(),
                falls_back: ByOdds::default(),
                overruns: ByOdds::default(),
                cover: Cover::default(),
                armor: Armor::default(),
                pack: 0,
                zone_companies: 3,
                shortage: Shortage {
                    no_attack: 9,
                    suppressed: 9,
                    losing: 9,
                    loses: 1,
                },
            },
            SEED,
        );
        world.set_conquest_rules(Box::new(Kept));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        for scout in scouts {
            gate.remove_unit(scout);
        }
        gate.insert_settlement(Settlement::found("Home".to_string(), ai, at(10, 2)));
        camp =
            Some(gate.insert_settlement(Settlement::found("Camp".to_string(), player, at(6, 6))));
        let mut last = Unit::recruit(&guard(), player, at(6, 6));
        last.strength_mut().take(Damage {
            lost: 2,
            suppressed: 0,
        });
        gate.insert_unit(last);
        // only the last is close enough to walk in
        for (col, row) in [(8, 7), (8, 5), (8, 6)] {
            gate.insert_unit(Unit::recruit(&guard(), ai, at(col, row)));
        }
    });
    let events = end_turn(&mut session);
    let log = logged_by(ai, &events);
    // two attacks to be rid of it, and the third walks in
    assert_eq!(log[0], "2200 100 [0]", "{log:?}");
    assert_eq!(log[1], "9 turns without supply", "what the scenario says");
    assert_eq!(log[2], "1 then 0 of theirs, 3 of mine");
    assert_eq!(log.len(), 6, "{log:?}");
    assert!(log[5].ends_with("2 tiles, attacks "), "{log:?}");
    assert!(rejections(&events).is_empty(), "{events:?}");
    let camp = session.world().settlements().get(camp.unwrap()).unwrap();
    assert_eq!(camp.owner(), ai, "as it was played out");
}

#[test]
fn test_a_script_maps_out_what_it_makes_of_every_tile() {
    let script = r#"
        fn plan(view, orders, rng) {
            let near = offset(8, 6);
            let far = offset(3, 6);
            let danger = view.tile_map(0);
            danger.stamp(near, 10, 1, 3);
            // a handle: what a function does to it stays done
            worsen(danger, near);
            print(`${danger.at(near)} ${danger.at(offset(6, 6))} ${danger.at(far)}`);

            // in half points, over the ground it knows
            let ways = view.ways_from([near], 8, false);
            print(`${ways.at(near)} ${ways.at(offset(7, 6))} ${ways.at(far)}`);
            let close = view.tile_map(0);
            close.stamp(ways, 10, 0, 4);
            close.add(danger, -50);
            print(`${close.at(near)} ${close.at(offset(7, 6))}`);
            let best = close.highest([far, offset(7, 6), near]);
            print(`${best.tile == offset(7, 6)} ${best.figure} ${ways.highest([far])}`);
            let copy = close.copy();
            copy.set(far, 99);
            print(`${copy.highest().figure} ${close.at(far)}`);

            // around each tile, where it knows what is there
            let known = view.tile_map(#{ flat: 1 });
            let seen = view.in_sight_from(known, known, 1);
            print(`${known.at(near)} ${known.at(far)} ${seen.at(near)} ${seen.at(far)}`);
            let unknown = view.tile_map(#{ unknown: 7 });
            print(`${unknown.at(near)} ${unknown.at(far)}`);
            close.clamp(-3, 4);
            close.keep_where(ways);
            print(`${close.at(near)} ${close.at(far)}`);
            close.fill(8);
            print(`${close.at(near)} ${close.at(far)} ${view.turns_unseen.at(near)} ${view.turns_unseen.at(far)}`);
            close.set(far, ());
            print(`${close.at(far)}`);
        }
        fn worsen(danger, tile) {
            danger.stamp(tile, 10, 0, 1);
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(script, ScriptLimits::default());
    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        [
            "20 5 0", "0 2 ", "0 0", "false 0 ", "99 0", "1  7 ", " 7", "0 ", "0 8 0 ", "",
        ],
        "{events:?}"
    );
}

#[test]
fn test_a_script_chooses_and_says_who_goes_where() {
    let script = r#"
        fn plan(view, orders, rng) {
            let goals = [#{ key: "hill", worth: 60 }, #{ key: "town", worth: 65 }, #{ key: "sea", worth: 0 }];
            let score = |goal| #{ worth: goal.worth, chance: 50 };
            let best = pick(goals, (), 25, score);
            print(`${best.option.key}: ${best.why}`);
            // a mind does not change over so little
            for current in ["hill", #{ key: "hill" }] {
                let best = pick(goals, current, 25, score);
                print(`${best.option.key}: ${best.why}`);
            }
            print(rank(goals, (), 0, score).len());

            let tasks = [#{ name: "north", needs: 2, at: 0 }, #{ name: "south", needs: 10, at: 9 }];
            let units = [#{ id: 1, at: 8 }, #{ id: 2, at: 1 }, #{ id: 3, at: 5 }, #{ id: 4, at: 30 }];
            let groups = assign(tasks, units, |task, unit| {
                let distance = if unit.at > task.at { unit.at - task.at } else { task.at - unit.at };
                if distance > 10 { () } else { #{ suits: 20 - distance, brings: 2 } }
            });
            for group in groups {
                print(`${group.task.name}: ${group.units.map(|unit| unit.id)} brings ${group.brings}`);
            }
        }
    "#;
    let Game {
        mut session, ai, ..
    } = game(script, ScriptLimits::default());
    let events = end_turn(&mut session);
    assert_eq!(
        logged_by(ai, &events),
        [
            "town: chance 50 x worth 65 = 32.5%",
            "hill: chance 50 x worth 60, +25% as the current one = 37.5%",
            "hill: chance 50 x worth 60, +25% as the current one = 37.5%",
            "2",
            "north: [2] brings 2",
            "south: [1, 3] brings 4",
        ],
        "{events:?}"
    );
}

#[test]
fn test_what_a_script_gets_wrong_about_the_bricks_is_told() {
    for (call, expected) in [
        (
            "view.tile_map(1).stamp(offset(1, 1), 5, 3, 3)",
            "it has to be gone further",
        ),
        (
            "view.tile_map(5000000000)",
            "5000000000 is too much for a tile map",
        ),
        (
            "view.tile_map(#{ swamp: 1 })",
            "there is no swamp on a map: only unknown, deep_water",
        ),
        (
            "view.tile_map(#{ flat: \"1\" })",
            "flat is given a whole number",
        ),
        (
            "view.in_sight_from(view.tile_map(1), view.tile_map(1), -1)",
            "-1 is no number of tiles to see",
        ),
        (
            "view.ways_from([1], 4, false)",
            "a tile was expected, not 1",
        ),
        (
            "view.board.search(#{ units: [], options: |b, u| [], judge: |b, t| 0, keep: 0 })",
            "a search keeps from 1 to 64 turns",
        ),
        (
            "view.board.search(#{ units: [], options: |b, u| [], judge: |b, t| 0, kept: 4 })",
            "a search has no `kept`; it takes units, options, judge, keep",
        ),
        (
            "view.board.search(#{ units: [], options: 1, judge: |b, t| 0, keep: 4 })",
            "a search's `options` is a function",
        ),
        (
            "assign([#{ name: \"a\" }], [1], |task, unit| 1)",
            "a task is a map with what it `needs`",
        ),
        (
            "assign([#{ needs: 1 }], [1], |task, unit| #{ suits: 1 })",
            "a unit's `brings` has to be a whole number",
        ),
    ] {
        let script = format!("fn plan(view, orders, rng) {{ {call}; }}");
        let Game {
            mut session, ai, ..
        } = game(&script, ScriptLimits::default());
        let events = end_turn(&mut session);
        let log = logged_by(ai, &events).join("\n");
        assert!(log.contains(expected), "{call}: {log}");
    }
}

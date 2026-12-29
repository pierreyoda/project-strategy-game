//! The default AI at war: what it raises, where it goes and whom it attacks, staged on small maps with the rules and
//! the figures of the default scenario.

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
        vegetation::Vegetation,
    },
    simulation::{
        fog::TileVisibility,
        ids::{NationId, SimulationID},
        military::Unit,
        nations::Nation,
        resources::{Resource, ResourceDataStore, ResourceQuantity},
        settlements::{Settlement, SettlementStage},
        strength::Damage,
    },
};
use asterra_scripting::{ScriptEngine, ScriptKind, ScriptSource};

use common::{DEFAULT_AI, DEFAULT_SCENARIO, Files, ai_modules};

const SEED: GameSeed = 20_261_229;

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// What a nation starts a stage with.
#[derive(Default)]
struct Side<'a> {
    /// The first is its capital: where, its stage and its people.
    towns: &'a [(i16, i16, SettlementStage, u32)],
    units: &'a [(&'a str, i16, i16)],
    stock: &'a [(Resource, ResourceQuantity)],
    income: &'a [(Resource, ResourceQuantity)],
}

struct Game {
    session: GameSession,
    /// Played by the default AI. The other nation is the player's, who does nothing.
    ai: NationId,
}

/// A game on a map drawn with a character a tile: `~` water, `^` mountains, `n` hills, `f` forest, any other flat.
fn staged(rows: &[&str], ours: Side<'_>, theirs: Side<'_>) -> Game {
    staged_with(rows, ours, theirs, |_, _| {})
}

/// `staged`, with `set_up` given the last word.
fn staged_with(
    rows: &[&str],
    ours: Side<'_>,
    theirs: Side<'_>,
    set_up: impl FnOnce(&mut World, [NationId; 2]),
) -> Game {
    let script =
        |name: &str, kind, files: Files| ScriptSource::new(name, kind, files.iter().copied());
    let scripts = [
        script("default", ScriptKind::Scenario, DEFAULT_SCENARIO),
        script("default_ai", ScriptKind::Ai, DEFAULT_AI),
    ];
    let scripts: Vec<_> = ai_modules().into_iter().chain(scripts).collect();
    let engine = ScriptEngine::load(&scripts).expect("the default scripts load");
    let scenario = engine.scenario().expect("there is one");

    let shape = RectangularHexMapShape::new(rows[0].len() as i16, rows.len() as i16);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let drawn = rows.concat();
    let kinds = drawn.chars().map(|drawn| match drawn {
        '~' => TerrainKind::ShallowWater,
        '^' => TerrainKind::Mountains,
        'n' => TerrainKind::Hills,
        _ => TerrainKind::Flat,
    });
    world.paint_terrain(&kinds.collect::<Vec<_>>());
    let grown = drawn.chars().map(|drawn| match drawn {
        'f' => Vegetation::Forest,
        _ => Vegetation::None,
    });
    world.paint_vegetation(&grown.collect::<Vec<_>>());

    let templates: Vec<_> = scenario.unit_templates().collect();
    for template in &templates {
        world.register_unit_template(template.clone());
    }
    for template in scenario.building_templates() {
        world.register_building_template(template);
    }
    world.set_settlement_levels(scenario.settlement_levels());
    world.set_people_rules(scenario.people_rules());
    world.set_storage(scenario.storage());
    world.set_road_rules(scenario.road_rules().expect("it has roads"));
    world.set_market_rules(scenario.market_rules().expect("it has a market"));
    world.set_combat_rules(scenario.combat_rules().expect("it has combat"), SEED);
    world.set_district_rules(Box::new(
        scenario.district_rules().expect("it has districts"),
    ));
    world.set_outpost_rules(Box::new(scenario.outpost_rules().expect("it has outposts")));
    world.set_conquest_rules(Box::new(scenario.conquest_rules().expect("it has capture")));

    let sides = [ours, theirs];
    let nations = ["ours", "theirs"].map(|name| {
        let mut nation = Nation::new(SimulationID::new_abstract_id(name), name.to_string());
        nation.set_power_supply(8);
        world.register_nation(nation)
    });
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    for (nation, side) in nations.into_iter().zip(&sides) {
        for (index, &(col, row, stage, people)) in side.towns.iter().enumerate() {
            let mut town = Settlement::found(format!("Town {index}"), nation, at(col, row));
            while town.stage() != stage {
                town.start_upgrade(1);
                town.advance_works();
            }
            let town = gate.insert_settlement(town);
            gate.set_population(town, people);
            let around = gate.world().tiles_within(at(col, row), 1);
            for tile in around {
                let tile = gate.world().tile_coords(tile).unwrap();
                let ground = gate.tile_mut(tile).unwrap().artificial_mut();
                ground.set_owner(Some(nation));
            }
        }
        for &(id, col, row) in side.units {
            let template = templates.iter().find(|template| template.r#type() == id);
            let unit = Unit::recruit(template.expect(id), nation, at(col, row));
            gate.insert_unit(unit);
        }
        let held = gate.nation_mut(nation).unwrap().resources_mut();
        for &(resource, amount) in side.stock {
            held.replenish(resource, amount);
        }
        for &(resource, amount) in side.income {
            // what a nation has none of has no income either
            held.replenish(resource, 20);
            held.set_income(resource, amount);
        }
    }
    set_up(&mut world, nations);
    let [ai, player] = nations;
    let mut session = GameSession::new(world, SEED, player);
    let controller = engine.controller_for(ai, SEED).expect("there is an AI");
    session.set_controller(ai, ControllerSlot::Ai(Box::new(controller)));
    session.drain_events();
    Game { session, ai }
}

/// Resolve so many turns, and hand back what the AI ordered on the way, each with its turn: no order of its may be
/// refused, nor its script fail.
fn orders_over(game: &mut Game, turns: u32) -> Vec<(u32, GameCommand)> {
    let before = game.session.command_log().len();
    for _ in 0..turns {
        game.session.begin_turn().expect("nobody has won yet");
        while !matches!(
            game.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        for event in game.session.drain_events() {
            let failed = matches!(
                &event,
                GameEvent::CommandRejected { .. } | GameEvent::ControllerLog { .. }
            );
            assert!(!failed, "turn {}: {event:?}", game.session.turn());
        }
    }
    let ordered = game.session.command_log().iter().skip(before);
    ordered
        .filter(|logged| logged.nation == game.ai)
        .map(|logged| (logged.turn, logged.command.clone()))
        .collect()
}

/// The divisions it ordered, with the turn of each.
fn raised(orders: &[(u32, GameCommand)]) -> Vec<(u32, String)> {
    let raised = orders.iter().filter_map(|(turn, order)| match order {
        GameCommand::RaiseUnit { template, .. } => Some((*turn, template.name().to_string())),
        _ => None,
    });
    raised.collect()
}

/// How many times it bought arms.
fn arms_bought(orders: &[(u32, GameCommand)]) -> usize {
    let bought = orders.iter().filter(|(_, order)| {
        matches!(order, GameCommand::Trade { lots } if lots.contains_key(&Resource::SmallArms))
    });
    bought.count()
}

/// Have a nation know the whole map, as it is now.
fn explore(world: &mut World, nation: NationId) {
    let tiles = world.shape().tiles_count();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(world, &mut changes);
    let fog = gate.fog_mut(nation).expect("every nation has its fog");
    (0..tiles).for_each(|tile| fog.reveal(tile));
}

/// Open ground, the sea on both sides of it.
const PLAIN: [&str; 11] = ["~..........................~"; 11];

/// Enough of all a settlement and its people take not to be in want of anything.
const WELL_OFF: &[(Resource, ResourceQuantity)] = &[
    (Resource::Credits, 60),
    (Resource::Metals, 10),
    (Resource::Food, 30),
    (Resource::Water, 30),
];

#[test]
fn test_it_raises_a_division_once_it_has_the_people_and_the_arms() {
    let game = |stage, people| {
        let ours = Side {
            towns: &[(6, 5, stage, people)],
            units: &[("recon_division", 6, 5)],
            stock: &[(Resource::Credits, 900), (Resource::SmallArms, 3_000)],
            income: WELL_OFF,
        };
        staged(&PLAIN, ours, Side::default())
    };
    let first = |stage, people| raised(&orders_over(&mut game(stage, people), 4));
    let raised = first(SettlementStage::Colony, 2_600);
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(raised[0].1, "infantry_division");
    // too many would leave
    assert!(first(SettlementStage::Colony, 2_050).is_empty());
    assert!(first(SettlementStage::Foothold, 1_400).is_empty());
}

#[test]
fn test_it_buys_the_arms_it_lacks_with_what_no_settlement_waits_for() {
    let game = |credits| {
        let ours = Side {
            towns: &[(6, 5, SettlementStage::Colony, 2_900)],
            units: &[("recon_division", 6, 5)],
            stock: &[(Resource::Credits, credits), (Resource::Metals, 500)],
            // no metals come in for a factory
            income: &[
                (Resource::Credits, 60),
                (Resource::Food, 30),
                (Resource::Water, 30),
            ],
        };
        staged(&PLAIN, ours, Side::default())
    };
    let orders = orders_over(&mut game(3_500), 6);
    assert_eq!(
        (raised(&orders).len(), arms_bought(&orders)),
        (1, 1),
        "{orders:?}"
    );
    // its next level takes 800, and comes first
    let orders = orders_over(&mut game(900), 6);
    assert_eq!(
        (raised(&orders).len(), arms_bought(&orders)),
        (0, 0),
        "{orders:?}"
    );
    // it puts some of what comes in aside all the same, and gets there
    let orders = orders_over(&mut game(900), 60);
    assert!(!raised(&orders).is_empty(), "{orders:?}");
}

/// A nation with all it takes to make its own arms, where nobody sells any: at (6, 5), its rivals at (18, 5).
fn where_nobody_sells_arms() -> Game {
    let ours = Side {
        towns: &[(6, 5, SettlementStage::Colony, 2_900)],
        units: &[("recon_division", 6, 5)],
        stock: &[(Resource::Credits, 6_000), (Resource::Metals, 3_000)],
        income: WELL_OFF,
    };
    // it knows where they are
    let theirs = Side {
        towns: &[(18, 5, SettlementStage::Foothold, 900)],
        // for the game to go on
        units: &[
            ("heavy_tank_division", 18, 5),
            ("heavy_tank_division", 18, 4),
        ],
        ..Side::default()
    };
    staged_with(&PLAIN, ours, theirs, |world, [ours, _]| {
        let mut rules = world.market_rules().expect("there is one").clone();
        rules.goods.remove(&Resource::SmallArms);
        rules.goods.remove(&Resource::Vehicles);
        world.set_market_rules(rules);
        explore(world, ours);
    })
}

#[test]
fn test_it_builds_a_fort_and_a_factory_where_nobody_sells_arms() {
    let mut game = where_nobody_sells_arms();
    let orders = orders_over(&mut game, 30);
    let built: Vec<_> = orders
        .iter()
        .filter_map(|(_, order)| match order {
            GameCommand::BuildOutpost { template, tile } if template.name() == "fort" => {
                Some(("fort", *tile))
            }
            GameCommand::ConstructBuilding { template, tile }
                if template.name() == "small_arms_factory" =>
            {
                Some(("factory", *tile))
            }
            _ => None,
        })
        .collect();
    let [("fort", fort), ("factory", factory)] = built[..] else {
        panic!("{built:?}");
    };
    let shape = game.session.world().shape();
    assert_eq!(shape.distance(fort, factory), 1);
    assert_eq!(shape.distance(fort, at(6, 5)), 3);
    assert!(shape.distance(fort, at(18, 5)) < 12, "on their side");
    assert!(!raised(&orders).is_empty(), "with what the factory made");
}

#[test]
fn test_it_switches_off_a_factory_while_there_is_no_room_for_what_it_makes() {
    let mut game = where_nobody_sells_arms();
    let orders = orders_over(&mut game, 150);
    let switched: Vec<_> = orders
        .iter()
        .filter_map(|(turn, order)| match order {
            GameCommand::SwitchBuildings { buildings, on } => Some((*turn, buildings[0], *on)),
            _ => None,
        })
        .filter(|&(_, building, _)| {
            let building = game.session.world().buildings().get(building).unwrap();
            building.template().name() == "small_arms_factory"
        })
        .collect();
    let on: Vec<_> = switched.iter().map(|&(_, _, on)| on).collect();
    assert_eq!(on[..1], [false], "{switched:?}");
    // off, then on, then off: never the same twice
    assert!(on.windows(2).all(|two| two[0] != two[1]), "{switched:?}");
}

#[test]
fn test_it_raises_no_more_than_what_it_makes_can_keep() {
    let game = |credits| {
        let ours = Side {
            towns: &[(6, 5, SettlementStage::Colony, 4_900)],
            units: &[("recon_division", 6, 5)],
            // rich, but with nothing to build an industry with
            stock: &[(Resource::Credits, 30_000)],
            income: &[
                (Resource::Credits, credits),
                (Resource::Food, 30),
                (Resource::Water, 30),
            ],
        };
        staged(&PLAIN, ours, Side::default())
    };
    let armies = [0, 60].map(|credits| {
        let mut game = game(credits);
        orders_over(&mut game, 70);
        let world = game.session.world();
        let ours = world
            .units()
            .iter()
            .filter(|(_, unit)| unit.owner() == game.ai);
        ours.count()
    });
    // the garrison and those to attack with, and the scout
    assert_eq!(armies[1], 8);
    assert!((2..8).contains(&armies[0]), "{armies:?}");
}

/// Every tile a unit of the AI's was on at the end of each of so many turns, by the order they came in.
fn whereabouts(game: &mut Game, turns: u32) -> Vec<Vec<CubeCoords>> {
    let stops = (0..turns).map(|_| {
        orders_over(game, 1);
        let units = game.session.world().units().iter();
        let ours = units.filter(|(_, unit)| unit.owner() == game.ai);
        ours.map(|(_, unit)| unit.position()).collect()
    });
    stops.collect()
}

fn at_home(units: &[(&'static str, i16, i16)]) -> Side<'static> {
    Side {
        towns: &[(6, 5, SettlementStage::Foothold, 900)],
        units: Box::leak(units.to_vec().into_boxed_slice()),
        stock: &[(Resource::Credits, 100)],
        income: WELL_OFF,
    }
}

#[test]
fn test_one_scouts_the_land_one_holds_the_town_and_the_last_looks_around_it() {
    let ours = at_home(&[
        ("infantry_division", 7, 5),
        ("infantry_division", 7, 6),
        ("recon_division", 6, 5),
    ]);
    let mut game = staged(&PLAIN, ours, Side::default());
    let turns = whereabouts(&mut game, 14);
    let world = game.session.world();
    let shape = world.shape();
    let fog = world.fog_of(game.ai).unwrap();
    let land = shape.coords().enumerate();
    let unseen = land.filter(|(index, tile)| {
        let col = OffsetCoords::from(*tile).col();
        (1..28).contains(&col) && fog.visibility(*index) == TileVisibility::Unexplored
    });
    // but for a few corners that are worth no detour
    assert!(unseen.count() <= 6, "{turns:?}");
    let supply = world.supply_of(game.ai).expect("there is supply");
    // the scout has to leave it first
    for stops in &turns[1..] {
        assert_eq!(stops[0], at(6, 5), "in town");
        let tile = shape.index_of(stops[1]).unwrap();
        assert!(supply.contains(tile as usize), "{:?}", stops[1]);
    }
}

#[test]
fn test_a_scout_keeps_out_of_reach_of_what_could_attack_it() {
    let theirs = Side {
        units: &[
            ("infantry_division", 16, 4),
            ("infantry_division", 16, 6),
            ("heavy_tank_division", 17, 5),
        ],
        ..Side::default()
    };
    let mut game = staged(&PLAIN, at_home(&[("recon_division", 6, 5)]), theirs);
    let shape = game.session.world().shape();
    for stops in whereabouts(&mut game, 20) {
        for rival in [at(16, 4), at(16, 6), at(17, 5)] {
            // they go two tiles, and attack the next
            assert!(shape.distance(stops[0], rival) > 3, "{:?}", stops[0]);
        }
    }
}

#[test]
fn test_divisions_come_back_when_a_rival_comes_for_their_town() {
    let home = |units, theirs| {
        let theirs = Side {
            units: theirs,
            ..Side::default()
        };
        staged_with(&PLAIN, at_home(units), theirs, |world, [ours, _]| {
            explore(world, ours);
        })
    };
    let away = [
        ("infantry_division", 6, 5),
        ("infantry_division", 12, 2),
        ("motorized_division", 12, 8),
        ("recon_division", 9, 5),
    ];
    // two divisions in sight of its scout, two turns from town
    let coming = [
        ("infantry_division", 12, 5),
        ("motorized_division", 13, 5),
        ("infantry_division", 12, 6),
    ];
    let shape = home(&away, &[]).session.world().shape();
    let around = |theirs: &'static [_]| {
        let turns = whereabouts(&mut home(&away, theirs), 4);
        let last = turns.last().unwrap();
        let close = last[..3]
            .iter()
            .filter(|&&stop| shape.distance(stop, at(6, 5)) <= 1);
        close.count()
    };
    assert_eq!(around(Box::leak(Box::new(coming))), 2, "enough to hold");
    assert_eq!(around(&[]), 1, "or else only one stays in");
}

#[test]
fn test_a_scout_stays_in_a_town_in_danger_that_nobody_else_can_hold() {
    let tanks = || Side {
        units: &[("heavy_tank_division", 8, 5), ("heavy_tank_division", 7, 7)],
        ..Side::default()
    };
    let mut game = staged(&PLAIN, at_home(&[("recon_division", 7, 5)]), tanks());
    for stops in whereabouts(&mut game, 3) {
        assert_eq!(stops, [at(6, 5)], "in town");
    }
    // with a division for that, it is free to go
    let ours = at_home(&[("infantry_division", 6, 5), ("recon_division", 5, 5)]);
    let mut game = staged(&PLAIN, ours, tanks());
    let stops = whereabouts(&mut game, 1).remove(0);
    assert_eq!(stops[0], at(6, 5));
    assert_ne!(stops[1], at(5, 5));
}

#[test]
fn test_the_last_division_holds_the_town_rather_than_look_around() {
    let mut game = staged(
        &PLAIN,
        at_home(&[("infantry_division", 7, 5)]),
        Side::default(),
    );
    for stops in whereabouts(&mut game, 6) {
        assert_eq!(stops, [at(6, 5)], "in town");
    }
    // where a scout goes and looks
    let mut game = staged(
        &PLAIN,
        at_home(&[("recon_division", 7, 5)]),
        Side::default(),
    );
    let turns = whereabouts(&mut game, 6);
    assert!(turns.iter().any(|stops| stops[0] != at(6, 5)), "{turns:?}");
}

#[test]
fn test_a_company_lost_is_replaced_before_another_division_is_raised() {
    let ours = Side {
        towns: &[(6, 5, SettlementStage::Colony, 2_900)],
        units: &[("infantry_division", 6, 5), ("recon_division", 7, 5)],
        stock: &[(Resource::Credits, 900), (Resource::SmallArms, 3_000)],
        income: WELL_OFF,
    };
    let mut game = staged_with(&PLAIN, ours, Side::default(), |world, _| {
        wear(world, at(6, 5), 2);
    });
    let orders = orders_over(&mut game, 4);
    let of_interest = orders.iter().filter_map(|(_, order)| match order {
        GameCommand::ReplaceCompany { .. } => Some("replaced"),
        GameCommand::RaiseUnit { .. } => Some("raised"),
        _ => None,
    });
    let of_interest: Vec<_> = of_interest.collect();
    assert_eq!(of_interest[..2], ["replaced"; 2], "{orders:?}");
}

/// A field where its rival has a town within reach, and another far away for the game to go on. Each of the rival's units
/// comes with the companies it has lost.
fn next_door(units: &[(&'static str, i16, i16)], guard: &[(&'static str, i16, i16, u8)]) -> Game {
    let theirs: Vec<_> = guard
        .iter()
        .map(|&(id, col, row, _)| (id, col, row))
        .collect();
    let theirs = Side {
        towns: &[
            (14, 5, SettlementStage::Foothold, 900),
            (25, 5, SettlementStage::Foothold, 900),
        ],
        units: &theirs,
        ..Side::default()
    };
    staged_with(&PLAIN, at_home(units), theirs, |world, [ours, _]| {
        explore(world, ours);
        for &(_, col, row, lost) in guard {
            wear(world, at(col, row), lost);
        }
    })
}

/// Have the unit on a tile lose some of its companies.
fn wear(world: &mut World, tile: CubeCoords, lost: u8) {
    let units = world.units().iter();
    let there: Vec<_> = units
        .filter(|(_, unit)| unit.position() == tile)
        .map(|(id, _)| id)
        .collect();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(world, &mut changes);
    let unit = gate.unit_mut(there[0]).unwrap();
    unit.strength_mut().take(Damage {
        lost,
        suppressed: 0,
    });
}

/// Whose the settlement on a tile is.
fn holder(game: &Game, tile: CubeCoords) -> NationId {
    let mut settlements = game.session.world().settlements().iter();
    let (_, there) = settlements
        .find(|(_, settlement)| settlement.position() == tile)
        .expect("there is one");
    there.owner()
}

/// How many times it attacked.
fn attacks(orders: &[(u32, GameCommand)]) -> usize {
    let attacks = orders
        .iter()
        .filter(|(_, order)| matches!(order, GameCommand::AttackUnit { .. }));
    attacks.count()
}

#[test]
fn test_it_walks_into_an_empty_town_within_reach() {
    let mut game = next_door(
        &[
            ("infantry_division", 6, 5),
            ("infantry_division", 9, 5),
            ("recon_division", 10, 6),
        ],
        &[],
    );
    assert_ne!(holder(&game, at(14, 5)), game.ai);
    orders_over(&mut game, 6);
    assert_eq!(holder(&game, at(14, 5)), game.ai);
}

#[test]
fn test_it_sees_to_a_town_it_took_as_to_its_own() {
    let mut game = next_door(
        &[
            ("infantry_division", 6, 5),
            ("infantry_division", 12, 5),
            ("recon_division", 9, 5),
        ],
        // for the game to go on
        &[
            ("heavy_tank_division", 25, 5, 0),
            ("heavy_tank_division", 25, 4, 0),
        ],
    );
    // a refused order fails it
    let orders = orders_over(&mut game, 80);
    assert_eq!(holder(&game, at(14, 5)), game.ai);
    let mut settlements = game.session.world().settlements().iter();
    let (taken, _) = settlements
        .find(|(_, settlement)| settlement.position() == at(14, 5))
        .unwrap();
    let there: Vec<_> = orders
        .iter()
        .filter(|(_, order)| match order {
            GameCommand::LayOutDistrict { settlement, .. }
            | GameCommand::UpgradeSettlement { settlement } => *settlement == taken,
            _ => false,
        })
        .collect();
    assert!(!there.is_empty(), "{orders:?}");
    let units = game.session.world().units().iter();
    let mut ours = units.filter(|(_, unit)| unit.owner() == game.ai);
    assert!(ours.any(|(_, unit)| unit.position() == at(14, 5)), "held");
}

#[test]
fn test_it_attacks_only_when_it_is_worth_it() {
    let army = [
        ("infantry_division", 6, 5),
        ("infantry_division", 12, 5),
        ("recon_division", 9, 5),
    ];
    let guard = [
        ("heavy_tank_division", 14, 5, 0),
        ("infantry_division", 14, 4, 0),
    ];
    let mut game = next_door(&army, &guard);
    assert_eq!(attacks(&orders_over(&mut game, 5)), 0, "far too strong");

    let mut game = next_door(&army, &[("motorized_division", 13, 5, 4)]);
    assert!(attacks(&orders_over(&mut game, 1)) > 0, "on its last legs");
}

#[test]
fn test_an_attack_opens_the_way_for_the_next_division() {
    let mut game = next_door(
        &[
            ("infantry_division", 6, 5),
            ("light_tank_division", 12, 5),
            ("light_tank_division", 12, 6),
            ("recon_division", 9, 5),
        ],
        &[("infantry_division", 14, 5, 6)],
    );
    let orders = orders_over(&mut game, 1);
    assert!(attacks(&orders) > 0, "{orders:?}");
    assert_eq!(holder(&game, at(14, 5)), game.ai, "{orders:?}");
}

#[test]
fn test_an_army_gathers_before_it_goes() {
    let mut game = next_door(
        &[
            ("infantry_division", 6, 5),
            ("light_tank_division", 10, 5),
            ("light_tank_division", 3, 3),
            ("light_tank_division", 3, 7),
            // it sees who holds the town
            ("recon_division", 11, 5),
        ],
        // what holds the town is more than one of them can take on
        &[("infantry_division", 14, 5, 4)],
    );
    let shape = game.session.world().shape();
    let mut first = None;
    for turn in 1..=12 {
        let units = game.session.world().units().iter();
        let tanks = units.filter(|(_, unit)| unit.template().name() == "light_tank_division");
        let close = tanks.filter(|(_, unit)| shape.distance(unit.position(), at(14, 5)) <= 5);
        let close = close.count();
        if attacks(&orders_over(&mut game, 1)) > 0 {
            first = Some((turn, close));
            break;
        }
    }
    let (turn, close) = first.expect("it attacks once they are all there");
    assert!(turn > 1 && close >= 2, "on turn {turn}, with {close} there");
}

#[test]
fn test_an_army_too_weak_for_what_it_wants_waits_where_it_has_supply() {
    let mut game = next_door(
        &[
            ("infantry_division", 6, 5),
            ("infantry_division", 10, 5),
            ("infantry_division", 3, 3),
            ("light_tank_division", 3, 7),
            // it sees who holds the town
            ("recon_division", 11, 5),
        ],
        &[("heavy_tank_division", 14, 5, 0)],
    );
    assert_eq!(attacks(&orders_over(&mut game, 12)), 0);
    let units = game.session.world().units().iter();
    let ours = units
        .filter(|(_, unit)| unit.owner() == game.ai && unit.template().name() != "recon_division");
    let waiting: Vec<_> = ours
        .map(|(_, unit)| (unit.position(), unit.turns_unsupplied()))
        .collect();
    assert_eq!(waiting.len(), 4);
    assert!(waiting.iter().all(|&(_, turns)| turns == 0), "{waiting:?}");
}

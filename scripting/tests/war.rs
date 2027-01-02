//! The default AI at war: what it raises, where it goes and whom it attacks, staged on small maps with the rules and
//! the figures of the default scenario.

mod common;
#[path = "common/staged.rs"]
mod staged;

use asterra_core::{
    game::{
        ai::NationView,
        commands::GameCommand,
        journal::TurnChanges,
        state::{World, WorldMut},
    },
    hex_map::coordinates::{CubeCoords, OffsetCoords},
    simulation::{
        fog::TileVisibility, ids::NationId, resources::Resource, settlements::SettlementStage,
        strength::Damage,
    },
};

use asterra_scripting::ScriptEngine;

use common::{default_scenario, with_modules};
use staged::{
    Game, PLAIN, Side, WELL_OFF, at, orders_over, raided, raided_with, raised, staged, staged_with,
};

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

/// Have the camp raid the town once, by the time raids take more than one division to hold off.
const RAID: &str = r#"
    for lair in view.lairs {
        if view.memory.raided == () && view.turn >= 25 {
            orders.raid(lair.id, view.marks[0].tile, ["bandit_band"]);
            orders.remember("raided", true);
        }
    }
"#;

/// The turn the camp orders its raid on.
fn until_raided(game: &mut Game) -> u32 {
    for turn in 1..30 {
        orders_over(game, 1);
        let mut orders = game.session.command_log().iter();
        if orders.any(|logged| matches!(logged.command, GameCommand::Raid { .. })) {
            return turn;
        }
    }
    panic!("it never is strong enough");
}

#[test]
fn test_divisions_come_back_for_a_raid_they_were_warned_of() {
    let units = [
        ("infantry_division", 6, 5),
        ("infantry_division", 11, 2),
        ("infantry_division", 11, 8),
    ];
    let warned = until_raided(&mut raided(&PLAIN, at_home(&units), (24, 5), RAID));
    let around = |plan| {
        let mut game = raided(&PLAIN, at_home(&units), (24, 5), plan);
        let shape = game.session.world().shape();
        // it gathers for three turns, far from anyone who could see it
        let turns = whereabouts(&mut game, warned + 3);
        let last = turns.last().unwrap();
        let close = last
            .iter()
            .filter(|&&stop| shape.distance(stop, at(6, 5)) <= 1);
        close.count()
    };
    assert_eq!(around(RAID), 2, "enough for those who come");
    assert_eq!(around(""), 1, "or else only one stays in");
}

#[test]
fn test_it_clears_a_lair_it_is_strong_enough_for() {
    let units = [
        ("recon_division", 10, 5),
        ("infantry_division", 6, 5),
        ("infantry_division", 8, 5),
        ("infantry_division", 8, 6),
    ];
    let standing = |units| {
        let mut game = raided(&PLAIN, at_home(units), (13, 5), "");
        orders_over(&mut game, 15);
        let world = game.session.world();
        let mut lairs = world.buildings().iter();
        lairs.any(|(_, building)| building.as_lair().is_some())
    };
    assert!(!standing(&units), "a band holds it on its own");
    assert!(standing(&units[..2]), "nobody would be left in town");
}

#[test]
fn test_it_pays_raiders_to_go_elsewhere_and_keeps_its_word() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).unwrap();
    let (table, rules) = engine.scenario().unwrap().incidents().unwrap();
    let ours = || Side {
        stock: &[(Resource::Credits, 900)],
        ..at_home(&[
            ("recon_division", 10, 5),
            ("infantry_division", 6, 5),
            ("infantry_division", 8, 5),
            ("infantry_division", 8, 6),
            ("infantry_division", 8, 4),
        ])
    };
    let camp = (20, 5);
    let stands = |game: &Game| {
        let mut lairs = game.session.world().buildings().iter();
        lairs.any(|(_, building)| building.as_lair().is_some())
    };
    let mut unasked = raided(&PLAIN, ours(), camp, RAID);
    let warned = until_raided(&mut unasked);
    orders_over(&mut unasked, 24);
    assert!(!stands(&unasked), "it goes and clears it");

    let mut game = raided_with(&PLAIN, ours(), camp, RAID, |world| {
        world.set_incident_rules(table, Box::new(rules), 7);
    });
    // the other nation has events too, with a player to answer them
    let mut resolve = || {
        let player = game.session.local_player();
        let nation = game.session.world().nations().get(player).unwrap();
        let waiting = nation.incidents().waiting().iter();
        let answers = waiting.map(|event| GameCommand::AnswerEvent {
            event: event.number,
            option: event.scene.default_choice().unwrap().id.clone(),
        });
        for answer in answers.collect::<Vec<_>>() {
            game.session.submit(answer).expect("it can be chosen");
        }
        let orders = orders_over(&mut game, 1);
        let view = NationView::new(game.session.world(), game.ai);
        (orders, view.truces().count(), stands(&game))
    };
    let paid = (0..=warned + 1).any(|_| {
        let (orders, ..) = resolve();
        let mut answers = orders.iter().filter_map(|(_, order)| match order {
            GameCommand::AnswerEvent { option, .. } => Some(option),
            _ => None,
        });
        answers.any(|option| option == "pay")
    });
    assert!(paid, "that is less than what it stands to lose");
    for _ in 0..25 {
        let (_, truces, stands) = resolve();
        assert_eq!((truces, stands), (1, true));
    }
}

#[test]
fn test_it_arms_sooner_while_raiders_are_after_it() {
    let second_raised = |plan| {
        let ours = Side {
            towns: &[(6, 5, SettlementStage::Colony, 3_600)],
            units: &[("infantry_division", 6, 5), ("recon_division", 7, 5)],
            stock: &[(Resource::Credits, 100)],
            income: &[
                (Resource::Credits, 60),
                (Resource::Food, 40),
                (Resource::Water, 40),
            ],
        };
        let mut game = raided(&PLAIN, ours, (24, 5), plan);
        let raised = raised(&orders_over(&mut game, 60));
        raised.get(1).map(|(turn, _)| *turn)
    };
    let (raided, left_alone) = (second_raised(RAID), second_raised(""));
    assert!(
        raided.is_some() && raided < left_alone,
        "{raided:?} and {left_alone:?}"
    );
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
    next_door_with(units, guard, |_, _| {})
}

/// `next_door`, with `set_up` given the last word.
fn next_door_with(
    units: &[(&'static str, i16, i16)],
    guard: &[(&'static str, i16, i16, u8)],
    set_up: impl FnOnce(&mut World, [NationId; 2]),
) -> Game {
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
    staged_with(&PLAIN, at_home(units), theirs, |world, nations| {
        explore(world, nations[0]);
        for &(_, col, row, lost) in guard {
            wear(world, at(col, row), lost);
        }
        set_up(world, nations);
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

/// Have all units of a nation know so much.
fn teach(world: &mut World, nation: NationId, experience: u32) {
    let units = world.units().iter();
    let units = units.filter(|(_, unit)| unit.owner() == nation);
    let units: Vec<_> = units.map(|(id, _)| id).collect();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(world, &mut changes);
    for id in units {
        gate.unit_mut(id).unwrap().set_experience(experience);
    }
}

#[test]
fn test_it_reckons_with_what_divisions_learned() {
    let veteran = 80;
    let attacks_with = |ours, theirs, lost| {
        let army = [
            ("infantry_division", 6, 5),
            ("infantry_division", 12, 5),
            ("infantry_division", 12, 6),
            ("recon_division", 9, 5),
        ];
        let guard = [14, 14].into_iter().zip([5, 4]);
        let guard: Vec<_> = guard
            .map(|(col, row)| ("infantry_division", col, row, lost))
            .collect();
        let mut game = next_door_with(&army, &guard, |world, [us, them]| {
            teach(world, us, ours);
            teach(world, them, theirs);
        });
        attacks(&orders_over(&mut game, 1)) > 0
    };
    assert!(!attacks_with(0, 0, 0), "as strong as they are, in a town");
    assert!(attacks_with(veteran, 0, 0), "better than they are");
    assert!(attacks_with(0, 0, 3), "worn out");
    assert!(!attacks_with(0, veteran, 3), "better, worn out or not");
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

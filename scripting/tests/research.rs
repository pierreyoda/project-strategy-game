//! What the default AI learns, and what it does with it, on small maps with the rules and the tree of the default
//! scenario.

mod common;
#[path = "common/staged.rs"]
mod staged;

use asterra_core::{
    game::{commands::GameCommand, journal::TurnChanges, state::WorldMut},
    simulation::{
        buildings::Building,
        ids::SimulationID,
        research::{Research, Technologies},
        resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit},
        settlements::SettlementStage,
    },
};

use staged::{Game, PLAIN, Side, WELL_OFF, at, orders_over, raised, staged_with};

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn research(game: &Game) -> &Research {
    game.session
        .world()
        .nations()
        .get(game.ai)
        .unwrap()
        .research()
}

/// Just enough open ground for a settlement, the sea on both sides of it.
const ISLAND: [&str; 7] = ["~.........~"; 7];

/// A town that wants for nothing, all of it still to learn - with a mine, if asked.
fn well_off(with_mine: bool) -> Game {
    let ours = Side {
        towns: &[(4, 3, SettlementStage::Town, 6_000)],
        units: &[("infantry_division", 4, 3)],
        stock: &[(Resource::Credits, 6_000), (Resource::Metals, 2_500)],
        income: WELL_OFF,
    };
    staged_with(&ISLAND, ours, Side::default(), |world, [ai, _]| {
        if with_mine {
            let site = at(5, 3);
            let mut metals = ResourceDataStorage::new();
            metals.replenish(Resource::Metals, 3_000);
            let metals = ResourceDeposit::new(named("deposit_metals"), site, metals, 3_000);
            world.place_deposit(metals);
            let (town, _) = world.settlements().iter().next().unwrap();
            let mut mine = Building::order(named("mine"), ai, town, site, 1);
            mine.advance_works();
            WorldMut::new(world, &mut TurnChanges::new()).insert_building(mine);
        }
    })
}

/// Enough for a first laboratory, and to raise it.
const TURNS: u32 = 65;

#[test]
fn test_it_learns_all_along_and_only_orders_what_it_knows() {
    let mut game = well_off(true);
    let mut labs = Vec::new();
    let mut raised = Vec::new();
    for turn in 1..=TURNS {
        // none of them refused, for want of a technology or anything else
        for (_, order) in orders_over(&mut game, 1) {
            let research = research(&game);
            match order {
                GameCommand::ConstructBuilding { template, .. }
                    if template == named("research_lab") =>
                {
                    assert!(research.knows(&named("scientific_method")));
                    labs.push(turn);
                }
                GameCommand::UpgradeBuilding { building } => {
                    let buildings = game.session.world().buildings();
                    raised.push(buildings.get(building).unwrap().template().clone());
                }
                _ => {}
            }
        }
        assert!(!research(&game).queue().is_empty(), "turn {turn}");
        assert_eq!(research(&game).lost().hundredths(), 0, "turn {turn}");
    }
    assert_eq!(labs.len(), 1, "one laboratory: {labs:?}");
    assert!(raised.contains(&named("mine")), "{raised:?}");
    assert!(raised.contains(&named("research_lab")), "{raised:?}");
    let known = research(&game).known().count();
    assert!(known > 6, "it knows {known} technologies");
}

#[test]
fn test_it_goes_for_a_laboratory_then_for_what_it_has_a_use_for() {
    let learned = |with_mine| {
        let mut game = well_off(with_mine);
        orders_over(&mut game, 1);
        let first = research(&game).queue()[0].clone();
        // paid for by then, and what comes next picked ahead
        orders_over(&mut game, 1);
        [first, research(&game).queue()[0].clone()]
    };
    let [first, next] = learned(true);
    assert_eq!(first, named("scientific_method"));
    assert_eq!(next, named("mechanized_mining"));
    let [first, next] = learned(false);
    assert_eq!(first, named("scientific_method"));
    assert_ne!(next, named("mechanized_mining"), "it has no mine");
}

#[test]
fn test_it_only_raises_divisions_it_knows_how_to() {
    let first = |technologies: bool| {
        let ours = Side {
            towns: &[(6, 5, SettlementStage::Colony, 2_600)],
            // enough infantry for something else to be worth more
            units: &[
                ("recon_division", 6, 5),
                ("infantry_division", 5, 5),
                ("infantry_division", 7, 5),
                ("infantry_division", 6, 6),
                ("infantry_division", 6, 4),
            ],
            // arms and vehicles for any of them
            stock: &[
                (Resource::Credits, 900),
                (Resource::SmallArms, 3_000),
                (Resource::Vehicles, 60),
            ],
            income: WELL_OFF,
        };
        let mut game = staged_with(&PLAIN, ours, Side::default(), |world, _| {
            if !technologies {
                world.set_technologies(Technologies::default());
            }
        });
        raised(&orders_over(&mut game, 4)).remove(0).1
    };
    assert_eq!(first(true), "infantry_division");
    let free = first(false);
    assert_eq!(free, "motorized_division", "with nothing to learn");
}

//! Games staged on small maps for the default AI, with the rules and the figures of the default scenario.

// each test crate has its own copy of this module, and neither uses all of it
#![allow(dead_code)]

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
        ids::{EntityIndex, NationId, SimulationID},
        military::Unit,
        nations::Nation,
        raiders::lairs,
        resources::{Resource, ResourceDataStore, ResourceQuantity},
        settlements::{Settlement, SettlementStage},
    },
};
use asterra_scripting::{ScriptEngine, ScriptKind, ScriptSource};

use crate::common::{default_ai, default_scenario, scenario_without_raiders, with_modules};

pub const SEED: GameSeed = 20_261_229;

pub fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// What a nation starts a stage with.
#[derive(Default)]
pub struct Side<'a> {
    /// The first is its capital: where, its stage and its people.
    pub towns: &'a [(i16, i16, SettlementStage, u32)],
    pub units: &'a [(&'a str, i16, i16)],
    pub stock: &'a [(Resource, ResourceQuantity)],
    pub income: &'a [(Resource, ResourceQuantity)],
}

pub struct Game {
    pub session: GameSession,
    /// Played by the default AI. The other nation is the player's, who does nothing.
    pub ai: NationId,
}

/// A game on a map drawn with a character a tile: `~` water, `^` mountains, `n` hills, `f` forest, any other flat.
pub fn staged(rows: &[&str], ours: Side<'_>, theirs: Side<'_>) -> Game {
    staged_with(rows, ours, theirs, |_, _| {})
}

/// `staged`, with `set_up` given the last word.
pub fn staged_with(
    rows: &[&str],
    ours: Side<'_>,
    theirs: Side<'_>,
    set_up: impl FnOnce(&mut World, [NationId; 2]),
) -> Game {
    stage(
        [scenario_without_raiders(), default_ai()],
        rows,
        ours,
        theirs,
        set_up,
    )
}

/// A game with a camp of bandits on a tile, of level 1 and with all the strength it keeps. They do what `plan` says, in
/// a script of their own.
pub fn raided(rows: &[&str], ours: Side<'_>, camp: (i16, i16), plan: &str) -> Game {
    raided_with(rows, ours, camp, plan, |_| {})
}

/// `raided`, with `set_up` given the last word.
pub fn raided_with(
    rows: &[&str],
    ours: Side<'_>,
    camp: (i16, i16),
    plan: &str,
    set_up: impl FnOnce(&mut World),
) -> Game {
    let plan = format!("fn plan(view, orders, rng) {{ {plan} }}");
    let bandits = ScriptSource::new("bandits", ScriptKind::Raiders, plan);
    let scripts = [default_scenario(), default_ai(), bandits];
    stage(scripts, rows, ours, Side::default(), |world, _| {
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let bandits = NationId::from_index(2);
        lairs::found(&mut gate, bandits, at(camp.0, camp.1), 1).expect("there is room for it");
        set_up(world);
    })
}

fn stage(
    scripts: impl IntoIterator<Item = ScriptSource>,
    rows: &[&str],
    ours: Side<'_>,
    theirs: Side<'_>,
    set_up: impl FnOnce(&mut World, [NationId; 2]),
) -> Game {
    let scripts = with_modules(scripts);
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
    world.set_technologies(scenario.technologies());
    world.set_storage(scenario.storage());
    world.set_road_rules(scenario.road_rules().expect("it has roads"));
    world.set_market_rules(scenario.market_rules().expect("it has a market"));
    world.set_combat_rules(scenario.combat_rules().expect("it has combat"), SEED);
    world.set_district_rules(Box::new(
        scenario.district_rules().expect("it has districts"),
    ));
    world.set_outpost_rules(Box::new(scenario.outpost_rules().expect("it has outposts")));
    world.set_conquest_rules(Box::new(scenario.conquest_rules().expect("it has capture")));
    let (tiers, rules) = scenario.experience().expect("it has experience");
    world.set_experience(tiers, Box::new(rules));
    if let Some((rules, pace)) = scenario.raiders() {
        world.set_raider_rules(rules, Box::new(pace), SEED);
    }

    let sides = [ours, theirs];
    let nations = ["ours", "theirs"].map(|name| {
        let mut nation = Nation::new(SimulationID::new_abstract_id(name), name.to_string());
        nation.set_power_supply(8);
        world.register_nation(nation)
    });
    let raiders = scenario.raider_nations().into_iter();
    let raiders: Vec<_> = raiders.map(|side| world.register_nation(side)).collect();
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
    for side in raiders {
        let controller = engine.raiders_for(side, SEED).expect("they have a script");
        session.set_controller(side, ControllerSlot::Ai(Box::new(controller)));
    }
    session.drain_events();
    Game { session, ai }
}

/// Resolve so many turns, and hand back what the AI ordered on the way, each with its turn: no order of its may be
/// refused, nor its script fail.
pub fn orders_over(game: &mut Game, turns: u32) -> Vec<(u32, GameCommand)> {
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
pub fn raised(orders: &[(u32, GameCommand)]) -> Vec<(u32, String)> {
    let raised = orders.iter().filter_map(|(turn, order)| match order {
        GameCommand::RaiseUnit { template, .. } => Some((*turn, template.name().to_string())),
        _ => None,
    });
    raised.collect()
}

/// Open ground, the sea on both sides of it.
pub const PLAIN: [&str; 11] = ["~..........................~"; 11];

/// Enough of all a settlement and its people take not to be in want of anything.
pub const WELL_OFF: &[(Resource, ResourceQuantity)] = &[
    (Resource::Credits, 60),
    (Resource::Metals, 10),
    (Resource::Food, 30),
    (Resource::Water, 30),
];

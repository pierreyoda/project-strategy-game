//! Fields to fight on, for the tests of this crate.

// each test crate has its own copy of this module, and few use all of it
#![allow(dead_code)]

use asterra_core::{
    game::{
        journal::TurnChanges,
        session::GameSession,
        state::{World, WorldMut},
    },
    hex_map::{
        HexMap, HexMapStorage, coordinates::CubeCoords, shape::RectangularHexMapShape,
        terrain::TerrainKind, tile::HexMapTile, vegetation::Vegetation,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        combat::{Armor, ByOdds, CombatRules, Cover, Shortage},
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        ids::{NationId, SimulationID},
        military::{Unit, UnitTemplate},
        nations::Nation,
        outposts::OutpostLevel,
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery, StrengthOutcome},
    },
};

/// Numbers with no rhyme nor reason, the same every time.
pub struct Dice(pub u64);

impl Dice {
    pub fn below(&mut self, sides: u64) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut drawn = self.0;
        drawn = (drawn ^ (drawn >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        drawn = (drawn ^ (drawn >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (drawn ^ (drawn >> 31)) % sides
    }

    pub fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }
}

pub fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

pub fn templates() -> [UnitTemplate; 5] {
    let of = |id: &str, companies, attack, defence| {
        let recovery = Recovery::UpTo(2);
        UnitTemplate::new(named(id), id.to_string(), 4, 3, companies, recovery)
            .fighting(attack, defence)
    };
    [
        of("infantry", 8, 2, 2),
        of("motorized", 5, 4, 3),
        of("tanks", 5, 5, 3).with_armor(),
        of("climbers", 6, 3, 2).climbing(),
        of("surveyors", 2, 0, 0),
    ]
}

pub fn rules() -> CombatRules {
    CombatRules {
        swing: [6, 24, 40, 24, 6],
        attacker_loses: ByOdds([3, 3, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
        defender_loses: ByOdds([0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5]),
        defender_suppressed: ByOdds([0, 1, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3]),
        falls_back: ByOdds([0, 0, 0, 0, 10, 30, 50, 70, 80, 90, 100, 100, 100]),
        overruns: ByOdds([0, 0, 0, 0, 0, 0, 0, 10, 30, 50, 70, 80, 90]),
        cover: Cover {
            forest: 1,
            hills: 1,
            mountains: 2,
            rough_ice: 1,
            settlement: 1,
            dug_in: 1,
        },
        armor: Armor { open: 2, rough: 1 },
        pack: 0,
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 2,
            suppressed: 3,
            losing: 4,
            loses: 2,
        },
    }
}

/// What is taken is taken whole.
#[derive(Debug)]
pub struct Kept;

impl ConquestRules for Kept {
    fn aftermath(&self, _: &TakenSettlement) -> Result<Aftermath, String> {
        Ok(Aftermath {
            leaving: 0,
            buildings: BuildingsFate::Kept,
        })
    }
}

/// A battlefield of 12 by 9: two nations with a dozen units between them, two settlements and a fort each at
/// most, on ground of every kind.
pub fn battlefield(dice: &mut Dice) -> (GameSession, NationId) {
    let shape = RectangularHexMapShape::new(12, 9);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let grounds = [
        TerrainKind::Flat,
        TerrainKind::Flat,
        TerrainKind::Flat,
        TerrainKind::Hills,
        TerrainKind::Hills,
        TerrainKind::Mountains,
        TerrainKind::RoughIce,
        TerrainKind::ShallowWater,
    ];
    let kinds: Vec<_> = shape.coords().map(|_| dice.one_of(&grounds)).collect();
    let grown: Vec<_> = kinds
        .iter()
        .map(|kind| match kind {
            TerrainKind::Flat | TerrainKind::Hills if dice.below(3) == 0 => Vegetation::Forest,
            _ => Vegetation::None,
        })
        .collect();
    world.paint_terrain(&kinds);
    world.paint_vegetation(&grown);
    let templates = templates();
    for template in &templates {
        world.register_unit_template(template.clone());
    }
    world.register_building_template(BuildingTemplate::new(
        named("fort"),
        "fort".to_string(),
        None,
        vec![BuildingLevel {
            cost: Default::default(),
            turns: 1,
            maintenance: Default::default(),
            production: Default::default(),
            housing: 0,
            stores: Default::default(),
            outpost: Some(OutpostLevel {
                stops_rivals: true,
                shelters: 2,
                ..OutpostLevel::default()
            }),
            sprite: "fort".to_string(),
        }],
    ));
    world.set_combat_rules(rules(), 23);
    world.set_conquest_rules(Box::new(Kept));
    world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
        supply: Some(6),
        ..SettlementLevel::default()
    }]));
    let nations = ["us", "them"]
        .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));

    let dry: Vec<CubeCoords> = shape
        .coords()
        .zip(&kinds)
        .filter(|(_, kind)| !kind.is_water())
        .map(|(coords, _)| coords)
        .collect();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    for nation in nations {
        for name in ["Seat", "Second"] {
            let seat = dice.one_of(&dry);
            let ground = gate.world().tile(seat).unwrap().artificial();
            if ground.settlement().is_none() && ground.buildings().is_empty() {
                gate.insert_settlement(Settlement::found(name.to_string(), nation, seat));
            }
        }
        let tile = dice.one_of(&dry);
        let ground = gate.world().tile(tile).unwrap().artificial();
        if ground.settlement().is_none() && ground.buildings().is_empty() {
            let mut fort = Building::order(named("fort"), nation, Seat::Alone, tile, 1);
            fort.advance_works();
            gate.insert_building(fort);
        }
    }
    let mut taken = Vec::new();
    for unit in 0..12 {
        let tile = dice.one_of(&dry);
        if taken.contains(&tile) {
            continue;
        }
        taken.push(tile);
        let template = &templates[dice.below(5) as usize];
        let mut unit = Unit::recruit(template, nations[unit % 2], tile);
        if dice.below(2) == 0 {
            // a turn spent where it stands
            unit.start_turn(8);
        }
        let companies = u64::from(template.companies());
        let damage = Damage {
            lost: dice.below(companies) as u8,
            suppressed: dice.below(companies) as u8,
        };
        if dice.below(2) == 0 && unit.strength_mut().take(damage) == StrengthOutcome::Destroyed {
            continue;
        }
        unit.wear(dice.below(3) as u8);
        unit.set_turns_unsupplied(dice.below(8).saturating_sub(4) as u8);
        gate.insert_unit(unit);
    }
    (GameSession::new(world, 7, nations[0]), nations[0])
}

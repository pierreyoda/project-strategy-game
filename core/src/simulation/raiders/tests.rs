//! Two nations on a plain, and bandits around them.

use crate::{
    game::{
        commands::{CommandRejection, GameCommand, apply},
        events::{EventBuffer, GameEvent},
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
        combat::{Armor, ByOdds, CombatRules, Cover, Factor, Fight, Shortage, forecast},
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        military::{Unit, UnitTemplate, damage_unit},
        movement::POINT,
        nations::Nation,
        resources::{Resource, ResourceDataStore},
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery},
    },
};

const DIVISION: &str = "division";
const BAND: &str = "band";

fn at((col, row): (i16, i16)) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

fn template(id: &str) -> UnitTemplate {
    let of = |companies, defence, recovery| {
        let recovery = Recovery::UpTo(recovery);
        UnitTemplate::new(named(id), id.to_string(), 4, 4, companies, recovery).fighting(2, defence)
    };
    match id {
        BAND => of(4, 1, 2).hunting_in_packs().living_off_the_land(),
        _ => of(8, 2, 3),
    }
}

/// Fights where nobody is hurt, for their odds alone.
fn fighting(pack: u8) -> CombatRules {
    CombatRules {
        swing: [0, 0, 100, 0, 0],
        attacker_loses: ByOdds([0; 13]),
        defender_loses: ByOdds([0; 13]),
        defender_suppressed: ByOdds([0; 13]),
        falls_back: ByOdds([0; 13]),
        overruns: ByOdds([0; 13]),
        cover: Cover::default(),
        armor: Armor::default(),
        pack,
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 2,
            suppressed: 3,
            losing: 4,
            loses: 2,
        },
    }
}

/// Whatever is entered is taken.
#[derive(Debug)]
struct Taken;

impl ConquestRules for Taken {
    fn aftermath(&self, _: &TakenSettlement) -> Result<Aftermath, String> {
        Ok(Aftermath {
            leaving: 0,
            buildings: BuildingsFate::Kept,
        })
    }
}

/// Each of the three has a settlement that supplies two points around it, even the bandits, for what lairs will
/// do for them: ours on (2, 4), theirs on (17, 4) and the bandits' on (9, 1).
struct Land {
    session: GameSession,
    us: NationId,
    them: NationId,
    bandits: NationId,
    seats: [SettlementId; 2],
}

impl Land {
    fn new() -> Self {
        let shape = RectangularHexMapShape::new(20, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        for id in [DIVISION, BAND] {
            world.register_unit_template(template(id));
        }
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(2),
            ..SettlementLevel::default()
        }]));
        world.set_combat_rules(fighting(2), 23);
        world.set_conquest_rules(Box::new(Taken));
        let nation = |name: &str| {
            let mut nation = Nation::new(named(name), name.to_string());
            nation.resources_mut().replenish(Resource::Credits, 1);
            nation.resources_mut().set_income(Resource::Credits, 10);
            nation
        };
        let [us, them] = ["ours", "theirs"].map(|name| world.register_nation(nation(name)));
        let bandits = world.register_nation(nation("bandits").as_raiders());
        // what they see is what is looked at, for what their odds are
        let mut land = Self {
            session: GameSession::new(world, 11, bandits),
            us,
            them,
            bandits,
            seats: [SettlementId::from_index(0); 2],
        };
        land.seats = [(us, (2, 4)), (them, (17, 4))].map(|(owner, tile)| land.settle(owner, tile));
        land.settle(bandits, (9, 1));
        land
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn write<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
        self.session.write(write)
    }

    fn settle(&mut self, owner: NationId, tile: (i16, i16)) -> SettlementId {
        let seat = Settlement::found(format!("Seat {}", tile.0), owner, at(tile));
        self.write(|world| world.insert_settlement(seat))
    }

    fn place(&mut self, id: &str, owner: NationId, tile: (i16, i16)) -> UnitId {
        let mut unit = Unit::recruit(&template(id), owner, at(tile));
        unit.start_turn(4 * POINT);
        let unit = self.write(|world| world.insert_unit(unit));
        self.session.look_around();
        unit
    }

    fn unit(&self, unit: UnitId) -> &Unit {
        self.world().units().get(unit).expect("it stands")
    }

    fn suppress(&mut self, unit: UnitId, suppressed: u8) {
        let damage = Damage {
            lost: 0,
            suppressed,
        };
        self.write(|world| damage_unit(world, unit, damage, &mut Default::default()));
    }

    /// Have a nation give an order, as its AI does.
    fn order(&mut self, nation: NationId, order: &GameCommand) -> Result<(), CommandRejection> {
        self.write(|world| apply(order, nation, world, &mut EventBuffer::new()))
    }

    fn go(&mut self, unit: UnitId, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
        let path = path.iter().copied().map(at).collect();
        let owner = self.unit(unit).owner();
        self.order(owner, &GameCommand::MoveUnit { unit, path })
    }

    /// The share of the odds of an attack that comes from the others of the pack, as foreseen - and as fought,
    /// which is the same by all that makes them.
    fn pack_in(&mut self, unit: UnitId, target: UnitId) -> i8 {
        let owner = self.unit(unit).owner();
        let told = forecast(self.world(), owner, unit, target).expect("nothing keeps it from it");
        let told = told.expect("both are in sight");
        let mut events = EventBuffer::new();
        self.write(|world| crate::simulation::combat::attack(world, unit, target, &mut events))
            .expect("nothing keeps it from it");
        let fought = events.iter().find_map(|event| match event {
            GameEvent::UnitAttacked(Fight { odds, .. }) => Some(*odds),
            _ => None,
        });
        assert_eq!(fought, Some(told.odds));
        let pack = told.factors.iter().find(|(name, _)| *name == Factor::Pack);
        pack.map_or(0, |&(_, shift)| shift)
    }

    fn end_turn(&mut self) {
        self.session.begin_turn().expect("nothing to settle");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }

    fn credits_of(&self, nation: NationId) -> u32 {
        let nation = self.world().nations().get(nation).unwrap();
        nation.resources().quantity_of(Resource::Credits)
    }
}

#[test]
fn test_raiders_keep_no_game_from_ending_and_win_none() {
    let mut land = Land::new();
    let band = land.place(BAND, land.bandits, (9, 2));
    let unit = land.place(DIVISION, land.us, (15, 4));
    assert_eq!(land.world().contenders().count(), 2);

    land.go(unit, &[(16, 4), (17, 4)]).unwrap();
    let outcome = land.world().outcome().expect("the other nation is out");
    assert_eq!(outcome.winner, land.us);
    assert!(
        land.world().units().get(band).is_some(),
        "they are still there"
    );
}

#[test]
fn test_raiders_order_their_units_and_run_nothing() {
    let mut land = Land::new();
    let band = land.place(BAND, land.bandits, (9, 2));
    land.go(band, &[(9, 3)]).unwrap();

    let seat = land.seats[0];
    for order in [
        GameCommand::RaiseUnit {
            settlement: seat,
            template: named(BAND),
        },
        GameCommand::UpgradeSettlement { settlement: seat },
        GameCommand::DisbandUnit { unit: band },
        GameCommand::Research { queue: Vec::new() },
    ] {
        let refused = land.order(land.bandits, &order);
        assert_eq!(refused, Err(CommandRejection::NotForRaiders), "{order:?}");
    }
}

#[test]
fn test_raiders_take_nothing_they_enter() {
    let mut land = Land::new();
    let band = land.place(BAND, land.bandits, (4, 4));
    land.go(band, &[(3, 4), (2, 4)]).unwrap();
    assert_eq!(land.unit(band).position(), at((2, 4)));
    let seat = land.world().settlements().get(land.seats[0]).unwrap();
    assert_eq!(seat.owner(), land.us);
    assert!(land.world().outcome().is_none());
}

#[test]
fn test_raiders_have_no_economy() {
    let mut land = Land::new();
    land.end_turn();
    assert_eq!(land.credits_of(land.us), 11);
    assert_eq!(land.credits_of(land.them), 11);
    assert_eq!(land.credits_of(land.bandits), 1);
}

#[test]
fn test_a_pack_attacks_the_better_for_those_around_its_target() {
    // on (9, 4), surrounded one tile after the other
    let around = [(8, 4), (10, 4), (9, 3), (9, 5)];
    for (others, bonus) in [(0, 0), (1, 1), (2, 2), (3, 2)] {
        let mut land = Land::new();
        let target = land.place(DIVISION, land.us, (9, 4));
        let band = land.place(BAND, land.bandits, around[0]);
        for &tile in &around[1..=others] {
            land.place(BAND, land.bandits, tile);
        }
        assert_eq!(land.pack_in(band, target), bonus, "{others} others");
    }
}

#[test]
fn test_who_is_of_a_pack() {
    let mut land = Land::new();
    let target = land.place(DIVISION, land.us, (9, 4));
    let band = land.place(BAND, land.bandits, (8, 4));
    // two tiles away, of another nation's, and of no pack
    land.place(BAND, land.bandits, (11, 4));
    land.place(BAND, land.them, (10, 4));
    land.place(DIVISION, land.bandits, (9, 3));
    assert_eq!(land.pack_in(band, target), 0);

    // with no company left to fight, then with one
    let mut land = Land::new();
    let target = land.place(DIVISION, land.us, (9, 4));
    let band = land.place(BAND, land.bandits, (8, 4));
    let spent = land.place(BAND, land.bandits, (10, 4));
    land.suppress(spent, 4);
    assert_eq!(land.pack_in(band, target), 0);
    let fit = land.place(BAND, land.bandits, (9, 5));
    land.suppress(fit, 3);
    land.write(|world| world.unit_mut(band).unwrap().start_turn(4 * POINT));
    assert_eq!(land.pack_in(band, target), 1);

    // what does not hunt has nothing of it, whatever the others around
    let mut land = Land::new();
    let target = land.place(DIVISION, land.us, (9, 4));
    let lone = land.place(DIVISION, land.bandits, (8, 4));
    land.place(BAND, land.bandits, (10, 4));
    assert_eq!(land.pack_in(lone, target), 0);
}

#[test]
fn test_raiders_live_off_the_land_and_rest_where_they_are_supplied() {
    let mut land = Land::new();
    // one far from any supply, one by it, and a division as far as the first
    let away = land.place(BAND, land.bandits, (9, 7));
    let home = land.place(BAND, land.bandits, (9, 2));
    let division = land.place(DIVISION, land.us, (12, 7));
    for unit in [away, home, division] {
        land.suppress(unit, 2);
    }
    land.end_turn();
    land.end_turn();
    let unsupplied = |unit| land.unit(unit).turns_unsupplied();
    assert_eq!([away, home].map(unsupplied), [0, 0]);
    assert!(unsupplied(division) >= 2);
    let suppressed = |unit| land.unit(unit).strength().suppressed();
    assert_eq!(suppressed(away), 2, "nowhere to rest");
    assert_eq!(suppressed(home), 0);
}

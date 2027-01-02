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
        terrain::TerrainKind,
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate},
        combat::{Armor, ByOdds, CombatRules, Cover, Factor, Fight, Shortage, forecast},
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        experience::{Deed, Find, Tiers, tests::Witness},
        ids::{BuildingId, EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        military::{Unit, UnitTemplate, damage_unit},
        movement::POINT,
        nations::Nation,
        outposts::OutpostLevel,
        resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit},
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery},
    },
};

use super::{
    Gathering, LairLevel, Price, RaiderPace, RaiderRules, Side,
    lairs::{self, Lair},
    raids::{Sack, SackedSettlement},
};

/// Lairs by themselves.
mod lairs_alone;
/// What comes out of them.
mod raids;
/// What nations are shown of them.
mod shown;
/// What nations that pay have of them.
mod truces;

const DIVISION: &str = "division";
const BAND: &str = "band";
const TRUCKS: &str = "trucks";
const CAMP: &str = "camp";
const NEST: &str = "nest";
const FORT: &str = "fort";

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
        BAND | TRUCKS => of(4, 1, 2).hunting_in_packs().living_off_the_land(1),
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

/// What a lair gathers in a turn, or why none does.
#[derive(Debug)]
struct Steady(Result<u32, &'static str>);

impl RaiderPace for Steady {
    fn gathered(&self, lair: &Gathering) -> Result<u32, String> {
        // as much at every level: what moves it is the scenario's
        assert!(lair.level >= 1 && lair.prey.settlements > 0);
        self.0.map_err(str::to_string)
    }

    fn sacked(&self, _: &SackedSettlement) -> Result<Sack, String> {
        self.0.map_err(str::to_string)?;
        Ok(Sack {
            stolen: [(Resource::Credits, 25)].into(),
            leaving: 15,
            razed: 1,
            strength: 40,
        })
    }
}

/// Camps and nests of two levels, that do nothing by themselves but gather.
fn rules() -> RaiderRules {
    let side = |lair: &str| Side {
        lair: named(lair),
        levels: vec![
            LairLevel {
                keeps: 300,
                sends: 3,
                ..LairLevel::default()
            };
            2
        ],
        units: [
            (
                named(BAND),
                Price {
                    strength: 100,
                    level: 1,
                },
            ),
            (
                named(TRUCKS),
                Price {
                    strength: 150,
                    level: 2,
                },
            ),
        ]
        .into(),
        returns: None,
        near: None,
        midway: None,
    };
    RaiderRules {
        sides: [
            (named("bandits"), side(CAMP)),
            (named("aliens"), side(NEST)),
        ]
        .into(),
        clear_of: 4,
        apart: 3,
        most: 4,
        gathers: 3,
        lasts: 6,
        at_once: 1,
        respite: 0,
        spared: 5,
    }
}

/// Ours is on (4, 4), theirs on (25, 4) and a camp on (14, 1), on a plain of 40 by 9 that wraps around: a
/// settlement or a lair supplies two points around it.
struct Land {
    session: GameSession,
    us: NationId,
    them: NationId,
    bandits: NationId,
    aliens: NationId,
    seats: [SettlementId; 2],
    camp: BuildingId,
    witness: Witness,
    /// What came of the orders given.
    told: Vec<GameEvent>,
}

impl Land {
    fn new() -> Self {
        Self::under(rules())
    }

    fn under(rules: RaiderRules) -> Self {
        Self::on(rules, |_, _| TerrainKind::Flat, &[])
    }

    /// One whose scenario gets everything about raiders wrong.
    fn misruled(reason: &'static str) -> Self {
        Self::paced(rules(), Steady(Err(reason)), |_, _| TerrainKind::Flat, &[])
    }

    fn on(
        rules: RaiderRules,
        terrain: impl Fn(i16, i16) -> TerrainKind,
        deposits: &[(i16, i16)],
    ) -> Self {
        Self::paced(rules, Steady(Ok(10)), terrain, deposits)
    }

    fn paced(
        rules: RaiderRules,
        pace: Steady,
        terrain: impl Fn(i16, i16) -> TerrainKind,
        deposits: &[(i16, i16)],
    ) -> Self {
        let shape = RectangularHexMapShape::new(40, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let offsets = shape.coords().map(OffsetCoords::from);
        let kinds: Vec<_> = offsets
            .map(|offset| terrain(offset.col(), offset.row()))
            .collect();
        world.paint_terrain(&kinds);
        for &tile in deposits {
            let mut stock = ResourceDataStorage::new();
            stock.replenish(Resource::Metals, 1_000);
            let deposit = ResourceDeposit::new(named("deposit"), at(tile), stock, 1_000);
            world.place_deposit(deposit);
        }
        for id in [DIVISION, BAND, TRUCKS] {
            world.register_unit_template(template(id));
        }
        for id in [CAMP, NEST, FORT] {
            let level = BuildingLevel {
                cost: [].into(),
                turns: 1,
                maintenance: [].into(),
                production: [].into(),
                housing: 0,
                stores: [].into(),
                outpost: Some(OutpostLevel {
                    supply: Some(2),
                    ..OutpostLevel::default()
                }),
                sprite: id.to_string(),
            };
            let levels = vec![level.clone(), level];
            let template = BuildingTemplate::new(named(id), id.to_string(), None, levels);
            world.register_building_template(template);
        }
        world.set_raider_rules(rules, Box::new(pace), 5);
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(2),
            ..SettlementLevel::default()
        }]));
        world.set_combat_rules(fighting(2), 23);
        let witness = Witness::of(Ok(1));
        world.set_experience(Tiers::default(), Box::new(witness.clone()));
        world.set_conquest_rules(Box::new(Taken));
        let nation = |name: &str| {
            let mut nation = Nation::new(named(name), name.to_string());
            nation.resources_mut().replenish(Resource::Credits, 1);
            nation.resources_mut().set_income(Resource::Credits, 10);
            nation
        };
        let [us, them] = ["ours", "theirs"].map(|name| world.register_nation(nation(name)));
        let [bandits, aliens] =
            ["bandits", "aliens"].map(|name| world.register_nation(nation(name).as_raiders()));
        // what they see is what is looked at, for what their odds are
        let mut land = Self {
            session: GameSession::new(world, 11, bandits),
            us,
            them,
            bandits,
            aliens,
            seats: [SettlementId::from_index(0); 2],
            camp: BuildingId::from_index(0),
            witness,
            told: Vec::new(),
        };
        land.seats = [(us, (4, 4)), (them, (25, 4))].map(|(owner, tile)| land.settle(owner, tile));
        land.camp = land.found(bandits, (14, 1), 1);
        land.session.drain_events();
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

    fn found(&mut self, side: NationId, tile: (i16, i16), level: u8) -> BuildingId {
        self.write(|world| lairs::found(world, side, at(tile), level))
            .expect("a side of raiders")
    }

    fn building(&self, id: BuildingId) -> &Building {
        self.world().buildings().get(id).expect("it stands")
    }

    fn lair(&self, id: BuildingId) -> &Lair {
        self.building(id).as_lair().expect("a lair")
    }

    fn place(&mut self, id: &str, owner: NationId, tile: (i16, i16)) -> UnitId {
        self.put(Unit::recruit(&template(id), owner, at(tile)))
    }

    /// A raider out of a lair.
    fn place_from(&mut self, lair: BuildingId, id: &str, tile: (i16, i16)) -> UnitId {
        let owner = self.building(lair).owner();
        self.put(Unit::recruit(&template(id), owner, at(tile)).of_lair(lair))
    }

    fn put(&mut self, mut unit: Unit) -> UnitId {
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
        let mut events = EventBuffer::new();
        let given = self.write(|world| apply(order, nation, world, &mut events));
        self.told.extend(events.drain());
        given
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
    let band = land.place(BAND, land.bandits, (14, 2));
    let unit = land.place(DIVISION, land.us, (23, 4));
    assert_eq!(land.world().contenders().count(), 2);

    land.go(unit, &[(24, 4), (25, 4)]).unwrap();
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
    let band = land.place(BAND, land.bandits, (14, 2));
    land.go(band, &[(14, 3)]).unwrap();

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
    let band = land.place(BAND, land.bandits, (6, 4));
    land.go(band, &[(5, 4), (4, 4)]).unwrap();
    assert_eq!(land.unit(band).position(), at((4, 4)));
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
fn test_raiders_live_off_the_land_and_rest_better_where_they_are_supplied() {
    let mut land = Land::new();
    // one far from any supply, one by its camp, and a division as far as the first
    let away = land.place(BAND, land.bandits, (14, 7));
    let home = land.place(BAND, land.bandits, (14, 2));
    let division = land.place(DIVISION, land.us, (17, 7));
    for unit in [away, home, division] {
        land.suppress(unit, 3);
    }
    land.end_turn();
    land.end_turn();
    let unsupplied = |unit| land.unit(unit).turns_unsupplied();
    assert_eq!([away, home].map(unsupplied), [0, 0]);
    assert!(unsupplied(division) >= 2);
    let suppressed = |unit| land.unit(unit).strength().suppressed();
    assert_eq!(suppressed(away), 1, "one a turn, with nowhere to rest");
    assert_eq!(suppressed(home), 0, "two a turn");
    assert!(
        suppressed(division) >= 2,
        "no nation's own does without supply"
    );
}

#[test]
fn test_a_division_learns_from_clearing_a_lair() {
    let mut land = Land::new();
    let unit = land.place(DIVISION, land.us, (14, 2));
    land.go(unit, &[(14, 1)]).unwrap();
    assert!(land.world().buildings().get(land.camp).is_none());
    let cleared = Deed::ClearedLair {
        raiders: named("bandits"),
        level: 1,
    };
    let found = Deed::Found(Find::Lair);
    assert_eq!(land.witness.deeds(), [(0, found), (1, cleared)]);
    assert_eq!(land.unit(unit).experience(), 2);
}

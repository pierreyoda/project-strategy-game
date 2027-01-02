use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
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
        vegetation::Vegetation,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        fog::TileVisibility,
        ids::{NationId, SimulationID, UnitId},
        logistics::supply_area,
        military::{Unit, UnitTemplate, damage_unit},
        movement::{POINT, reachable},
        nations::Nation,
        outposts::OutpostLevel,
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery},
    },
};

use super::{
    Armor, AttackRefusal, BEST_ODDS, ByOdds, Chance, CombatRules, Cover, Factor, Fight, Forecast,
    Shortage, forecast, odds_between,
};

const INFANTRY: &str = "infantry";
const MOTORIZED: &str = "motorized";
const TANKS: &str = "tanks";
const HEAVY_TANKS: &str = "heavy_tanks";
/// One that gets over mountains.
const CLIMBERS: &str = "climbers";
/// One that neither attacks nor defends itself.
const SURVEYORS: &str = "surveyors";
const FORT: &str = "fort";

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// The divisions of the default scenario, all seeing two tiles away and going four, on open ground.
fn template(id: &str) -> UnitTemplate {
    let of = |companies, attack, defence, recovery| {
        let recovery = Recovery::UpTo(recovery);
        UnitTemplate::new(named(id), id.to_string(), 4, 2, companies, recovery)
            .fighting(attack, defence)
    };
    match id {
        INFANTRY => of(8, 2, 2, 3),
        MOTORIZED => of(5, 4, 3, 2),
        TANKS => of(5, 5, 3, 2).with_armor(),
        HEAVY_TANKS => of(5, 6, 4, 2).with_armor(),
        CLIMBERS => of(6, 3, 2, 2).climbing(),
        _ => of(2, 0, 0, 1),
    }
}

/// Those of the default scenario.
fn rules() -> CombatRules {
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
        pack: 2,
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 2,
            suppressed: 3,
            losing: 4,
            loses: 2,
        },
    }
}

type Ground = (TerrainKind, Vegetation);

const OPEN: Ground = (TerrainKind::Flat, Vegetation::None);
const FOREST: Ground = (TerrainKind::Flat, Vegetation::Forest);
const PEAK: Ground = (TerrainKind::Mountains, Vegetation::None);

/// Two nations, the first being played, and nothing else until it is placed.
struct Field {
    session: GameSession,
    us: NationId,
    them: NationId,
}

impl Field {
    fn new() -> Self {
        Self::with(Some(rules()), None, |_, _| OPEN)
    }

    fn on(ground: impl Fn(i16, i16) -> Ground) -> Self {
        Self::with(Some(rules()), None, ground)
    }

    /// With settlements that supply `range` points around them, one of the first nation's on (2, 4).
    fn supplied(range: u8) -> Self {
        Self::with(Some(rules()), Some(range), |_, _| OPEN)
    }

    fn with(
        rules: Option<CombatRules>,
        supply: Option<u8>,
        ground: impl Fn(i16, i16) -> Ground,
    ) -> Self {
        let shape = RectangularHexMapShape::new(14, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let (kinds, grown): (Vec<_>, Vec<_>) = shape
            .coords()
            .map(OffsetCoords::from)
            .map(|offset| ground(offset.col(), offset.row()))
            .unzip();
        world.paint_terrain(&kinds);
        world.paint_vegetation(&grown);
        for id in [INFANTRY, MOTORIZED, TANKS, HEAVY_TANKS, CLIMBERS, SURVEYORS] {
            world.register_unit_template(template(id));
        }
        world.register_building_template(BuildingTemplate::new(
            named(FORT),
            FORT.to_string(),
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
                sprite: FORT.to_string(),
            }],
        ));
        if let Some(rules) = rules {
            world.set_combat_rules(rules, 23);
        }
        let [us, them] = ["us", "them"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        if supply.is_some() {
            world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                supply,
                ..SettlementLevel::default()
            }]));
        }
        let mut field = Self {
            session: GameSession::new(world, 11, us),
            us,
            them,
        };
        if supply.is_some() {
            field.settle(us, 2, 4);
        }
        field
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn write<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
        self.session.write(write)
    }

    fn settle(&mut self, owner: NationId, col: i16, row: i16) {
        let seat = Settlement::found("Seat".to_string(), owner, at(col, row));
        self.write(|world| world.insert_settlement(seat));
    }

    /// A fort that stands and works.
    fn fortify(&mut self, owner: NationId, col: i16, row: i16) {
        let mut fort = Building::order(named(FORT), owner, Seat::Alone, at(col, row), 1);
        fort.advance_works();
        self.write(|world| world.insert_building(fort));
    }

    /// Infantry, ready for the turn.
    fn place(&mut self, owner: NationId, col: i16, row: i16) -> UnitId {
        self.put(INFANTRY, owner, col, row)
    }

    fn put(&mut self, id: &str, owner: NationId, col: i16, row: i16) -> UnitId {
        let mut unit = Unit::recruit(&template(id), owner, at(col, row));
        unit.start_turn(4 * POINT);
        self.write(|world| world.insert_unit(unit))
    }

    fn hit(&mut self, unit: UnitId, lost: u8, suppressed: u8) {
        self.write(|world| {
            damage_unit(
                world,
                unit,
                Damage { lost, suppressed },
                &mut Default::default(),
            )
        });
    }

    fn unit(&self, unit: UnitId) -> &Unit {
        self.world().units().get(unit).expect("it stands")
    }

    /// Its companies: active, suppressed, lost.
    fn strength(&self, unit: UnitId) -> (u8, u8, u8) {
        let strength = self.unit(unit).strength();
        (strength.active(), strength.suppressed(), strength.lost())
    }

    fn go(&mut self, unit: UnitId, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
        let path = path.iter().map(|&(col, row)| at(col, row)).collect();
        self.session.submit(GameCommand::MoveUnit { unit, path })
    }

    fn attack(&mut self, unit: UnitId, target: UnitId) -> Result<Fight, CommandRejection> {
        self.session.drain_events();
        self.session
            .submit(GameCommand::AttackUnit { unit, target })?;
        Ok(fight_told(&self.session.drain_events()))
    }

    /// The same without the order around it, for the tests that make thousands.
    fn fight(&mut self, unit: UnitId, target: UnitId) -> Fight {
        let mut events = EventBuffer::new();
        self.write(|world| super::attack(world, unit, target, &mut events))
            .expect("nothing keeps it from it");
        fight_told(&events.drain())
    }

    /// Have the first nation look around, its units placed out of any order.
    fn look(&mut self) {
        self.write(|world| {
            for tile in 0..world.world().tiles_count() {
                world.mark_tile_index(tile as u32);
            }
        });
        self.session.look_around();
    }

    fn forecast(&mut self, unit: UnitId, target: UnitId) -> Result<Forecast, AttackRefusal> {
        self.look();
        let told = forecast(self.world(), self.us, unit, target)?;
        Ok(told.expect("both are there, and in sight"))
    }

    /// What makes the odds of a unit of the given kind attacking infantry on (6, 4) from the west.
    fn factors(&mut self, attacker: &str, target: UnitId) -> Vec<(Factor, i8)> {
        let unit = self.put(attacker, self.us, 5, 4);
        let told = self
            .forecast(unit, target)
            .expect("nothing keeps it from it");
        self.write(|world| world.remove_unit(unit));
        assert_eq!(told.odds, told.factors.iter().map(|(_, shift)| shift).sum());
        told.factors
    }

    fn play_turn(&mut self) {
        self.session.begin_turn().expect("nothing holds it back");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }

    /// Whether the first nation supplies a tile, as things stand.
    fn supplies(&self, col: i16, row: i16) -> bool {
        let index = self.world().tile_index(at(col, row)).unwrap();
        supply_area(self.world(), self.us).contains(index as usize)
    }

    /// What the first nation's preview says of a tile: what is left of the unit's movement there.
    fn left_at(&self, unit: UnitId, col: i16, row: i16) -> Option<u8> {
        let index = self.world().tile_index(at(col, row)).unwrap();
        let reach = reachable(self.world(), self.us, unit)?;
        let at = reach.tiles.iter().position(|&tile| tile == index)?;
        Some(self.unit(unit).movement_left() - reach.costs[at])
    }

    fn told(&mut self) -> Vec<String> {
        let events = self.session.drain_events().into_iter();
        let lines = events.filter_map(|event| match event {
            GameEvent::Log { message, .. } => Some(message),
            _ => None,
        });
        lines.collect()
    }
}

fn fight_told(events: &[GameEvent]) -> Fight {
    match events.first() {
        Some(&GameEvent::UnitAttacked(fight)) => fight,
        other => panic!("an attack is told of first, not {other:?}"),
    }
}

fn chances(told: &[Chance]) -> Vec<(u8, u8)> {
    let pairs = told.iter().map(|chance| (chance.companies, chance.percent));
    pairs.collect()
}

#[test]
fn test_the_odds_are_three_times_the_logarithm_in_base_3_of_the_ratio() {
    for attack in 0..=60u16 {
        for defence in 1..=60u16 {
            let exact = 3.0 * (f64::from(attack.max(1)) / f64::from(defence)).log(3.0);
            // 0 against anything is the worst there is, which no logarithm says
            let expected = if attack == 0 { -9.0 } else { exact.round() };
            assert_eq!(
                f64::from(odds_between(attack, defence)),
                expected.clamp(-9.0, 9.0),
                "{attack} against {defence}"
            );
        }
    }
    assert_eq!(odds_between(10, 0), BEST_ODDS, "nobody left to defend");
    assert_eq!((odds_between(30, 10), odds_between(10, 30)), (3, -3));
    assert_eq!(
        odds_between(u16::MAX, 1),
        BEST_ODDS,
        "and nothing overflows"
    );
}

#[test]
fn test_what_the_scenario_says_is_checked() {
    assert_eq!(rules().check(), Ok(()));
    let mut wrong = rules();
    wrong.swing[0] = 7;
    assert_eq!(
        wrong.check(),
        Err("the chances of a swing come to 101%, not 100".to_string())
    );
    let mut wrong = rules();
    wrong.overruns.0[12] = 101;
    assert_eq!(
        wrong.check(),
        Err("a chance of `overruns` is 101%, more than 100".to_string())
    );
}

#[test]
fn test_a_forecast_tells_every_chance_there_is() {
    // motorized, 20 strong, against infantry in a forest that an attack hurt already
    let mut field = Field::on(|col, _| if col == 6 { FOREST } else { OPEN });
    let ours = field.put(MOTORIZED, field.us, 5, 4);
    let theirs = field.place(field.them, 6, 4);
    field.hit(theirs, 1, 2);
    field.write(|world| world.unit_mut(theirs).unwrap().wear(3));
    let told = field.forecast(ours, theirs).unwrap();
    assert_eq!((told.attack, told.defence), (20, 10));
    assert_eq!(told.factors, [(Factor::Strength, 2), (Factor::Forest, -1)]);
    assert_eq!(told.odds, 1);
    assert_eq!(chances(&told.attacker_loses), [(0, 6), (1, 88), (2, 6)]);
    assert_eq!(chances(&told.defender_loses), [(0, 6), (1, 88), (2, 6)]);
    assert_eq!((told.worn, told.falls_back), (3, 66));
    assert_eq!((told.destroyed, told.overruns), (0, 0));
    assert!(!told.cornered);

    // and against the same at full strength, dug in on a fort
    let mut field = Field::new();
    let ours = field.put(MOTORIZED, field.us, 5, 4);
    let theirs = field.place(field.them, 6, 4);
    field.fortify(field.them, 6, 4);
    field.write(|world| world.unit_mut(theirs).unwrap().start_turn(0));
    let told = field.forecast(ours, theirs).unwrap();
    assert_eq!(
        told.factors,
        [
            (Factor::Strength, 1),
            (Factor::Fort, -2),
            (Factor::DugIn, -1)
        ]
    );
    assert_eq!(chances(&told.attacker_loses), [(1, 6), (2, 24), (3, 70)]);
    assert_eq!(chances(&told.defender_loses), [(0, 94), (1, 6)]);
    assert_eq!(told.falls_back, 0);
}

#[test]
fn test_what_the_ground_does_to_the_odds() {
    use TerrainKind::{Hills, Mountains, RoughIce};
    let bare = Vegetation::None;
    for (ground, cover, tanks) in [
        (OPEN, None, 2),
        (FOREST, Some((Factor::Forest, -1)), -1),
        ((Hills, bare), Some((Factor::Hills, -1)), 2),
        // the better of the two, and no place for tanks
        ((Hills, Vegetation::Forest), Some((Factor::Hills, -1)), -1),
        ((Mountains, bare), Some((Factor::Mountains, -2)), -1),
        (
            (Mountains, Vegetation::Forest),
            Some((Factor::Mountains, -2)),
            -1,
        ),
        ((RoughIce, bare), Some((Factor::RoughIce, -1)), -1),
    ] {
        let mut field = Field::on(|col, _| if col == 6 { ground } else { OPEN });
        let theirs = field.place(field.them, 6, 4);
        let shifts: Vec<(Factor, i8)> = cover.into_iter().collect();
        let on_foot = field.factors(INFANTRY, theirs);
        assert_eq!(on_foot[1..], shifts, "infantry on {ground:?}");
        let armored = field.factors(TANKS, theirs);
        let shifts: Vec<(Factor, i8)> = cover.into_iter().chain([(Factor::Armor, tanks)]).collect();
        assert_eq!(armored[1..], shifts, "tanks on {ground:?}");
    }
}

#[test]
fn test_what_a_unit_stands_on_and_what_it_is_do_to_the_odds() {
    // on a settlement of its own; one that is not shelters nobody
    for (theirs_too, shift) in [(true, -1), (false, 0)] {
        let mut field = Field::new();
        let owner = if theirs_too { field.them } else { field.us };
        field.settle(owner, 6, 4);
        let theirs = field.place(field.them, 6, 4);
        let shifts = field.factors(TANKS, theirs)[1..].to_vec();
        let expected = match shift {
            0 => vec![(Factor::Armor, 2)],
            _ => vec![(Factor::Settlement, shift), (Factor::Armor, -1)],
        };
        assert_eq!(shifts, expected);
    }

    // on a fort that works, and on one switched off, which a rival cannot tell
    let mut field = Field::new();
    field.fortify(field.them, 6, 4);
    let theirs = field.place(field.them, 6, 4);
    let sheltered = [(Factor::Fort, -2), (Factor::Armor, -1)];
    assert_eq!(field.factors(TANKS, theirs)[1..], sheltered);
    let fort = field.world().buildings().ids().next().unwrap();
    field.write(|world| world.building_mut(fort).unwrap().switch(false));
    assert_eq!(field.factors(TANKS, theirs)[1..], sheltered);
    let ours = field.put(MOTORIZED, field.us, 5, 4);
    assert_eq!(field.attack(ours, theirs).unwrap().odds, 1, "it does not");

    // tanks against tanks, armour counts for nothing in the open
    let mut field = Field::new();
    let theirs = field.put(TANKS, field.them, 6, 4);
    assert_eq!(field.factors(TANKS, theirs).len(), 1);
}

#[test]
fn test_what_keeps_a_unit_from_attacking() {
    let mut field = Field::new();
    let ours = field.place(field.us, 5, 4);
    let friend = field.place(field.us, 4, 4);
    let far = field.place(field.them, 7, 4);
    let theirs = field.place(field.them, 6, 4);
    let surveyors = field.put(SURVEYORS, field.us, 5, 3);
    let refused = |refusal| Err(CommandRejection::AttackRefused(refusal));
    assert_eq!(field.attack(ours, friend), refused(AttackRefusal::OwnUnit));
    assert_eq!(field.attack(ours, far), refused(AttackRefusal::NotAdjacent));
    assert_eq!(
        field.attack(surveyors, theirs),
        refused(AttackRefusal::NeverAttacks)
    );
    let of_them = field.attack(theirs, ours);
    assert!(matches!(of_them, Err(CommandRejection::NotYours(_))));

    field.write(|world| world.unit_mut(ours).unwrap().set_turns_unsupplied(2));
    assert_eq!(
        field.attack(ours, theirs),
        refused(AttackRefusal::OutOfSupply)
    );
    field.write(|world| world.unit_mut(ours).unwrap().set_turns_unsupplied(1));
    field.hit(ours, 0, 8);
    assert_eq!(
        field.attack(ours, theirs),
        refused(AttackRefusal::NoneActive)
    );

    // one that can, and once
    assert!(field.attack(friend, theirs).is_err(), "too far");
    field.write(|world| world.remove_unit(ours));
    let before = field.unit(friend).movement_left();
    field.go(friend, &[(5, 4)]).unwrap();
    assert_eq!(field.unit(friend).movement_left(), 0, "stopped there");
    assert!(before > 0 && field.attack(friend, theirs).is_ok());
    let again = field.attack(friend, theirs);
    assert_eq!(again, refused(AttackRefusal::AttackedAlready));

    // and nobody does where the scenario has no combat
    let mut field = Field::with(None, None, |_, _| OPEN);
    let ours = field.place(field.us, 5, 4);
    let theirs = field.place(field.them, 6, 4);
    assert_eq!(
        field.attack(ours, theirs),
        refused(AttackRefusal::NeverAttacks)
    );
}

/// So many attacks of `attacker` on infantry, each of fresh units, `ready` setting the two up.
fn fights(
    field: &mut Field,
    attacker: &str,
    count: usize,
    ready: impl Fn(&mut Field, UnitId, UnitId),
) -> Vec<Fight> {
    (0..count)
        .map(|_| {
            let ours = field.put(attacker, field.us, 5, 4);
            let theirs = field.place(field.them, 6, 4);
            ready(field, ours, theirs);
            let fight = field.fight(ours, theirs);
            for unit in [ours, theirs] {
                field.write(|world| world.remove_unit(unit));
            }
            fight
        })
        .collect()
}

#[test]
fn test_a_fight_goes_as_often_as_was_forecast() {
    const COUNT: usize = 1_200;
    // fresh units, then worn ones: between the two, everything there is can happen
    for (attacker, wear, odds) in [(MOTORIZED, (0, 0), 1), (TANKS, (2, 5), 5)] {
        let ready = |field: &mut Field, ours, theirs| {
            field.hit(ours, wear.0, 0);
            field.hit(theirs, wear.1, 0);
        };
        let mut field = Field::new();
        let ours = field.put(attacker, field.us, 5, 4);
        let theirs = field.place(field.them, 6, 4);
        ready(&mut field, ours, theirs);
        let told = field.forecast(ours, theirs).unwrap();
        assert_eq!(told.odds, odds);
        for unit in [ours, theirs] {
            field.write(|world| world.remove_unit(unit));
        }

        let fought = fights(&mut field, attacker, COUNT, ready);
        let check =
            |what: &str, among: &[Fight], percent: u8, happened: &dyn Fn(&Fight) -> bool| {
                let count = among.iter().filter(|fight| happened(fight)).count();
                let share = count as f64 * 100.0 / among.len() as f64;
                // three standard deviations, at the most there is with so many
                let apart = (f64::from(percent) - share).abs();
                assert!(apart < 4.4, "{attacker} {what}: {percent}% told, {share}%");
            };
        for chance in &told.attacker_loses {
            let lost = |fight: &Fight| fight.attacker.lost == chance.companies;
            check("loses", &fought, chance.percent, &lost);
        }
        for chance in &told.defender_loses {
            let lost = |fight: &Fight| fight.defender.lost == chance.companies;
            check("makes lose", &fought, chance.percent, &lost);
        }
        let gone = |fight: &Fight| fight.defender.destroyed;
        let fell_back = |fight: &Fight| fight.fell_back.is_some();
        check("destroys", &fought, told.destroyed, &gone);
        check("drives off", &fought, told.falls_back, &fell_back);
        let (cleared, held): (Vec<Fight>, Vec<Fight>) = fought
            .iter()
            .partition(|fight| gone(fight) || fell_back(fight));
        check("goes on", &cleared, told.overruns, &|fight| fight.again);
        assert!(held.iter().all(|fight| !fight.again));
        if attacker == TANKS {
            assert_eq!(
                (told.destroyed, told.falls_back, told.overruns),
                (30, 56, 30)
            );
        }
    }
}

#[test]
fn test_what_a_fight_costs_is_what_it_says() {
    let mut field = Field::new();
    for _ in 0..300 {
        let ours = field.put(MOTORIZED, field.us, 5, 4);
        let theirs = field.place(field.them, 6, 4);
        let fight = field.attack(ours, theirs).unwrap();
        assert_eq!(fight.odds, 1);
        let of = |side: super::Side, companies: u8| {
            let active = companies - side.lost - side.suppressed;
            (active, side.suppressed, side.lost)
        };
        assert_eq!(field.strength(ours), of(fight.attacker, 5));
        assert_eq!(field.strength(theirs), of(fight.defender, 8));
        // the attacker always pays something, and one that holds without a loss is pinned down
        let paid = (fight.attacker.lost, fight.attacker.suppressed);
        assert!(matches!(paid, (0, 1) | (1 | 2, 0)), "{paid:?}");
        let pinned = fight.defender.lost == 0 && fight.fell_back.is_none();
        assert_eq!(fight.defender.suppressed, if pinned { 3 } else { 0 });
        let hurt = fight.defender.lost + fight.defender.suppressed;
        assert_eq!(field.unit(theirs).hurt(), hurt);
        for unit in [ours, theirs] {
            field.write(|world| world.remove_unit(unit));
        }
    }
}

/// Attack until the infantry on (6, 4) has to fall back, with fresh tanks every time.
fn drive_off(field: &mut Field, theirs: UnitId) -> Fight {
    loop {
        let ours = field.put(TANKS, field.us, 5, 4);
        let fight = field.attack(ours, theirs).unwrap();
        assert!(!fight.defender.destroyed, "sooner than that");
        if fight.fell_back.is_some() || fight.cornered {
            return fight;
        }
        field.write(|world| world.remove_unit(ours));
    }
}

#[test]
fn test_a_unit_falls_back_away_from_its_enemies() {
    let mut field = Field::new();
    let theirs = field.place(field.them, 6, 4);
    // holds what is north and east of it: only the south east is left
    field.place(field.us, 7, 3);
    let fight = drive_off(&mut field, theirs);
    let tile = field.world().tile_index(at(6, 5)).unwrap();
    assert_eq!(fight.fell_back, Some(tile));
    assert_eq!(field.unit(theirs).position(), at(6, 5));

    // it holds no ground until a new turn begins
    assert!(field.unit(theirs).has_fallen_back());
    let ours = field.place(field.us, 7, 7);
    assert_eq!(field.go(ours, &[(7, 6), (6, 6), (5, 6)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(5, 6), "past it");
    field.play_turn();
    assert!(!field.unit(theirs).has_fallen_back());
    assert_eq!(field.unit(theirs).hurt(), 0);
    assert_eq!(field.go(ours, &[(6, 6), (6, 7)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(6, 6), "no longer");
}

#[test]
fn test_a_cornered_unit_is_suppressed_whole_and_a_forecast_tells_of_what_is_seen() {
    // an island of a single tile next to the attacker's
    let sea = (TerrainKind::DeepWater, Vegetation::None);
    let mut field = Field::on(|col, row| match (col, row) {
        (5 | 6, 4) => OPEN,
        _ => sea,
    });
    let theirs = field.place(field.them, 6, 4);
    let ours = field.put(TANKS, field.us, 5, 4);
    assert!(field.forecast(ours, theirs).unwrap().cornered);
    field.write(|world| world.remove_unit(ours));
    let fight = drive_off(&mut field, theirs);
    assert!(fight.cornered && fight.fell_back.is_none() && !fight.again);
    let (active, suppressed, _) = field.strength(theirs);
    assert_eq!(active, 0);
    assert_eq!(field.unit(theirs).position(), at(6, 4));
    // attacked again with nobody left to defend, at the best odds there are
    assert!(suppressed > 0);
    let last = field.unit(ours_on(&field, 5, 4)).has_attacked();
    assert!(last, "it has spent its attack");

    // the way out is taken by a unit out of the viewer's sight: the forecast says nothing of it
    let strip = |col: i16, row: i16| match (col, row) {
        (4..=9, 4) => OPEN,
        _ => sea,
    };
    let mut field = Field::on(strip);
    let theirs = field.place(field.them, 6, 4);
    field.place(field.them, 7, 4);
    let ours = field.put(TANKS, field.us, 5, 4);
    assert!(field.forecast(ours, theirs).unwrap().cornered, "in sight");
    let mut field = Field::on(|col, row| match (col, row) {
        // a forest hides what is behind it
        (6, 4) => FOREST,
        _ => strip(col, row),
    });
    let theirs = field.place(field.them, 6, 4);
    for col in 7..=9 {
        field.place(field.them, col, 4);
    }
    let ours = field.put(TANKS, field.us, 5, 4);
    field.look();
    let hidden = field.world().tile_index(at(7, 4)).unwrap();
    let fog = field.world().fog_of(field.us).unwrap();
    let visible = fog.visibility(hidden as usize) == TileVisibility::Visible;
    assert_eq!(field.forecast(ours, theirs).unwrap().cornered, visible);
}

fn ours_on(field: &Field, col: i16, row: i16) -> UnitId {
    let mut units = field.world().units().iter();
    let found = units.find(|(_, unit)| unit.position() == at(col, row));
    found.expect("one stands there").0
}

#[test]
fn test_a_unit_digs_in_by_staying_a_whole_turn_without_attacking() {
    let mut field = Field::new();
    let still = field.place(field.us, 3, 4);
    let moving = field.place(field.us, 3, 6);
    let attacking = field.place(field.us, 5, 2);
    let theirs = field.place(field.them, 6, 2);
    field.play_turn();
    let dug_in = |field: &Field| [still, moving, attacking].map(|id| field.unit(id).is_dug_in());
    assert_eq!(dug_in(&field), [true, true, true]);

    field.go(moving, &[(4, 6)]).unwrap();
    field.attack(attacking, theirs).unwrap();
    assert_eq!(dug_in(&field), [true, false, false], "at once");
    field.play_turn();
    assert_eq!(dug_in(&field), [true, false, false]);
    field.play_turn();
    assert_eq!(dug_in(&field), [true, true, true]);

    // one that is raised has not dug in the turn it is there
    let raised = Unit::recruit(&template(INFANTRY), field.us, at(9, 6));
    let raised = field.write(|world| world.insert_unit(raised));
    field.play_turn();
    assert!(!field.unit(raised).is_dug_in());
}

#[test]
fn test_what_going_without_supply_costs() {
    // out of reach of the only settlement, with an enemy next to one of the two
    let mut field = Field::supplied(2);
    let alone = field.place(field.us, 8, 1);
    let besieged = field.place(field.us, 8, 6);
    field.place(field.them, 9, 6);
    for unit in [alone, besieged] {
        field.hit(unit, 0, 1);
    }
    let both = |field: &Field| [alone, besieged].map(|unit| field.strength(unit));
    field.play_turn();
    assert_eq!(both(&field), [(7, 1, 0); 2], "nothing recovers");
    field.play_turn();
    assert_eq!(both(&field), [(7, 1, 0); 2]);
    assert_eq!(
        field.unit(alone).turns_unsupplied(),
        2,
        "too long to attack"
    );
    field.play_turn();
    assert_eq!(both(&field), [(0, 8, 0); 2], "none fights any longer");
    field.session.drain_events();
    field.play_turn();
    assert_eq!(both(&field), [(0, 8, 0), (0, 6, 2)], "next to an enemy");
    let starved: Vec<GameEvent> = field.session.drain_events();
    assert!(starved.iter().any(|event| matches!(
        event,
        GameEvent::UnitStarved { unit, lost: 2, .. } if *unit == besieged
    )));
    for _ in 0..3 {
        field.play_turn();
    }
    assert!(field.world().units().get(besieged).is_none(), "gone");
    assert_eq!(field.strength(alone), (0, 8, 0));
}

#[test]
fn test_the_same_orders_make_the_same_fights() {
    let fought = || {
        let mut field = Field::new();
        fights(&mut field, MOTORIZED, 40, |_, _, _| ())
    };
    let first = fought();
    assert_eq!(first, fought());
    assert!(
        first
            .iter()
            .any(|fight| fight.attacker != first[0].attacker)
    );
}

/// How often infantry, motorized infantry and tanks, one after the other, get a unit off its tile in one turn, in
/// percent.
fn dislodged(mut field: Field, defender: &str, dug_in: bool) -> f64 {
    const ASSAULTS: usize = 800;
    let won = (0..ASSAULTS)
        .filter(|_| {
            let theirs = field.put(defender, field.them, 6, 4);
            if dug_in {
                field.write(|world| world.unit_mut(theirs).unwrap().start_turn(0));
            }
            let ours = [(INFANTRY, 5, 4), (MOTORIZED, 5, 3), (TANKS, 5, 5)]
                .map(|(kind, col, row)| field.put(kind, field.us, col, row));
            let cleared = ours.iter().any(|&unit| {
                let fight = field.fight(unit, theirs);
                fight.defender.destroyed || fight.fell_back.is_some()
            });
            for unit in ours.into_iter().chain([theirs]) {
                field.write(|world| world.remove_unit(unit));
            }
            cleared
        })
        .count();
    won as f64 * 100.0 / ASSAULTS as f64
}

/// The balance of the default scenario's figures, against the chances worked out one by one.
#[test]
fn test_how_often_three_divisions_dislodge_one() {
    let mut fort = Field::new();
    fort.fortify(fort.them, 6, 4);
    let mut fort_dug_in = Field::new();
    fort_dug_in.fortify(fort_dug_in.them, 6, 4);
    let on = |ground| Field::on(move |col, row| if (col, row) == (6, 4) { ground } else { OPEN });
    for (field, defender, dug_in, expected, place) in [
        (Field::new(), INFANTRY, false, 95.6, "in the open"),
        (on(FOREST), INFANTRY, false, 74.1, "in a forest"),
        (fort, INFANTRY, false, 41.4, "on a fort"),
        (fort_dug_in, INFANTRY, true, 0.6, "dug in on a fort"),
        // no better than infantry on a fort
        (on(PEAK), CLIMBERS, false, 76.1, "on a mountain"),
        (on(PEAK), CLIMBERS, true, 41.4, "dug in on a mountain"),
        (Field::new(), HEAVY_TANKS, false, 90.6, "in the open"),
        (on(FOREST), HEAVY_TANKS, false, 57.4, "in a forest"),
    ] {
        let share = dislodged(field, defender, dug_in);
        assert!(
            (share - expected).abs() < 5.0,
            "{defender} {place}: {share}%"
        );
    }
}

#[test]
fn test_a_unit_moves_no_more_once_it_has_attacked() {
    let no_movement = Err(CommandRejection::IllegalMove {
        reason: "not enough movement points left",
    });
    let mut field = Field::new();
    let ours = field.place(field.us, 4, 4);
    let theirs = field.place(field.them, 6, 4);
    // it moves first, then attacks with some movement left
    assert_eq!(field.go(ours, &[(5, 4)]), Ok(()));
    field.attack(ours, theirs).unwrap();
    assert_eq!(field.unit(ours).movement_left(), 0);
    assert_eq!(field.go(ours, &[(4, 4)]), no_movement);
    assert_eq!(
        field.left_at(ours, 4, 4),
        None,
        "nor does the preview say so"
    );

    // one that can attack again does so from where it stands
    let mut field = Field::new();
    let again = loop {
        let theirs = field.place(field.them, 6, 4);
        field.hit(theirs, 7, 0);
        let ours = field.put(TANKS, field.us, 5, 4);
        if field.attack(ours, theirs).unwrap().again {
            break ours;
        }
        for unit in [ours, theirs] {
            field.write(|world| world.remove_unit(unit));
        }
    };
    assert!(!field.unit(again).has_attacked());
    assert_eq!(field.go(again, &[(4, 4)]), no_movement);

    field.play_turn();
    assert_eq!(
        field.go(again, &[(4, 4)]),
        Ok(()),
        "and moves the next turn"
    );
}

#[test]
fn test_mountains_stop_every_unit_but_one_that_climbs() {
    // a range across the whole map, on the sixth column
    let range = |col, _| if col == 5 { PEAK } else { OPEN };
    let mut field = Field::on(range);
    let infantry = field.place(field.us, 4, 4);
    let climbers = field.put(CLIMBERS, field.us, 4, 6);
    field.look();
    for unit in [infantry, climbers] {
        assert_eq!(field.unit(unit).movement_left(), 4 * POINT);
    }
    assert_eq!(
        field.go(infantry, &[(5, 4)]),
        Err(CommandRejection::IllegalMove {
            reason: "this unit cannot cross mountains",
        })
    );
    assert_eq!(field.left_at(infantry, 5, 4), None);
    assert_eq!(field.left_at(infantry, 6, 4), None, "nor past them");
    assert_eq!(field.left_at(climbers, 5, 6), Some(POINT));
    assert_eq!(field.left_at(climbers, 6, 6), Some(0));
    assert_eq!(field.go(climbers, &[(5, 6), (6, 6)]), Ok(()));
    assert_eq!(field.unit(climbers).position(), at(6, 6));

    // supply gets over them all the same
    let mut field = Field::with(Some(rules()), Some(5), range);
    assert!(field.supplies(5, 4) && !field.supplies(7, 4));
    let climbers = field.put(CLIMBERS, field.us, 5, 4);
    field.play_turn();
    assert_eq!(field.unit(climbers).turns_unsupplied(), 0);
}

#[test]
fn test_only_a_unit_that_climbs_falls_back_over_mountains() {
    let pass = |col, row| match (col, row) {
        (5 | 6, 4) => OPEN,
        _ => PEAK,
    };
    for (defender, cornered) in [(INFANTRY, true), (CLIMBERS, false)] {
        let mut field = Field::on(pass);
        let theirs = field.put(defender, field.them, 6, 4);
        let ours = field.put(TANKS, field.us, 5, 4);
        let told = field.forecast(ours, theirs).unwrap();
        assert_eq!(told.cornered, cornered, "{defender}");
    }
}

#[test]
fn test_a_unit_stops_next_to_an_enemy_that_holds_its_ground() {
    let mut field = Field::new();
    let ours = field.place(field.us, 3, 4);
    field.place(field.them, 6, 4);
    field.told();
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(5, 4), "no further");
    assert_eq!(field.unit(ours).movement_left(), 0);
    assert_eq!(
        field.told(),
        ["A rival's division stops the unit on its way."]
    );

    // it can leave from there, but only for one step where the enemy still holds the ground
    field.play_turn();
    assert_eq!(field.go(ours, &[(5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(5, 5));
    field.play_turn();
    assert_eq!(field.go(ours, &[(4, 5), (3, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(3, 5), "clear of it");
    assert_eq!(field.unit(ours).movement_left(), 2 * POINT);
}

#[test]
fn test_a_worn_out_enemy_holds_nothing_and_neither_does_anyone_without_rules() {
    let mut field = Field::new();
    let ours = field.place(field.us, 3, 4);
    let theirs = field.place(field.them, 6, 4);
    field.hit(theirs, 1, 5);
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(4, 5));

    let mut field = Field::with(None, None, |_, _| OPEN);
    let ours = field.place(field.us, 3, 4);
    field.place(field.them, 6, 4);
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(4, 5));
}

#[test]
fn test_the_preview_tells_of_the_enemies_in_sight_and_of_no_other() {
    let mut field = Field::new();
    let ours = field.place(field.us, 2, 4);
    field.place(field.them, 6, 4);
    // three tiles away, and it sees two: nothing says that it would be stopped
    field.go(ours, &[(3, 4)]).unwrap();
    assert_eq!(field.left_at(ours, 5, 4), Some(POINT));
    field.go(ours, &[(4, 4)]).unwrap();
    assert_eq!(field.unit(ours).movement_left(), 2 * POINT);
    assert_eq!(field.left_at(ours, 5, 4), Some(0), "now it does");
    assert_eq!(field.left_at(ours, 4, 5), Some(POINT));
}

#[test]
fn test_supply_does_not_get_through_ground_an_enemy_holds() {
    let mut field = Field::supplied(5);
    assert!(field.supplies(5, 4) && field.supplies(7, 4));
    let theirs = field.place(field.them, 6, 4);
    assert!(!field.supplies(5, 4), "next to it");
    assert!(field.supplies(4, 4));

    // a unit of its own there keeps the way open
    field.place(field.us, 5, 4);
    assert!(field.supplies(5, 4));

    // and the seat is supplied whatever stands next to it
    let next_door = field.place(field.them, 3, 4);
    assert!(field.supplies(2, 4));
    assert!(!field.supplies(3, 4) && !field.supplies(4, 4));

    // one that holds nothing only takes the tile it stands on
    field.hit(next_door, 0, 6);
    field.hit(theirs, 0, 6);
    assert!(field.supplies(4, 4) && !field.supplies(3, 4));
}

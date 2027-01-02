use std::{cell::RefCell, rc::Rc};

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
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        combat::{
            self, Armor, AttackRefusal, ByOdds, CombatRules, Cover, Factor, Forecast, Shortage,
        },
        ids::{NationId, SimulationID, UnitId},
        military::{Unit, UnitTemplate, damage_unit},
        movement::POINT,
        nations::Nation,
        outposts::OutpostLevel,
        settlements::Settlement,
        strength::{Damage, Recovery},
        theatre::Truth,
    },
};

use super::{
    Bonuses, Deed, Endurance, Engagement, ExperienceRules, Fighter, Find, Tier, Tiers, Toll,
    dilute, is_dug_in, movement_of, sight_of,
};

/// Rules that write down what they are told of, and have every deed teach as much as any other. Recruits cost a unit
/// half of its experience.
#[derive(Clone, Debug)]
pub struct Witness {
    told: Rc<RefCell<Vec<(Fighter, Deed)>>>,
    earned: Result<u32, &'static str>,
}

impl Witness {
    pub fn of(earned: Result<u32, &'static str>) -> Self {
        Self {
            told: Rc::default(),
            earned,
        }
    }

    /// What was done since it was last asked, and how much experience whoever did it had by then.
    pub fn deeds(&self) -> Vec<(u32, Deed)> {
        let told = self.told.take().into_iter();
        told.map(|(by, deed)| (by.experience, deed)).collect()
    }
}

impl ExperienceRules for Witness {
    fn earned(&self, by: &Fighter, deed: &Deed) -> Result<u32, String> {
        self.told.borrow_mut().push((by.clone(), deed.clone()));
        self.earned.map_err(str::to_string)
    }

    fn reinforced(&self, unit: &Fighter) -> Result<u32, String> {
        let told = self.earned.map_err(str::to_string);
        told.map(|_| unit.experience / 2)
    }
}

const SOLDIERS: &str = "soldiers";
const CAMP: &str = "camp";

/// What takes a unit to the second tier.
const SEASONED: u32 = 10;

const GIVEN: Bonuses = Bonuses {
    attack: 2,
    defence: 1,
    recovery: 1,
    movement: 1,
    sight: 1,
    overruns: 30,
    digs_in_at_once: true,
    shortage: Endurance {
        no_attack: 1,
        suppressed: 1,
        losing: 1,
    },
};

fn tier(id: &str, from: u32, bonuses: Bonuses) -> Tier {
    Tier {
        id: id.to_string(),
        name: id.to_string(),
        from,
        chevrons: 0,
        bonuses,
    }
}

fn tiers() -> Tiers {
    let raw = tier("raw", 0, Bonuses::default());
    Tiers::new(vec![raw, tier("seasoned", SEASONED, GIVEN)]).expect("they make sense")
}

/// Fights that leave nothing to chance: the attacker loses a company, the defender so many, and it falls back or not.
fn fighting(defender_loses: u8, falls_back: bool) -> CombatRules {
    CombatRules {
        swing: [0, 0, 100, 0, 0],
        attacker_loses: ByOdds([1; 13]),
        defender_loses: ByOdds([defender_loses; 13]),
        defender_suppressed: ByOdds([2; 13]),
        falls_back: ByOdds([if falls_back { 100 } else { 0 }; 13]),
        overruns: ByOdds([20; 13]),
        cover: Cover {
            dug_in: 1,
            ..Cover::default()
        },
        armor: Armor::default(),
        pack: 0,
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 2,
            suppressed: 3,
            losing: 4,
            loses: 1,
        },
    }
}

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn at((col, row): (i16, i16)) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// Eight companies that go four tiles, see two, and bring back two suppressed ones a turn.
fn soldiers() -> UnitTemplate {
    let recovery = Recovery::UpTo(2);
    UnitTemplate::new(named(SOLDIERS), SOLDIERS.to_string(), 4, 2, 8, recovery).fighting(2, 2)
}

/// Two nations on open ground, the first being played.
struct Field {
    session: GameSession,
    witness: Witness,
    us: NationId,
    them: NationId,
}

impl Field {
    fn new(rules: CombatRules) -> Self {
        Self::taught(rules, Ok(4))
    }

    fn taught(rules: CombatRules, earned: Result<u32, &'static str>) -> Self {
        let shape = RectangularHexMapShape::new(20, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.register_unit_template(soldiers());
        let level = BuildingLevel {
            cost: [].into(),
            turns: 1,
            maintenance: [].into(),
            production: [].into(),
            housing: 0,
            stores: [].into(),
            outpost: Some(OutpostLevel::default()),
            sprite: CAMP.to_string(),
        };
        let camp = BuildingTemplate::new(named(CAMP), CAMP.to_string(), None, vec![level]);
        world.register_building_template(camp);
        world.set_combat_rules(rules, 23);
        let witness = Witness::of(earned);
        world.set_experience(tiers(), Box::new(witness.clone()));
        let [us, them] = ["us", "them"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        Self {
            session: GameSession::new(world, 11, us),
            witness,
            us,
            them,
        }
    }

    fn write<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
        self.session.write(write)
    }

    /// Soldiers ready for the turn, who have yet to dig in.
    fn place(&mut self, owner: NationId, tile: (i16, i16)) -> UnitId {
        let mut unit = Unit::recruit(&soldiers(), owner, at(tile));
        unit.start_turn(4 * POINT);
        self.write(|world| world.insert_unit(unit))
    }

    /// The same, in the second tier.
    fn season(&mut self, unit: UnitId) {
        self.write(|world| {
            let unit = world.unit_mut(unit).expect("it stands");
            unit.set_experience(SEASONED);
        });
    }

    fn hit(&mut self, unit: UnitId, lost: u8, suppressed: u8) {
        let damage = Damage { lost, suppressed };
        self.write(|world| damage_unit(world, unit, damage, &mut EventBuffer::new()));
    }

    fn unit(&self, unit: UnitId) -> &Unit {
        let units = self.session.world().units();
        units.get(unit).expect("it stands")
    }

    fn fight(&mut self, unit: UnitId, target: UnitId) -> Vec<GameEvent> {
        let mut events = EventBuffer::new();
        self.write(|world| combat::attack(world, unit, target, &mut events))
            .expect("nothing keeps it from it");
        events.drain()
    }

    fn weigh(&self, unit: UnitId, target: UnitId) -> Result<Forecast, AttackRefusal> {
        let told = combat::weigh_up(&Truth(self.session.world()), unit, target)?;
        Ok(told.expect("both are there"))
    }

    fn go(&mut self, unit: UnitId, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
        let path = path.iter().copied().map(at).collect();
        self.session.submit(GameCommand::MoveUnit { unit, path })
    }

    fn play_turn(&mut self) {
        self.session.begin_turn().expect("nothing holds it back");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }
}

/// Soldiers of `companies`, as they are told of.
fn fighter(companies: u8) -> Fighter {
    Fighter {
        template: named(SOLDIERS),
        is_raider: false,
        experience: 0,
        tier: "raw".to_string(),
        companies,
        most: 8,
    }
}

fn losing(lost: u8) -> Toll {
    Toll {
        lost,
        ..Toll::default()
    }
}

#[test]
fn test_units_go_from_tier_to_tier() {
    let tiers = tiers();
    let id_at = |experience| tiers.at(experience).map(|tier| tier.id.as_str());
    assert_eq!(id_at(0), Some("raw"));
    assert_eq!(id_at(9), Some("raw"));
    assert_eq!(id_at(10), Some("seasoned"));
    assert_eq!(id_at(u32::MAX), Some("seasoned"));
    assert_eq!((tiers.rank_at(9), tiers.rank_at(10)), (0, 1));
    assert_eq!(tiers.bonuses_at(9), Bonuses::default());
    assert_eq!(tiers.bonuses_at(10), GIVEN);

    let none = Tiers::default();
    assert_eq!((none.rank_at(99), none.at(99)), (0, None));
    assert_eq!(none.bonuses_at(99), Bonuses::default());
}

#[test]
fn test_tiers_that_make_no_sense_are_refused() {
    let plain = |id, from| tier(id, from, Bonuses::default());
    let wrong = |tiers| Tiers::new(tiers).expect_err("they make none");
    assert_eq!(
        wrong(vec![plain("raw", 1)]),
        "units start in the first tier, `raw`, so it is from 0 experience, not 1"
    );
    assert_eq!(
        wrong(vec![plain("raw", 0), plain("old", 5), plain("older", 5)]),
        "the tier `older` is from 5 experience, no more than `old` before it, from 5"
    );
    assert_eq!(
        wrong(vec![plain("raw", 0), plain("old", 5), plain("raw", 9)]),
        "the tier `raw` is there twice"
    );
}

#[test]
fn test_a_fight_teaches_both_who_were_in_it() {
    let mut field = Field::new(fighting(2, false));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    field.fight(ours, theirs);
    let attack = Engagement {
        attacking: true,
        odds: 0,
        enemy: fighter(8),
        own: losing(1),
        other: losing(2),
        helped_by: 0,
    };
    let defence = Engagement {
        attacking: false,
        own: losing(2),
        other: losing(1),
        ..attack.clone()
    };
    let told = [(0, Deed::Fought(attack)), (0, Deed::Fought(defence))];
    assert_eq!(field.witness.deeds(), told);
    for unit in [ours, theirs] {
        assert_eq!(field.unit(unit).experience(), 4);
    }
}

#[test]
fn test_a_unit_driven_off_is_told_from_one_that_had_nowhere_to_go() {
    let defender_of = |field: &Field| {
        let deeds = field.witness.deeds().into_iter();
        let fights = deeds.filter_map(|(_, deed)| match deed {
            Deed::Fought(fight) => Some(fight),
            _ => None,
        });
        let [attack, defence] = fights.collect::<Vec<_>>().try_into().expect("two sides");
        assert_eq!(attack.other, defence.own, "both tell of the same fight");
        assert_eq!(attack.own, losing(1));
        defence.own
    };
    let mut field = Field::new(fighting(1, true));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    field.fight(ours, theirs);
    let driven_off = Toll {
        fell_back: true,
        ..losing(1)
    };
    assert_eq!(defender_of(&field), driven_off);

    let mut field = Field::new(fighting(1, true));
    let theirs = field.place(field.them, (6, 4));
    let shape = field.session.world().shape();
    let around: Vec<CubeCoords> = shape.neighbors(at((6, 4))).collect();
    let around = around.into_iter().map(|coords| {
        let offset = OffsetCoords::from(coords);
        field.place(field.us, (offset.col(), offset.row()))
    });
    let ours = around.collect::<Vec<_>>()[0];
    field.fight(ours, theirs);
    let cornered = Toll {
        suppressed: 7,
        cornered: true,
        ..losing(1)
    };
    assert_eq!(defender_of(&field), cornered);
}

#[test]
fn test_destroying_a_unit_teaches_all_who_attacked_it_that_turn() {
    let mut field = Field::new(fighting(3, false));
    let [first, second, third] = [(5, 4), (7, 4), (6, 3)].map(|tile| field.place(field.us, tile));
    let theirs = field.place(field.them, (6, 4));
    field.fight(first, theirs);
    field.fight(second, theirs);
    field.witness.deeds();
    field.fight(third, theirs);

    let enemy = Fighter {
        experience: 8,
        ..fighter(2)
    };
    let last = Engagement {
        attacking: true,
        odds: 4,
        enemy: enemy.clone(),
        own: losing(1),
        other: Toll {
            destroyed: true,
            ..losing(2)
        },
        helped_by: 2,
    };
    let helped = Deed::HelpedDestroy { enemy, others: 2 };
    let told = [(0, Deed::Fought(last)), (4, helped.clone()), (4, helped)];
    assert_eq!(
        field.witness.deeds(),
        told,
        "and nothing is told of the dead"
    );
    assert_eq!(field.unit(first).experience(), 8);
}

#[test]
fn test_an_attack_of_an_earlier_turn_is_no_help() {
    let mut field = Field::new(fighting(7, false));
    let [first, second] = [(5, 4), (7, 4)].map(|tile| field.place(field.us, tile));
    let theirs = field.place(field.them, (6, 4));
    field.fight(first, theirs);
    assert_eq!(field.unit(theirs).assailants(), [first]);
    field.play_turn();
    assert!(field.unit(theirs).assailants().is_empty());
    field.witness.deeds();
    field.fight(second, theirs);
    let deeds = field.witness.deeds();
    let [(_, Deed::Fought(last))] = deeds.as_slice() else {
        panic!("only the one that destroyed it learns from it, not {deeds:?}");
    };
    assert!(last.other.destroyed);
    assert_eq!(last.helped_by, 0);
}

#[test]
fn test_experience_shifts_the_odds() {
    let mut field = Field::new(fighting(1, false));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    let told = field.weigh(ours, theirs).unwrap();
    assert_eq!(told.factors, [(Factor::Strength, 0)]);
    assert_eq!((told.odds, told.overruns), (0, 20));

    field.season(ours);
    let told = field.weigh(ours, theirs).unwrap();
    let learned = (Factor::Experience, 2);
    assert_eq!(told.factors, [(Factor::Strength, 0), learned]);
    assert_eq!((told.odds, told.overruns), (2, 50));

    // one that learned as much defends the better for it, and digs in on the spot
    field.season(theirs);
    let told = field.weigh(ours, theirs).unwrap();
    let facing = (Factor::DefenderExperience, -1);
    assert_eq!(
        told.factors,
        [(Factor::Strength, 0), (Factor::DugIn, -1), learned, facing]
    );
    assert_eq!(told.odds, 0);
    let fought = field.fight(ours, theirs);
    let Some(GameEvent::UnitAttacked(fight)) = fought.first() else {
        panic!("an attack is told of first, not {fought:?}");
    };
    assert_eq!(fight.odds, 0, "as foreseen");
}

#[test]
fn test_a_seasoned_unit_digs_in_at_once_unless_it_attacked() {
    let mut field = Field::new(fighting(1, false));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    let dug_in = |field: &Field| {
        let theatre = Truth(field.session.world());
        is_dug_in(&theatre, field.unit(ours))
    };
    assert!(!dug_in(&field));
    field.season(ours);
    assert!(dug_in(&field));
    // whether or not it can attack again
    field.write(|world| world.unit_mut(ours).unwrap().spend_attack(true));
    assert!(!dug_in(&field));
    field.play_turn();
    assert!(dug_in(&field));
    field.season(theirs);
    field.write(|world| world.unit_mut(ours).unwrap().fall_back(at((3, 4))));
    assert!(!dug_in(&field), "nor if it was driven off");
}

#[test]
fn test_a_seasoned_unit_goes_further_sees_further_and_recovers_faster() {
    let mut field = Field::new(fighting(1, false));
    let seat = Settlement::found("Seat".to_string(), field.us, at((2, 4)));
    field.write(|world| world.insert_settlement(seat));
    let [green, seasoned] = [(2, 3), (2, 5)].map(|tile| field.place(field.us, tile));
    field.season(seasoned);
    for unit in [green, seasoned] {
        field.hit(unit, 0, 6);
    }
    let figures = [green, seasoned].map(|unit| {
        let theatre = Truth(field.session.world());
        let unit = field.unit(unit);
        (movement_of(&theatre, unit), sight_of(&theatre, unit))
    });
    assert_eq!(figures, [(4, 2), (5, 3)]);

    field.play_turn();
    let after = [green, seasoned].map(|unit| {
        let unit = field.unit(unit);
        (unit.movement_left(), unit.strength().suppressed())
    });
    assert_eq!(after, [(4 * POINT, 4), (5 * POINT, 3)]);
}

#[test]
fn test_a_seasoned_unit_does_without_supply_for_longer() {
    let mut field = Field::new(fighting(1, false));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    let mut left_after = |turns, seasoned: bool| {
        field.write(|world| {
            let unit = world.unit_mut(ours).unwrap();
            unit.set_turns_unsupplied(turns);
            unit.set_experience(if seasoned { SEASONED } else { 0 });
            unit.strength_mut().recover(Recovery::All);
        });
        let can_attack = field.weigh(ours, theirs).is_ok();
        let us = field.us;
        field.write(|world| combat::wear_unsupplied(world, us, &mut EventBuffer::new()));
        let strength = field.unit(ours).strength();
        (can_attack, strength.active(), strength.lost())
    };
    assert_eq!(left_after(1, false), (true, 8, 0));
    assert_eq!(left_after(2, false), (false, 8, 0));
    assert_eq!(left_after(2, true), (true, 8, 0));
    assert_eq!(left_after(3, false), (false, 0, 0));
    assert_eq!(left_after(3, true), (false, 8, 0));
    assert_eq!(left_after(4, true), (false, 0, 0));
    assert_eq!(left_after(4, false), (false, 0, 1));
}

#[test]
fn test_reaching_a_tier_is_told_and_so_is_falling_back_from_it() {
    let mut field = Field::taught(fighting(1, false), Ok(10));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    let reached = |nation, unit, tile, tier: &str, rose| {
        let tile = field.session.world().tile_index(at(tile)).unwrap();
        let tier = tier.to_string();
        GameEvent::TierReached {
            nation,
            unit,
            tile,
            tier,
            rose,
        }
    };
    let (us, them) = (field.us, field.them);
    let rose = [
        reached(us, ours, (5, 4), "seasoned", true),
        reached(them, theirs, (6, 4), "seasoned", true),
    ];
    let fell = reached(us, ours, (5, 4), "raw", false);
    assert_eq!(field.fight(ours, theirs)[1..], rose);

    // it lost a company in that fight, and is halfway back to where it started for it
    let mut events = EventBuffer::new();
    field.write(|world| dilute(world, ours, &mut events));
    assert_eq!(field.unit(ours).experience(), 5);
    assert_eq!(events.drain(), [fell]);
}

#[test]
fn test_recruits_dilute_experience_only_where_they_are_needed() {
    let mut field = Field::new(fighting(1, false));
    let ours = field.place(field.us, (5, 4));
    field.season(ours);
    let diluted = |field: &mut Field| {
        field.write(|world| dilute(world, ours, &mut EventBuffer::new()));
        field.unit(ours).experience()
    };
    assert_eq!(diluted(&mut field), 10, "it is at full strength");
    field.hit(ours, 0, 3);
    assert_eq!(diluted(&mut field), 10, "suppressed is not lost");
    field.hit(ours, 1, 0);
    assert_eq!(diluted(&mut field), 5);
}

#[test]
fn test_a_rule_that_fails_says_so_and_changes_nothing() {
    let mut field = Field::taught(fighting(1, false), Err("no such unit"));
    let ours = field.place(field.us, (5, 4));
    let theirs = field.place(field.them, (6, 4));
    let complaint = |nation| GameEvent::Log {
        nation: Some(nation),
        message: "no such unit".to_string(),
    };
    let told = [complaint(field.us), complaint(field.them)];
    assert_eq!(field.fight(ours, theirs)[1..], told);

    field.season(ours);
    let mut events = EventBuffer::new();
    field.write(|world| dilute(world, ours, &mut events));
    assert_eq!(field.unit(ours).experience(), SEASONED);
    assert_eq!(events.drain(), [complaint(field.us)]);
}

#[test]
fn test_the_first_to_see_what_others_have_learns_from_it() {
    let mut field = Field::new(fighting(1, false));
    let [first, second] = [(3, 4), (3, 5)].map(|tile| field.place(field.us, tile));
    let them = field.them;
    field.write(|world| {
        world.insert_settlement(Settlement::found("Seat".to_string(), them, at((8, 4))));
        let camp = Building::order(named(CAMP), them, Seat::Alone, at((7, 5)), 1);
        world.insert_building(camp);
    });
    field.session.look_around();
    field.go(first, &[(4, 4), (5, 4)]).unwrap();
    assert_eq!(field.witness.deeds(), [], "nothing in sight yet");
    field.go(first, &[(6, 4)]).unwrap();
    let mut found = field.witness.deeds();
    found.sort_by_key(|(_, deed)| *deed == Deed::Found(Find::Outpost));
    let told = [
        (0, Deed::Found(Find::Settlement)),
        (4, Deed::Found(Find::Outpost)),
    ];
    assert_eq!(found, told);
    field.go(second, &[(4, 5), (5, 5), (6, 5)]).unwrap();
    assert_eq!(field.witness.deeds(), [], "its nation knows of them");
}

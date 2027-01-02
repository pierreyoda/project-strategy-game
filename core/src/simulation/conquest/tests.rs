//! A division of the first nation's at the gates of what the second has.

use super::{
    Aftermath, BuildingsFate, ConquestRules, Prize, PrizeOf, PrizeRefusal, TakenSettlement,
    prizes_of,
};
use crate::{
    game::{
        ai::{ControllerSlot, NationController, NationView},
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        session::{GameSession, TurnRefusal},
        state::{Outcome, World, WorldMut},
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
        combat::{Armor, ByOdds, CombatRules, Cover, Shortage},
        districts::District,
        effects::Effects,
        experience::{Deed, Find, Tiers, tests::Witness},
        ids::{BuildingId, EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        military::{Unit, UnitTemplate, damage_unit},
        movement::{POINT, reachable},
        nations::Nation,
        outposts::{self, OutpostLevel},
        people::{
            mayors::MayorRules,
            names::{Culture, LeaderNames},
            traits::{Trait, TraitKind},
        },
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery},
        theatre::{KnownTo, Truth},
    },
};

const CAMP: &str = "camp";
const MINE: &str = "mine";
const DIVISION: &str = "division";
/// Where the second nation's settlement is.
const SEAT: (i16, i16) = (6, 4);

fn at((col, row): (i16, i16)) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

/// What becomes of any settlement; no capital can be taken without it.
#[derive(Debug)]
struct Always(Option<Aftermath>);

impl ConquestRules for Always {
    fn aftermath(&self, taken: &TakenSettlement) -> Result<Aftermath, String> {
        match self.0 {
            Some(aftermath) => Ok(aftermath),
            None => Err(format!("{} people hold it", taken.population)),
        }
    }
}

const HURT: Aftermath = Aftermath {
    leaving: 30,
    buildings: BuildingsFate::Kept,
};

fn fighting() -> CombatRules {
    CombatRules {
        swing: [6, 24, 40, 24, 6],
        attacker_loses: ByOdds([0; 13]),
        defender_loses: ByOdds([0; 13]),
        defender_suppressed: ByOdds([0; 13]),
        falls_back: ByOdds([0; 13]),
        overruns: ByOdds([0; 13]),
        cover: Cover::default(),
        armor: Armor::default(),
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

struct Front {
    session: GameSession,
    us: NationId,
    them: NationId,
    seat: SettlementId,
    witness: Witness,
}

impl Front {
    fn new() -> Self {
        Self::under(Some(Always(Some(HURT))))
    }

    fn under(rules: Option<Always>) -> Self {
        Self::among(rules, &[])
    }

    /// The two of them and `others`, which have nothing yet.
    fn among(rules: Option<Always>, others: &[&str]) -> Self {
        Self::on(SettlementLevel::default(), rules, others)
    }

    fn on(level: SettlementLevel, rules: Option<Always>, others: &[&str]) -> Self {
        let shape = RectangularHexMapShape::new(20, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.register_unit_template(division());
        for id in [CAMP, MINE] {
            let level = BuildingLevel {
                cost: [].into(),
                turns: 1,
                maintenance: [].into(),
                production: [].into(),
                housing: 0,
                stores: [].into(),
                outpost: (id == CAMP).then(OutpostLevel::default),
                sprite: id.to_string(),
            };
            let levels = vec![level.clone(), level];
            let template = BuildingTemplate::new(named(id), id.to_string(), None, levels);
            world.register_building_template(template);
        }
        world.set_settlement_levels(SettlementLevels::new(vec![level]));
        world.set_combat_rules(fighting(), 23);
        let witness = Witness::of(Ok(1));
        world.set_experience(Tiers::default(), Box::new(witness.clone()));
        if let Some(rules) = rules {
            world.set_conquest_rules(Box::new(rules));
        }
        world.set_cultures(
            ["ours", "theirs"].map(|id| Culture {
                id: named(id),
                places: vec!["Landfall".to_string()],
                leaders: LeaderNames {
                    women: vec!["Ada".to_string()],
                    men: vec!["Bo".to_string()],
                    last: vec![format!("Of {id}")],
                },
            }),
            7,
        );
        world.register_trait(Trait {
            id: named("bold"),
            name: "Bold".to_string(),
            kind: TraitKind::Ability,
            effects: Effects::default(),
            excludes: Vec::new(),
            weight: 1,
        });
        let traits = vec![vec![TraitKind::Ability]];
        world.set_mayor_rules(MayorRules { traits }, 7);
        let [us, them] = ["ours", "theirs"].map(|name| {
            let mut nation = Nation::new(named(name), name.to_string());
            nation.set_culture(Some(named(name)));
            world.register_nation(nation)
        });
        for name in others {
            world.register_nation(Nation::new(named(name), name.to_string()));
        }
        let mut front = Self {
            session: GameSession::new(world, 11, us),
            us,
            them,
            seat: SettlementId::from_index(0),
            witness,
        };
        front.settle(us, (15, 4), 500);
        front.seat = front.settle(them, SEAT, 1_000);
        front
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn write<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
        self.session.write(write)
    }

    fn settle(&mut self, nation: NationId, tile: (i16, i16), people: u32) -> SettlementId {
        self.write(|world| {
            let founded = Settlement::found(format!("Seat {}", tile.0), nation, at(tile));
            let id = world.insert_settlement(founded);
            world.set_population(id, people);
            id
        })
    }

    /// A division of eight companies, ready for the turn. It sees as far as it goes.
    fn place(&mut self, nation: NationId, tile: (i16, i16)) -> UnitId {
        let mut unit = Unit::recruit(&division(), nation, at(tile));
        unit.start_turn(4 * POINT);
        let id = self.write(|world| world.insert_unit(unit));
        self.session.look_around();
        id
    }

    fn suppress(&mut self, unit: UnitId, companies: u8) {
        let damage = Damage {
            lost: 0,
            suppressed: companies,
        };
        self.write(|world| damage_unit(world, unit, damage, &mut Default::default()));
    }

    /// A building at a level, 0 for one still being built, and its works towards the next.
    fn build(&mut self, id: &str, seat: Seat, tile: (i16, i16), level: u8) -> BuildingId {
        let owner = self.them;
        self.write(|world| {
            let ordered = Building::order(named(id), owner, seat, at(tile), 5);
            let mut building = ordered;
            for _ in 0..level * 5 {
                if building.works().is_none() {
                    building.start_upgrade(5);
                }
                building.advance_works();
            }
            if building.works().is_none() {
                building.start_upgrade(5);
            }
            let id = world.insert_building(building);
            if seat == Seat::Alone {
                outposts::settle_in(world, id);
            }
            id
        })
    }

    /// Have a nation give these orders every turn.
    fn play(&mut self, nation: NationId, orders: &[GameCommand]) {
        let stubborn = Stubborn(orders.to_vec());
        let controller = ControllerSlot::Ai(Box::new(stubborn));
        self.session.set_controller(nation, controller);
    }

    fn go(&mut self, unit: UnitId, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
        let path = path.iter().copied().map(at).collect();
        self.session.submit(GameCommand::MoveUnit { unit, path })
    }

    fn end_turn(&mut self) {
        self.session.begin_turn().expect("nothing to settle");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }

    fn seat(&self) -> &Settlement {
        self.world().settlements().get(self.seat).unwrap()
    }

    fn people(&self) -> u32 {
        self.world().population_of(self.seat())
    }

    fn told(&mut self) -> Vec<String> {
        let events = self.session.drain_events().into_iter();
        let ours = self.us;
        events
            .filter_map(|event| match event {
                GameEvent::Log { nation, message } if nation == Some(ours) => Some(message),
                _ => None,
            })
            .collect()
    }
}

fn division() -> UnitTemplate {
    let name = DIVISION.to_string();
    UnitTemplate::new(named(DIVISION), name, 4, 4, 8, Recovery::UpTo(3)).fighting(2, 2)
}

#[test]
fn test_a_division_that_enters_a_settlement_takes_it_there_and_then() {
    let mut front = Front::new();
    let former = front
        .world()
        .mayor_of(front.seat)
        .expect("one")
        .id_card()
        .number();
    let unit = front.place(front.us, (8, 4));
    front.session.drain_events();

    front.go(unit, &[(7, 4), SEAT]).unwrap();
    assert_eq!(front.seat().owner(), front.us);
    assert_eq!(front.people(), 700, "30 of 100 leave");
    let mayor = front.world().mayor_of(front.seat).expect("another");
    assert_ne!(mayor.id_card().number(), former);
    assert_eq!(mayor.id_card().name().last(), "Of ours");
    assert_eq!(mayor.traits(), [named("bold")]);
    let named = mayor.id_card().name().to_string();
    assert_eq!(front.world().leaders().len(), 2, "the former one is gone");

    let tile = front.world().tile_index(at(SEAT)).unwrap();
    let events = front.session.drain_events();
    assert!(events.contains(&GameEvent::SettlementTaken {
        nation: front.us,
        from: front.them,
        settlement: front.seat,
        tile,
        left: 300,
    }));
    let log = |nation, message: String| GameEvent::Log {
        nation: Some(nation),
        message,
    };
    let taken = format!("Seat 6 was taken. 300 of its people left. {named} runs it from now on.");
    assert!(events.contains(&log(front.us, taken)), "{events:?}");
    assert!(events.contains(&log(front.them, "Seat 6 was lost to ours.".to_string())));
}

#[test]
fn test_what_is_taken_supplies_its_new_owner_there_and_then() {
    let supplying = SettlementLevel {
        supply: Some(3),
        ..SettlementLevel::default()
    };
    let mut front = Front::on(supplying, Some(Always(Some(HURT))), &[]);
    let last = front.settle(front.them, (1, 1), 500);
    let unit = front.place(front.us, (8, 4));
    front.end_turn();
    let supplies = |front: &Front, nation, tile| front.world().supplies(nation, at(tile));
    assert!(!supplies(&front, front.us, (8, 4)), "far from home");
    assert!(supplies(&front, front.them, SEAT));

    front.go(unit, &[(7, 4), SEAT]).unwrap();
    assert!(supplies(&front, front.us, SEAT));
    assert!(
        supplies(&front, front.us, (8, 4)),
        "as far as the settlement does"
    );
    assert!(!supplies(&front, front.them, SEAT));
    let theirs = front.world().settlements().get(last).unwrap().position();
    assert!(
        front.world().supplies(front.them, theirs),
        "what they have left does"
    );
}

#[test]
fn test_a_unit_is_told_what_it_can_take_and_what_would_become_of_it() {
    let mut front = Front::new();
    let camp = front.build(CAMP, Seat::Alone, (9, 6), 1);
    let unit = front.place(front.us, (8, 4));
    let tile = |front: &Front, at_| front.world().tile_index(at(at_)).unwrap();
    let as_it_stands = Aftermath {
        leaving: 0,
        buildings: BuildingsFate::Kept,
    };
    let prizes = |front: &Front| prizes_of(front.world(), front.us, unit);
    let whole = [
        Prize {
            tile: tile(&front, SEAT),
            of: PrizeOf::Settlement(front.seat),
            terms: Ok(HURT),
        },
        Prize {
            tile: tile(&front, (9, 6)),
            of: PrizeOf::Outpost(camp),
            terms: Ok(as_it_stands),
        },
    ];
    assert_eq!(prizes(&front), whole);
    assert_eq!(prizes_of(front.world(), front.them, unit), [], "not theirs");

    // too worn to hold anything
    front.suppress(unit, 6);
    let refused = whole.map(|prize| Prize {
        terms: Err(PrizeRefusal::TooFewCompanies(3)),
        ..prize
    });
    assert_eq!(prizes(&front), refused);
    let told = PrizeRefusal::TooFewCompanies(3).to_string();
    assert_eq!(told, "it takes a division with 3 active companies");

    // the scenario's own reasons are passed on, and one without the rules has nothing to take
    let mut front = Front::under(Some(Always(None)));
    let unit = front.place(front.us, (8, 4));
    let [prize] = &prizes_of(front.world(), front.us, unit)[..] else {
        panic!("the settlement alone");
    };
    assert!(matches!(prize.terms, Err(PrizeRefusal::Rules(_))));
    let mut front = Front::under(None);
    let unit = front.place(front.us, (8, 4));
    assert_eq!(prizes_of(front.world(), front.us, unit), []);
}

#[test]
fn test_what_can_be_taken_on_unexplored_ground_is_not_given_away() {
    let mut front = Front::new();
    let mut unit = Unit::recruit(&division(), front.us, at((8, 4)));
    unit.start_turn(4 * POINT);
    let unit = front.write(|world| world.insert_unit(unit));
    let prizes = |front: &Front| prizes_of(front.world(), front.us, unit).len();
    assert_eq!(prizes(&front), 0, "it has not looked around yet");
    front.session.look_around();
    assert_eq!(prizes(&front), 1);
}

#[test]
fn test_a_settlement_ends_the_move_that_enters_it() {
    let mut front = Front::new();
    let unit = front.place(front.us, (7, 4));
    front.go(unit, &[SEAT, (5, 4)]).unwrap();
    let there = front.world().units().get(unit).unwrap();
    assert_eq!((there.position(), there.movement_left()), (at(SEAT), 0));
    let told = front.told();
    let stop = "A rival's settlement stops the unit on its way.".to_string();
    assert!(told.contains(&stop), "{told:?}");

    // the preview says so, for the ground is explored
    let mut front = Front::new();
    let unit = front.place(front.us, (7, 4));
    let reach = reachable(front.world(), front.us, unit).unwrap();
    let tile = front.world().tile_index(at(SEAT)).unwrap();
    let position = reach.tiles.binary_search(&tile).expect("it is reached");
    assert_eq!(reach.costs[position], 4 * POINT, "all it has");
    assert!(
        !reach
            .parents
            .iter()
            .zip(&reach.tiles)
            .any(|(&parent, &to)| parent == tile && to != tile)
    );
}

#[test]
fn test_a_settlement_on_unexplored_ground_is_not_given_away() {
    let mut front = Front::new();
    let known = |front: &Front, to: NationId| {
        let (world, nation) = (front.world(), front.us);
        super::seats(&KnownTo { world, nation }, to)
    };
    let index = |front: &Front, tile| front.world().tile_index(at(tile)).unwrap();
    let (ours, theirs) = (index(&front, (15, 4)), index(&front, SEAT));
    let (us, them) = (front.us, front.them);

    assert_eq!(super::seats(&Truth(front.world()), us), [theirs].into());
    assert!(known(&front, us).is_empty(), "never explored");
    assert_eq!(known(&front, them), [ours].into(), "its own");

    front.place(us, (8, 4));
    assert_eq!(known(&front, us), [theirs].into());
}

#[test]
fn test_a_division_too_weak_to_hold_the_ground_takes_it_once_it_recovers() {
    let mut front = Front::new();
    let unit = front.place(front.us, (7, 4));
    front.suppress(unit, 6);
    front.go(unit, &[SEAT]).unwrap();
    assert_eq!(
        front.seat().owner(),
        front.them,
        "two companies are not enough"
    );
    assert_eq!(front.people(), 1_000);

    // three come back as its turn begins
    front.end_turn();
    assert_eq!(front.seat().owner(), front.us);
    assert_eq!(front.people(), 700);
}

#[test]
fn test_what_was_under_way_is_lost_and_what_stood_is_kept() {
    let taken_under = |aftermath| {
        let mut front = Front::under(Some(Always(Some(aftermath))));
        let (seat, them) = (front.seat, front.them);
        front.write(|world| {
            let settlement = world.settlement_mut(seat).unwrap();
            settlement.start_upgrade(5);
            settlement.start_raising(named(DIVISION), 5);
            for (tile, district) in [
                ((5, 4), District::laid_out(seat)),
                ((6, 3), District::order(seat, 5)),
            ] {
                let ground = world.tile_mut(at(tile)).unwrap().artificial_mut();
                ground.set_owner(Some(them));
                ground.set_district(Some(district));
            }
        });
        let stands = front.build(MINE, seat.into(), (5, 4), 1);
        let unfinished = front.build(MINE, seat.into(), (6, 5), 0);
        let unit = front.place(front.us, (7, 4));
        front.go(unit, &[SEAT]).unwrap();
        assert_eq!(front.seat().owner(), front.us);
        assert!(front.seat().works().is_none() && front.seat().raising().is_none());
        let districts = front.world().districts_of(seat);
        assert_eq!(districts.len(), 1, "the one laid out");
        assert!(front.world().buildings().get(unfinished).is_none());
        let building = front.world().buildings().get(stands);
        let left = building.map(|building| {
            assert_eq!(building.owner(), front.us);
            (building.level(), building.works().is_some())
        });
        (left, front.people())
    };
    assert_eq!(taken_under(HURT), (Some((1, false)), 700));
    let razed = Aftermath {
        leaving: 100,
        buildings: BuildingsFate::Razed,
    };
    assert_eq!(taken_under(razed), (None, 0));
}

#[test]
fn test_an_outpost_is_taken_as_it_stands() {
    let mut front = Front::new();
    let camp = front.build(CAMP, Seat::Alone, (10, 4), 1);
    let unit = front.place(front.us, (12, 4));
    front.session.drain_events();
    front.go(unit, &[(11, 4), (10, 4)]).unwrap();
    let taken = front.world().buildings().get(camp).unwrap();
    assert_eq!(taken.owner(), front.us);
    assert!(
        taken.level() == 1 && taken.works().is_some(),
        "its works too"
    );
    let tile = front.world().tile_index(at((10, 4))).unwrap();
    let events = front.session.drain_events();
    assert!(events.contains(&GameEvent::OutpostTaken {
        nation: front.us,
        from: front.them,
        building: camp,
        tile,
    }));
}

#[test]
fn test_a_scenario_may_refuse_with_its_reason_or_have_nothing_change_hands() {
    let mut front = Front::under(Some(Always(None)));
    let unit = front.place(front.us, (7, 4));
    front.go(unit, &[SEAT]).unwrap();
    assert_eq!(front.seat().owner(), front.them);
    let told = front.told();
    let why = "Seat 6 cannot be taken: 1000 people hold it.".to_string();
    assert!(told.contains(&why), "{told:?}");

    let mut front = Front::under(None);
    let unit = front.place(front.us, (7, 4));
    front.go(unit, &[SEAT, (5, 4)]).unwrap();
    assert_eq!(front.seat().owner(), front.them);
    let position = front.world().units().get(unit).unwrap().position();
    assert_eq!(position, at((5, 4)), "nor does it stop anyone");
}

#[test]
fn test_a_nation_that_loses_its_last_settlement_falls_and_the_last_one_wins() {
    let mut front = Front::new();
    let (us, them) = (front.us, front.them);
    let second = front.settle(them, (6, 7), 50);
    let camp = front.build(CAMP, Seat::Alone, (2, 1), 1);
    let theirs = front.place(them, (2, 4));
    let unit = front.place(us, (7, 4));

    // it has another one, which is its capital from now on
    front.go(unit, &[SEAT]).unwrap();
    assert_eq!(front.session.outcome(), None);
    let nation = |front: &Front| {
        let nation = front.world().nations().get(them).unwrap();
        (nation.has_fallen(), nation.capital())
    };
    assert_eq!(nation(&front), (false, Some(second)));
    front.end_turn();
    let turn = front.session.turn();
    front.session.drain_events();

    front.go(unit, &[(6, 5), (6, 6), (6, 7)]).unwrap();
    assert_eq!(nation(&front), (true, None));
    assert_eq!(front.session.outcome(), Some(Outcome { winner: us, turn }));
    assert!(front.world().units().get(theirs).is_none());
    assert!(front.world().buildings().get(camp).is_none());
    let ground = front.world().tile(at((2, 1))).unwrap().artificial();
    assert_eq!(ground.owner(), None, "nobody holds it any longer");
    let events = front.session.drain_events();
    let last = [
        GameEvent::NationFell {
            nation: them,
            by: us,
        },
        GameEvent::GameWon { nation: us },
    ];
    assert!(events.ends_with(&last), "{events:?}");

    // and that is that
    assert_eq!(front.go(unit, &[(6, 6)]), Err(CommandRejection::GameOver));
    assert_eq!(front.session.begin_turn(), Err(TurnRefusal::GameOver));
}

#[test]
fn test_the_game_goes_on_while_two_nations_stand() {
    let mut front = Front::among(Some(Always(Some(HURT))), &["last"]);
    let (us, them, last) = (front.us, front.them, NationId::from_index(2));
    let there = front.settle(last, (11, 7), 100);
    let unit = front.place(us, (7, 4));
    front.go(unit, &[SEAT]).unwrap();
    let events = front.session.drain_events();
    assert!(events.contains(&GameEvent::NationFell {
        nation: them,
        by: us
    }));
    assert_eq!(front.session.outcome(), None);

    // one that fell orders nothing, and plays no more
    let of_theirs = GameCommand::Trade {
        lots: Default::default(),
    };
    let refused = front.write(|world| {
        crate::game::commands::apply(&of_theirs, them, world, &mut Default::default())
    });
    assert_eq!(refused, Err(CommandRejection::Fallen));
    front.play(them, &[]);
    front.end_turn();
    let events = front.session.drain_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::ControllerLog { .. }))
    );

    let unit = front.place(us, (11, 6));
    front.go(unit, &[(11, 7)]).unwrap();
    assert_eq!(front.world().settlements().get(there).unwrap().owner(), us);
    assert!(front.world().nations().get(last).unwrap().has_fallen());
    let turn = front.session.turn();
    assert_eq!(front.session.outcome(), Some(Outcome { winner: us, turn }));
}

/// One that says it plans, and gives the same orders whatever it sees.
#[derive(Debug)]
struct Stubborn(Vec<GameCommand>);

impl NationController for Stubborn {
    fn name(&self) -> &str {
        "stubborn"
    }

    fn plan(&mut self, _view: &NationView<'_>, _budget: StepBudget) -> Vec<GameCommand> {
        self.0.clone()
    }

    fn take_log(&mut self) -> Vec<String> {
        vec!["planning".to_string()]
    }
}

#[test]
fn test_a_rival_wins_during_its_own_turn_which_ends_like_any_other() {
    let mut front = Front::new();
    let (us, them) = (front.us, front.them);
    let ours = front.place(us, (15, 1));
    let unit = front.place(them, (14, 4));
    let step = |tile| GameCommand::MoveUnit {
        unit,
        path: vec![at(tile)],
    };
    front.play(them, &[step((15, 4)), step((14, 4))]);
    let turn = front.session.turn();
    front.end_turn();

    assert_eq!(front.session.turn(), turn + 1);
    let outcome = Outcome { winner: them, turn };
    assert_eq!(front.session.outcome(), Some(outcome), "the turn it won on");
    assert!(front.world().units().get(ours).is_none());
    let events = front.session.drain_events();
    let refused = |event: &GameEvent| matches!(event, GameEvent::CommandRejected { .. });
    assert!(!events.iter().any(refused), "{events:?}");
    assert_eq!(front.session.begin_turn(), Err(TurnRefusal::GameOver));
}

#[test]
fn test_a_nation_alone_from_the_start_has_won_nothing() {
    let shape = RectangularHexMapShape::new(4, 4);
    let mut world = World::new(shape, HexMap::from_tiles(HexMapStorage::new()));
    let nation = |name: &str| Nation::new(named(name), name.to_string());
    let alone = world.register_nation(nation("alone"));
    assert_eq!(world.outcome(), None);
    // nor has one of two that never had a settlement to lose
    world.register_nation(nation("other"));
    assert_eq!(world.outcome(), None);
    assert!(!world.nations().get(alone).unwrap().has_fallen());
}

#[test]
fn test_a_division_learns_from_what_it_takes() {
    let mut front = Front::new();
    let camp = front.build(CAMP, Seat::Alone, (10, 4), 2);
    let unit = front.place(front.us, (11, 4));
    let stage = front.seat().stage();
    // the settlement is in sight from there
    front.go(unit, &[(10, 4)]).unwrap();
    let taken = front.world().buildings().get(camp).unwrap();
    assert_eq!(taken.owner(), front.us);
    let outpost = Deed::TookOutpost {
        template: named(CAMP),
        level: 2,
    };
    let found = Deed::Found(Find::Settlement);
    assert_eq!(front.witness.deeds(), [(0, found), (1, outpost)]);

    let unit = front.place(front.us, (7, 4));
    front.go(unit, &[SEAT]).unwrap();
    assert_eq!(front.seat().owner(), front.us);
    let settlement = Deed::TookSettlement {
        stage,
        capital: true,
    };
    assert_eq!(front.witness.deeds(), [(0, settlement)], "as it was theirs");
    let units = front.world().units();
    assert_eq!(units.get(unit).map(Unit::experience), Some(1));
}

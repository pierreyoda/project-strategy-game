use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        state::World,
    },
    hex_map::{HexMap, HexMapStorage, shape::RectangularHexMapShape},
    simulation::{
        buildings::{Building, Seat},
        conquest::{PrizeOf, PrizeRefusal, prizes_of},
        ids::{BuildingId, NationId, SettlementId, UnitId},
        incidents::consequences::Consequence,
        military::damage_unit,
        outposts,
        raiders::{
            LairLevel, RaiderRules,
            lairs::{self, lairs_of},
            raids::{Bearing, Leave, leave_of, marks_for, raids_on},
        },
        resources::Resource,
        strength::Damage,
    },
};

use super::{BAND, DIVISION, FORT, Land, TRUCKS, at, named, rules};

const OURS: (i16, i16) = (4, 4);

/// `rules`, the camps having these units stay.
fn with_guards(guards: &[&str]) -> RaiderRules {
    let mut rules = rules();
    let bandits = rules.sides.get_mut(&named("bandits")).unwrap();
    for level in &mut bandits.levels {
        level.guards = guards.iter().map(|guard| named(guard)).collect();
    }
    rules
}

impl Land {
    /// One whose camp has gathered this much.
    fn with_strength(rules: RaiderRules, strength: u32) -> Self {
        let mut land = Self::under(rules);
        let camp = land.camp;
        land.write(|world| {
            let camp = world.building_mut(camp).unwrap();
            camp.lair_mut().unwrap().take_in(&[].into(), strength);
        });
        land
    }

    pub(super) fn raid(
        &mut self,
        target: (i16, i16),
        with: &[&str],
    ) -> Result<(), CommandRejection> {
        let order = GameCommand::Raid {
            lair: self.camp,
            target: at(target),
            with: with.iter().map(|raider| named(raider)).collect(),
        };
        self.order(self.bandits, &order)
    }

    fn refused(&mut self, target: (i16, i16), with: &[&str]) -> &'static str {
        match self.raid(target, with) {
            Err(CommandRejection::RaidRefused(reason)) => reason,
            other => panic!("{other:?}"),
        }
    }

    /// Those of the camp that are on its raid.
    fn raiding(&self) -> Vec<UnitId> {
        let raiders = lairs::raiders_of(self.world(), self.camp);
        let raiding = raiders.filter(|(_, unit)| unit.is_raiding());
        raiding.map(|(id, _)| id).collect()
    }

    /// Put a unit somewhere else, whatever the way.
    fn carry(&mut self, unit: UnitId, tile: (i16, i16)) -> UnitId {
        let unit = self.write(|world| {
            let mut unit = world.remove_unit(unit).expect("it stands");
            unit.set_position(at(tile));
            unit
        });
        self.put(unit)
    }

    /// Have a raid of these set out for a city of ours, and its first raider stand at its gates.
    fn at_the_gates(&mut self, with: &[&str]) -> UnitId {
        self.raid(OURS, with).unwrap();
        for _ in 0..3 {
            self.end_turn();
        }
        let first = self.raiding()[0];
        self.carry(first, (5, 4))
    }

    fn told_of(&mut self) -> Vec<GameEvent> {
        let mut events = std::mem::take(&mut self.told);
        events.extend(self.session.drain_events());
        events.retain(|event| {
            matches!(
                event,
                GameEvent::RaidGathering { .. }
                    | GameEvent::RaidOver { .. }
                    | GameEvent::SettlementSacked { .. }
                    | GameEvent::OutpostRazed { .. }
            )
        });
        events
    }

    fn people_of(&self, seat: SettlementId) -> u32 {
        let seat = self.world().settlements().get(seat).unwrap();
        self.world().population_of(seat)
    }

    /// Put a building up, at work.
    fn build(&mut self, owner: NationId, seat: impl Into<Seat>, tile: (i16, i16)) -> BuildingId {
        let seat = seat.into();
        self.write(|world| {
            let mut building = Building::order(named(FORT), owner, seat, at(tile), 1);
            building.advance_works();
            let id = world.insert_building(building);
            if seat == Seat::Alone {
                outposts::settle_in(world, id);
            }
            id
        })
    }
}

#[test]
fn test_what_a_lair_cannot_raid() {
    let mut land = Land::with_strength(rules(), 300);
    assert_eq!(land.refused(OURS, &[]), "nobody goes");
    assert!(land.refused(OURS, &[BAND; 4]).contains("crowd"));
    // trucks come at the second level
    assert!(land.refused(OURS, &[TRUCKS]).contains("does not raise"));
    assert!(land.refused(OURS, &[DIVISION]).contains("does not raise"));
    assert!(land.refused((9, 4), &[BAND]).contains("nothing to raid"));
    assert!(land.refused((14, 1), &[BAND]).contains("nothing to raid"));
    assert_eq!(land.lair(land.camp).strength(), 300, "for nothing");

    let order = GameCommand::Raid {
        lair: land.camp,
        target: at(OURS),
        with: vec![named(BAND)],
    };
    for (nation, reason) in [
        (land.us, "only raiders do"),
        (land.aliens, "it comes from no lair of theirs"),
    ] {
        let refused = land.order(nation, &order);
        assert_eq!(refused, Err(CommandRejection::RaidRefused(reason)));
    }

    land.raid(OURS, &[BAND, BAND]).unwrap();
    assert_eq!(land.lair(land.camp).strength(), 100);
    assert!(land.refused((25, 4), &[BAND]).contains("under way"));
    // another lair: ours have one on their hands already, and it has gathered nothing
    let other = land.found(land.bandits, (20, 7), 1);
    land.camp = other;
    assert!(land.refused((25, 4), &[BAND]).contains("strong enough"));
    land.write(|world| {
        let camp = world.building_mut(other).unwrap();
        camp.lair_mut().unwrap().take_in(&[].into(), 300);
    });
    assert!(land.refused(OURS, &[BAND]).contains("enough to deal with"));
    land.raid((25, 4), &[BAND]).unwrap();
}

#[test]
fn test_a_raid_gathers_by_its_lair_before_it_sets_out_and_is_announced() {
    let mut land = Land::with_strength(rules(), 300);
    land.raid(OURS, &[BAND; 3]).unwrap();
    let target = land.world().tile_index(at(OURS)).unwrap();
    assert_eq!(
        land.told_of(),
        [GameEvent::RaidGathering {
            nation: land.us,
            from: land.bandits,
            target,
            side: Bearing::East,
            turns: 3,
        }]
    );
    let on_us = |land: &Land| raids_on(land.world(), land.us).map(|(id, _)| id).next();
    assert_eq!(on_us(&land), Some(land.camp));
    assert_eq!(raids_on(land.world(), land.them).count(), 0);

    for turn in 1..=3 {
        land.end_turn();
        let raiding = land.raiding();
        assert_eq!(raiding.len(), turn, "one more each turn");
        let free = turn == 3;
        for raider in raiding {
            let unit = land.unit(raider);
            let here = land.world().shape().distance(unit.position(), at((14, 1)));
            assert!(here <= 2);
            let leave = leave_of(land.world(), unit);
            assert_eq!(leave, if free { Leave::Free } else { Leave::Home });
        }
        // as far as one goes in a turn
        let raider = land.raiding()[0];
        let raider = land.carry(raider, (14, 3));
        let strays = land.go(raider, &[(14, 4)]);
        assert_eq!(strays.is_ok(), free, "{strays:?}");
    }
}

#[test]
fn test_a_guard_stopped_on_its_way_around_comes_back() {
    let mut land = Land::new();
    let guard = land.place_from(land.camp, BAND, (14, 3));
    // it would end where it may be, had nobody stood in its way
    land.place(DIVISION, land.us, (14, 5));
    land.go(guard, &[(14, 4), (13, 3)]).unwrap();
    assert_eq!(land.unit(guard).position(), at((14, 4)));
    assert_eq!(leave_of(land.world(), land.unit(guard)), Leave::Back);
}

#[test]
fn test_guards_hold_the_ground_around_their_lair_and_fight_there() {
    let mut land = Land::new();
    let guard = land.place_from(land.camp, BAND, (14, 2));
    land.go(guard, &[(14, 3)]).unwrap();
    let strays = land.go(guard, &[(14, 4)]);
    let refused = CommandRejection::RaidRefused("it only leaves its lair on a raid");
    assert_eq!(strays, Err(refused));
    let target = land.place(DIVISION, land.us, (14, 4));
    let attack = GameCommand::AttackUnit {
        unit: guard,
        target,
    };
    land.order(land.bandits, &attack).unwrap();

    // away for whatever reason, it is on its way back and does no harm
    let guard = land.carry(guard, (13, 4));
    assert_eq!(leave_of(land.world(), land.unit(guard)), Leave::Back);
    let attack = GameCommand::AttackUnit {
        unit: guard,
        target,
    };
    let refused = land.order(land.bandits, &attack);
    let back = CommandRejection::RaidRefused("it is on its way back");
    assert_eq!(refused, Err(back));
    let guard = land.carry(guard, (5, 4));
    land.go(guard, &[(4, 4)]).unwrap();
    assert!(
        land.told_of().is_empty(),
        "it goes through a city as if it were not there"
    );
}

#[test]
fn test_a_city_entered_is_sacked_once_and_left() {
    let mut land = Land::with_strength(rules(), 300);
    let (us, seat) = (land.us, land.seats[0]);
    let others: Vec<BuildingId> = [(3, 4), (4, 3)]
        .map(|tile| land.build(us, seat, tile))
        .into();
    land.write(|world| world.set_population(seat, 1_000));
    let raider = land.at_the_gates(&[BAND, BAND]);
    land.told_of();
    let credits = land.credits_of(us);
    let strength = land.lair(land.camp).strength();

    let prizes = prizes_of(land.world(), land.bandits, raider);
    assert!(matches!(&prizes[..], [prize] if prize.terms.is_ok()));
    land.go(raider, &[OURS]).unwrap();
    let sacked = land.told_of();
    let [
        GameEvent::SettlementSacked {
            nation,
            from,
            settlement,
            stolen,
            left: 150,
            razed,
            ..
        },
    ] = &sacked[..]
    else {
        panic!("{sacked:?}");
    };
    assert_eq!((*nation, *from, *settlement), (us, land.bandits, seat));
    assert_eq!(stolen, &[(Resource::Credits, credits / 4)].into());
    assert_eq!(razed, &[named(FORT)]);
    let standing = others
        .iter()
        .filter(|&&id| land.world().buildings().get(id).is_some());
    assert_eq!(standing.count(), 1);
    assert_eq!(land.credits_of(us), credits - credits / 4);
    assert_eq!(land.people_of(seat), 850);
    let owner = land.world().settlements().get(seat).unwrap().owner();
    assert_eq!(owner, us, "they have no use for it");

    // the lair is the better for it, and the raid is over
    let lair = land.lair(land.camp);
    assert_eq!(lair.strength(), strength + 40);
    assert_eq!(lair.loot(), stolen);
    assert!(lair.raid().is_none() && land.raiding().is_empty());

    // nobody sacks it again for five turns
    let other = land.place(BAND, land.bandits, (3, 4));
    land.carry(raider, (7, 4));
    let prizes = prizes_of(land.world(), land.bandits, other);
    assert!(matches!(
        &prizes[..],
        [prize] if matches!(&prize.terms, Err(PrizeRefusal::Rules(reason)) if reason.contains("short while"))
    ));
    land.go(other, &[OURS]).unwrap();
    assert!(land.told_of().is_empty());
    assert!(land.refused(OURS, &[BAND]).contains("left there to take"));
    land.carry(other, (7, 7));
    for _ in 0..5 {
        land.end_turn();
    }
    let other = land.place(BAND, land.bandits, (3, 4));
    land.go(other, &[OURS]).unwrap();
    assert_eq!(land.told_of().len(), 1);
}

#[test]
fn test_a_sack_empties_no_city() {
    let mut land = Land::new();
    let seat = land.seats[0];
    for people in [0, 1, 3] {
        land.write(|world| world.set_population(seat, people));
        let band = land.place(BAND, land.bandits, (5, 4));
        land.go(band, &[OURS]).unwrap();
        assert!(land.people_of(seat) >= people.min(1));
        land.write(|world| world.remove_unit(band));
        for _ in 0..5 {
            land.end_turn();
        }
    }
}

#[test]
fn test_a_sack_the_scenario_gets_wrong_costs_nothing_and_is_told() {
    let mut land = Land::misruled("no such city");
    let before = land.credits_of(land.us);
    let band = land.place(BAND, land.bandits, (5, 4));
    land.go(band, &[OURS]).unwrap();
    assert_eq!(land.credits_of(land.us), before);
    assert!(land.told.contains(&GameEvent::ControllerLog {
        nation: land.bandits,
        controller: "raiders".to_string(),
        message: "no such city".to_string(),
    }));
}

#[test]
fn test_what_clears_a_lair_gets_back_what_was_taken_there() {
    let mut land = Land::with_strength(rules(), 300);
    let raider = land.at_the_gates(&[BAND]);
    land.go(raider, &[OURS]).unwrap();
    let stolen = land.lair(land.camp).loot()[&Resource::Credits];
    assert!(stolen > 0);
    land.told.clear();
    let before = land.credits_of(land.us);
    let unit = land.place(DIVISION, land.us, (14, 2));
    land.go(unit, &[(14, 1)]).unwrap();
    assert_eq!(land.credits_of(land.us), before + stolen);
    let cleared = land.told.iter().find_map(|event| match event {
        GameEvent::LairCleared { came, .. } => Some(came.clone()),
        _ => None,
    });
    assert_eq!(
        cleared,
        Some(vec![Consequence::gain(Resource::Credits, stolen)])
    );
    assert!(land.world().units().get(raider).is_none());
}

#[test]
fn test_an_outpost_entered_is_razed_with_what_needs_it() {
    let mut land = Land::with_strength(rules(), 300);
    let us = land.us;
    let fort = land.build(us, Seat::Alone, (8, 4));
    let annex = land.build(us, Seat::Beside(fort), (8, 5));
    let city = land.build(us, land.seats[0], (4, 3));
    land.raid((8, 4), &[BAND]).unwrap();
    for _ in 0..3 {
        land.end_turn();
    }
    land.told_of();
    let raider = land.raiding()[0];
    let raider = land.carry(raider, (9, 4));
    land.go(raider, &[(8, 4)]).unwrap();
    let tile = land.world().tile_index(at((8, 4))).unwrap();
    assert_eq!(
        land.told_of(),
        [GameEvent::OutpostRazed {
            nation: us,
            from: land.bandits,
            building: fort,
            tile,
        }]
    );
    let buildings = land.world().buildings();
    assert!(buildings.get(fort).is_none() && buildings.get(annex).is_none());
    assert!(buildings.get(city).is_some());
    let ground = land.world().tile(at((8, 4))).unwrap().artificial();
    assert_eq!(ground.owner(), None);
    assert!(land.lair(land.camp).raid().is_none(), "what it was after");
}

#[test]
fn test_an_outpost_on_the_way_does_not_end_a_raid() {
    let mut land = Land::with_strength(rules(), 300);
    let fort = land.build(land.us, Seat::Alone, (8, 4));
    let raider = land.at_the_gates(&[BAND]);
    let raider = land.carry(raider, (9, 4));
    land.go(raider, &[(8, 4)]).unwrap();
    assert!(land.world().buildings().get(fort).is_none());
    assert!(land.lair(land.camp).raid().is_some());
    assert_eq!(leave_of(land.world(), land.unit(raider)), Leave::Free);
}

#[test]
fn test_a_raid_is_over_once_beaten_back_home_or_too_late() {
    let over = |land: &mut Land| {
        let told = land.told_of();
        told.into_iter().find_map(|event| match event {
            GameEvent::RaidOver { beaten, .. } => Some(beaten),
            _ => None,
        })
    };
    // beaten
    let mut land = Land::with_strength(rules(), 300);
    let raider = land.at_the_gates(&[BAND]);
    land.write(|world| world.remove_unit(raider));
    land.end_turn();
    assert_eq!(over(&mut land), Some(true));
    assert!(land.lair(land.camp).raid().is_none());

    // still out, and late in the end
    let mut land = Land::with_strength(rules(), 300);
    land.at_the_gates(&[BAND]);
    for _ in 0..5 {
        land.end_turn();
        assert_eq!(over(&mut land), None);
    }
    land.end_turn();
    assert_eq!(over(&mut land), Some(false));
    assert!(land.raiding().is_empty());

    // turned back
    let mut land = Land::with_strength(rules(), 300);
    let raider = land.at_the_gates(&[BAND]);
    land.end_turn();
    assert_eq!(over(&mut land), None);
    land.carry(raider, (14, 2));
    land.end_turn();
    assert_eq!(over(&mut land), Some(false));

    // not on its way yet, which is not being back
    let mut land = Land::with_strength(rules(), 300);
    land.raid((4, 4), &[BAND]).unwrap();
    for _ in 0..5 {
        land.end_turn();
        assert_eq!(over(&mut land), None);
    }
    assert_eq!(land.raiding().len(), 1);
}

#[test]
fn test_a_nation_has_a_respite_once_a_raid_is_over() {
    let mut rules = rules();
    rules.respite = 4;
    let mut land = Land::with_strength(rules, 300);
    let raider = land.at_the_gates(&[BAND]);
    land.write(|world| world.remove_unit(raider));
    for _ in 0..4 {
        land.end_turn();
        assert_eq!(land.refused(OURS, &[BAND]), "they have enough to deal with");
    }
    assert!(land.raid((25, 4), &[BAND]).is_ok(), "the others have none");

    // nor does clearing the lair it came from change that
    let mut land = Land::with_strength(land.world().raider_rules().unwrap().clone(), 300);
    land.at_the_gates(&[BAND]);
    let (camp, us) = (land.camp, land.us);
    let other = land.found(land.bandits, (20, 4), 1);
    let division = land.place(BAND, us, (13, 1));
    land.go(division, &[(14, 1)]).unwrap();
    assert!(land.world().buildings().get(camp).is_none());
    land.camp = other;
    land.write(|world| {
        let lair = world.building_mut(other).unwrap();
        lair.lair_mut().unwrap().take_in(&[].into(), 300);
    });
    assert_eq!(land.refused(OURS, &[BAND]), "they have enough to deal with");
}

#[test]
fn test_a_raid_on_what_is_gone_is_over() {
    let mut land = Land::with_strength(rules(), 300);
    let nest = land.found(land.aliens, (20, 1), 1);
    land.raid((20, 1), &[BAND]).unwrap();
    for _ in 0..3 {
        land.end_turn();
    }
    let raider = land.raiding()[0];
    land.carry(raider, (17, 2));
    land.write(|world| world.remove_building(nest));
    land.end_turn();
    assert!(land.lair(land.camp).raid().is_none());
    assert!(!land.unit(raider).is_raiding(), "it goes back");
}

#[test]
fn test_those_who_are_back_rest_or_give_their_strength_back() {
    let mut land = Land::with_strength(with_guards(&[BAND]), 190);
    let (guard, _) = lairs::raiders_of(land.world(), land.camp).next().unwrap();
    let back = land.place_from(land.camp, BAND, (14, 3));
    let away = land.place_from(land.camp, BAND, (20, 4));
    for unit in [guard, back] {
        let damage = Damage {
            lost: 2,
            suppressed: 0,
        };
        land.write(|world| damage_unit(world, unit, damage, &mut Default::default()));
    }
    land.end_turn();
    // half of a band gives half its price, a company of a guard takes a quarter
    assert_eq!(land.lair(land.camp).strength(), 190 + 10 + 50 - 25);
    assert_eq!(land.unit(guard).strength().lost(), 1);
    assert!(land.world().units().get(back).is_none());
    assert!(land.world().units().get(away).is_some());
}

#[test]
fn test_raiders_raid_the_lairs_of_others() {
    let mut land = Land::with_strength(rules(), 300);
    let nest = land.found(land.aliens, (19, 4), 1);
    land.raid((19, 4), &[BAND]).unwrap();
    let on = raids_on(land.world(), land.aliens).count();
    assert_eq!(on, 1);
    for _ in 0..3 {
        land.end_turn();
    }
    let raider = land.raiding()[0];
    let raider = land.carry(raider, (18, 4));
    land.go(raider, &[(19, 4)]).unwrap();
    assert!(land.world().buildings().get(nest).is_none());
    assert_eq!(lairs_of(land.world(), land.aliens).count(), 0);
}

#[test]
fn test_where_something_comes_from() {
    let shape = RectangularHexMapShape::new(40, 30);
    let world = World::new(shape, HexMap::from_tiles(HexMapStorage::new()));
    let side = |from, to| Bearing::between(&world, at(from), at(to)).map(Bearing::name);
    let center = (20, 15);
    for (to, expected) in [
        ((20, 15), None),
        ((28, 15), Some("east")),
        ((12, 16), Some("west")),
        ((20, 5), Some("north")),
        ((20, 25), Some("south")),
        ((26, 9), Some("north-east")),
        ((26, 21), Some("south-east")),
        ((14, 9), Some("north-west")),
        ((14, 21), Some("south-west")),
    ] {
        assert_eq!(side(center, to), expected, "{to:?}");
    }
    // the shortest way round the map
    assert_eq!(side((38, 15), (2, 15)), Some("east"));
    assert_eq!(side((2, 15), (38, 15)), Some("west"));
}

#[test]
fn test_spies_tell_all_there_is_to_raid() {
    let mut land = Land::with_strength(rules(), 300);
    let (us, seat) = (land.us, land.seats[0]);
    land.build(us, seat, (3, 4));
    land.build(us, seat, (4, 3));
    let fort = land.build(us, Seat::Alone, (8, 4));
    let nest = land.found(land.aliens, (19, 4), 1);
    land.write(|world| world.set_population(seat, 700));
    let guard = land.place(DIVISION, us, (5, 5));
    land.place(DIVISION, us, (7, 7));
    land.place(DIVISION, land.them, (5, 3));

    let marks = marks_for(land.world(), land.bandits);
    let of: Vec<PrizeOf> = marks.iter().map(|mark| mark.of).collect();
    assert_eq!(
        of,
        [
            PrizeOf::Settlement(seat),
            PrizeOf::Settlement(land.seats[1]),
            PrizeOf::Outpost(fort),
            PrizeOf::Lair(nest),
        ]
    );
    let town = &marks[0];
    assert_eq!((town.owner, town.people, town.industry), (us, 700, 2));
    assert_eq!(town.riches, land.credits_of(us));
    let guards: Vec<UnitId> = town.guards.iter().map(|(id, _)| *id).collect();
    assert_eq!(guards, [guard], "it alone is theirs and near");
    assert!(marks.iter().all(|mark| mark.open));

    // ours have one on their hands, the others none
    land.raid(OURS, &[BAND]).unwrap();
    let open = |mark: &crate::simulation::raiders::raids::Mark<'_>| mark.open;
    let marks = marks_for(land.world(), land.bandits);
    let open: Vec<bool> = marks.iter().map(open).collect();
    assert_eq!(open, [false, true, false, true]);
}

#[test]
fn test_rules_that_make_no_sense_are_refused() {
    let land = Land::new();
    let checked = |change: fn(&mut RaiderRules)| {
        let mut rules = rules();
        change(&mut rules);
        rules.check(land.world())
    };
    assert_eq!(checked(|_| {}), Ok(()));
    let wrong: [fn(&mut RaiderRules); 4] = [
        |rules| rules.gathers = 0,
        |rules| rules.sides.get_mut(&named("bandits")).unwrap().lair = named("hut"),
        |rules| {
            let levels = &mut rules.sides.get_mut(&named("bandits")).unwrap().levels;
            levels[0].guards = vec![named(DIVISION)];
        },
        |rules| {
            let levels = &mut rules.sides.get_mut(&named("bandits")).unwrap().levels;
            levels.push(LairLevel::default());
        },
    ];
    for (index, change) in wrong.into_iter().enumerate() {
        assert!(checked(change).is_err(), "{index}");
    }
}

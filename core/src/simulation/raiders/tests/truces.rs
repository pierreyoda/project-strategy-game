use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::{EventBuffer, GameEvent},
        rng::{GameRng, RngPurpose},
    },
    simulation::{
        buildings::{Building, Seat},
        combat::AttackRefusal,
        conquest::{PrizeRefusal, prizes_of},
        ids::{BuildingId, NationId},
        incidents::consequences::{Consequence, carry_out, check, foresee},
        raiders::{raids::marks_for, truces},
        storage::Storage,
    },
};

use super::{BAND, DIVISION, FORT, Land, at, named, rules};

const OURS: (i16, i16) = (4, 4);
const THEIRS: (i16, i16) = (25, 4);

fn truce(raiders: &str, turns: u16, strength: u32) -> Vec<Consequence> {
    vec![Consequence::Truce {
        raiders: named(raiders),
        turns,
        strength,
    }]
}

impl Land {
    /// One whose camp has the strength for some raids.
    fn strong() -> Self {
        let mut land = Self::under(rules());
        let camp = land.camp;
        land.write(|world| {
            let camp = world.building_mut(camp).unwrap();
            camp.lair_mut().unwrap().take_in(&[].into(), 300);
        });
        land
    }

    /// Have our nation pay the bandits. Returns what that had happen.
    fn pay(&mut self, turns: u16, strength: u32) -> Vec<GameEvent> {
        let us = self.us;
        let paid = truce("bandits", turns, strength);
        check(self.world(), us, &paid).unwrap();
        let foreseen = foresee(self.world(), us, &Storage::new(), &paid);
        assert_eq!(foreseen, paid);
        let mut events = EventBuffer::new();
        let mut rng = GameRng::new(1, RngPurpose::Economy);
        self.write(|world| carry_out(world, us, "Ransom", &foreseen, &mut rng, &mut events));
        events.drain().into_iter().collect()
    }

    /// For how many turns still the bandits leave a nation alone.
    fn left(&self, nation: NationId) -> Option<u32> {
        truces::left(self.world(), self.bandits, nation)
    }

    fn outpost(&mut self, owner: NationId, tile: (i16, i16)) -> BuildingId {
        self.write(|world| {
            let mut fort = Building::order(named(FORT), owner, Seat::Alone, at(tile), 1);
            fort.advance_works();
            world.insert_building(fort)
        })
    }
}

#[test]
fn test_raiders_that_are_paid_call_their_raid_off_and_order_none_for_a_while() {
    let mut land = Land::strong();
    let (us, them) = (land.us, land.them);
    land.raid(OURS, &[BAND]).unwrap();
    let strength = land.lair(land.camp).strength();
    assert_eq!(
        land.pay(3, 55),
        [GameEvent::RaidOver {
            nation: us,
            from: land.bandits,
            beaten: false,
        }]
    );
    let lair = land.lair(land.camp);
    assert!(lair.raid().is_none());
    assert_eq!(lair.strength(), strength + 55, "the better for it");
    assert_eq!([land.left(us), land.left(them)], [Some(3), None]);

    for left in [3, 2, 1] {
        assert_eq!(land.left(us), Some(left));
        let refused = land.raid(OURS, &[BAND]);
        let reason = "they were paid to leave them alone";
        assert_eq!(refused, Err(CommandRejection::RaidRefused(reason)));
        let open = marks_for(land.world(), land.bandits);
        let open = open.iter().filter(|mark| mark.open);
        let open: Vec<NationId> = open.map(|mark| mark.owner).collect();
        assert_eq!(open, [them], "the others paid nothing");
        land.end_turn();
    }
    assert_eq!(land.left(us), None);
    // the one called off counts for one that is over
    land.raid(OURS, &[BAND]).unwrap();
}

#[test]
fn test_a_truce_gets_longer_and_never_shorter() {
    let mut land = Land::strong();
    let us = land.us;
    land.pay(5, 0);
    land.pay(2, 0);
    assert_eq!(land.left(us), Some(5));
    land.pay(8, 0);
    assert_eq!(land.left(us), Some(8));
}

#[test]
fn test_without_a_raid_the_nearest_lair_gets_what_was_paid() {
    let mut land = Land::strong();
    let far = land.found(land.bandits, (30, 4), 1);
    let [near, far] = [land.camp, far].map(|lair| (lair, land.lair(lair).strength()));
    land.pay(5, 40);
    assert_eq!(land.lair(near.0).strength(), near.1 + 40);
    assert_eq!(land.lair(far.0).strength(), far.1);
}

#[test]
fn test_raiders_that_are_paid_do_no_harm_on_their_way_to_others() {
    let mut land = Land::strong();
    let (us, bandits) = (land.us, land.bandits);
    let fort = land.outpost(us, (8, 4));
    let division = land.place(DIVISION, us, (9, 6));
    land.pay(20, 0);
    land.raid(THEIRS, &[BAND]).unwrap();
    for _ in 0..3 {
        land.end_turn();
    }
    let raider = land.place_from(land.camp, BAND, (8, 5));
    land.write(|world| world.unit_mut(raider).unwrap().set_raiding(true));

    let attack = GameCommand::AttackUnit {
        unit: raider,
        target: division,
    };
    let refused = Err(CommandRejection::AttackRefused(AttackRefusal::PaidOff));
    assert_eq!(land.order(bandits, &attack), refused);
    land.go(raider, &[(8, 4)]).unwrap();
    assert!(land.world().buildings().get(fort).is_some(), "left alone");
    let raider = land.place_from(land.camp, BAND, (5, 4));
    land.write(|world| world.unit_mut(raider).unwrap().set_raiding(true));
    let prizes = prizes_of(land.world(), bandits, raider);
    assert!(matches!(
        &prizes[..],
        [prize] if matches!(&prize.terms, Err(PrizeRefusal::Rules(reason)) if reason.contains("paid"))
    ));
    land.go(raider, &[OURS]).unwrap();
    let sacked = |event: &GameEvent| matches!(event, GameEvent::SettlementSacked { .. });
    assert!(!land.told.iter().any(sacked));
}

#[test]
fn test_attacking_raiders_or_clearing_their_lair_ends_the_truce() {
    let told_so = |land: &Land| {
        let told = land.told.iter().any(|event| {
            matches!(
                event,
                GameEvent::Log { nation: Some(nation), message }
                    if *nation == land.us && message == "bandits take it as the end of the truce."
            )
        });
        (told, land.left(land.us))
    };

    let mut land = Land::strong();
    let division = land.place(DIVISION, land.us, (9, 6));
    let raider = land.place(BAND, land.bandits, (9, 5));
    land.pay(20, 0);
    let attack = GameCommand::AttackUnit {
        unit: division,
        target: raider,
    };
    land.order(land.us, &attack).unwrap();
    assert_eq!(told_so(&land), (true, None));

    let mut land = Land::strong();
    let division = land.place(DIVISION, land.us, (13, 1));
    land.pay(20, 0);
    assert_eq!(told_so(&land), (false, Some(20)));
    land.go(division, &[(14, 1)]).unwrap();
    assert_eq!(told_so(&land), (true, None));

    // those of others are others' business
    let mut land = Land::strong();
    let division = land.place(DIVISION, land.us, (9, 6));
    let alien = land.place(BAND, land.aliens, (9, 5));
    land.pay(20, 0);
    let attack = GameCommand::AttackUnit {
        unit: division,
        target: alien,
    };
    land.order(land.us, &attack).unwrap();
    assert_eq!(told_so(&land), (false, Some(20)));
}

#[test]
fn test_there_is_no_truce_with_whoever_is_no_raider() {
    let land = Land::new();
    for name in ["theirs", "pirates"] {
        let error = check(land.world(), land.us, &truce(name, 5, 0));
        let expected = format!("there are no raiders `{name}` in this game");
        assert_eq!(error, Err(expected));
    }
}

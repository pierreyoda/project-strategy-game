use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
    },
    hex_map::{coordinates::OffsetCoords, terrain::TerrainKind},
    simulation::{
        buildings::{Building, Seat},
        conquest::{PrizeOf, prizes_of},
        fog::TileVisibility,
        ids::BuildingId,
        incidents::consequences::Consequence,
        outposts,
        raiders::{
            Founding, LairLevel, RaiderRules, Reward,
            lairs::{self, lairs_by, lairs_of, prey_near},
        },
        resources::Resource,
    },
};

use super::{BAND, CAMP, DIVISION, FORT, Land, TRUCKS, at, named, rules};

/// `rules`, the levels of the bandits' camps being told.
fn with_camps(levels: [LairLevel; 2]) -> RaiderRules {
    let mut rules = rules();
    let bandits = rules.sides.get_mut(&named("bandits")).unwrap();
    bandits.levels = levels.to_vec();
    rules
}

fn keeping(keeps: u32) -> LairLevel {
    LairLevel {
        keeps,
        ..LairLevel::default()
    }
}

impl Land {
    /// The raiders of a lair, by what they are, in the order they came.
    fn raised(&self, lair: BuildingId) -> Vec<&str> {
        let raiders = lairs::raiders_of(self.world(), lair);
        raiders.map(|(_, unit)| unit.template().name()).collect()
    }

    /// Where the lairs of the bandits are, the oldest first.
    fn camps(&self) -> Vec<(i16, i16)> {
        let camps = lairs_of(self.world(), self.bandits);
        camps
            .map(|(_, camp)| OffsetCoords::from(camp.position()))
            .map(|offset| (offset.col(), offset.row()))
            .collect()
    }

    /// Have a fort of ours stand on a tile, and someone look around.
    fn fortify(&mut self, tile: (i16, i16)) {
        let us = self.us;
        self.write(|world| {
            let mut fort = Building::order(named(FORT), us, Seat::Alone, at(tile), 1);
            fort.advance_works();
            let fort = world.insert_building(fort);
            outposts::settle_in(world, fort);
        });
    }

    fn events_of_lairs(&mut self) -> Vec<GameEvent> {
        let events = self.session.drain_events().into_iter();
        let events = std::mem::take(&mut self.told).into_iter().chain(events);
        let of_lairs = events.filter(|event| {
            matches!(
                event,
                GameEvent::LairFounded { .. } | GameEvent::LairCleared { .. }
            )
        });
        of_lairs.collect()
    }
}

#[test]
fn test_a_lair_supplies_itself_and_holds_its_tile_alone() {
    let mut land = Land::new();
    let camp = land.building(land.camp);
    assert!(outposts::at_work(land.world(), camp).is_some());
    let owner = |tile| land.world().tile(at(tile)).unwrap().artificial().owner();
    assert_eq!(owner((14, 1)), Some(land.bandits));
    assert_eq!(owner((14, 2)), None);

    // whoever stands next to it does not cut it off
    land.place(DIVISION, land.us, (14, 2));
    land.end_turn();
    assert!(outposts::at_work(land.world(), land.building(land.camp)).is_some());
}

#[test]
fn test_raiders_know_the_land_and_see_what_is_near() {
    let land = Land::new();
    let fog = land.world().fog_of(land.bandits).unwrap();
    let seen = |tile| fog.visibility(land.world().tile_index(at(tile)).unwrap() as usize);
    assert_eq!(seen((4, 4)), TileVisibility::Fogged);
    let fog = land.world().fog_of(land.them).unwrap();
    let camp = land.world().tile_index(at((14, 1))).unwrap();
    assert_eq!(fog.visibility(camp as usize), TileVisibility::Unexplored);
}

#[test]
fn test_nobody_orders_a_lair() {
    let mut land = Land::new();
    land.place(DIVISION, land.us, (6, 4));
    land.end_turn();
    let order = GameCommand::BuildOutpost {
        template: named(CAMP),
        tile: at((6, 4)),
    };
    let refused = land.order(land.us, &order);
    assert!(matches!(
        refused,
        Err(CommandRejection::IllegalPlacement { reason }) if reason.contains("raiders")
    ));
}

#[test]
fn test_a_lair_gathers_strength_rises_and_stops_at_what_it_keeps() {
    let first = LairLevel {
        rises_after: Some(3),
        ..keeping(25)
    };
    let mut land = Land::under(with_camps([first, keeping(40)]));
    let mut told = Vec::new();
    for _ in 0..6 {
        land.end_turn();
        let camp = land.building(land.camp);
        told.push((camp.level(), land.lair(land.camp).strength()));
    }
    assert_eq!(told, [(1, 10), (1, 20), (2, 25), (2, 35), (2, 40), (2, 40)]);
}

#[test]
fn test_a_pace_that_fails_is_told_and_gathers_nothing() {
    let mut land = Land::misruled("no such figure");
    land.end_turn();
    assert_eq!(land.lair(land.camp).strength(), 0);
    let events = land.session.drain_events();
    assert!(events.contains(&GameEvent::ControllerLog {
        nation: land.bandits,
        controller: "raiders".to_string(),
        message: "no such figure".to_string(),
    }));
}

#[test]
fn test_a_lair_is_guarded_from_the_start_and_raises_who_it_lost() {
    let guarded = LairLevel {
        guards: vec![named(BAND), named(BAND)],
        rises_after: Some(25),
        ..keeping(300)
    };
    let better = LairLevel {
        guards: vec![named(BAND), named(TRUCKS)],
        ..keeping(300)
    };
    let mut land = Land::under(with_camps([guarded, better]));
    let played = |land: &mut Land, turns| {
        for _ in 0..turns {
            land.end_turn();
        }
        (
            land.raised(land.camp).len(),
            land.lair(land.camp).strength(),
        )
    };
    let away = |land: &Land| -> Vec<u32> {
        let raiders = lairs::raiders_of(land.world(), land.camp);
        let shape = land.world().shape();
        let away = raiders.map(|(_, unit)| shape.distance(unit.position(), at((14, 1))));
        away.collect()
    };
    // they came with it: on the camp itself, and then next to it
    assert_eq!(away(&land), [0, 1]);
    assert_eq!(played(&mut land, 2), (2, 20), "it has all it wants");

    // it takes its strength to have another, where there is nobody any more
    let (guard, _) = lairs::raiders_of(land.world(), land.camp).next().unwrap();
    land.write(|world| world.remove_unit(guard));
    assert_eq!(played(&mut land, 7), (1, 90));
    assert_eq!(played(&mut land, 1), (2, 0));
    let mut stand = away(&land);
    stand.sort();
    assert_eq!(stand, [0, 1]);

    // at the next level, it wants trucks besides one of them: the other's strength goes into it
    assert_eq!(played(&mut land, 14), (2, 140));
    assert_eq!(played(&mut land, 1), (2, 100));
    assert_eq!(land.raised(land.camp), [BAND, TRUCKS]);
}

#[test]
fn test_a_lair_is_guarded_by_those_it_cannot_send_yet() {
    let guarded = LairLevel {
        guards: vec![named(TRUCKS)],
        ..keeping(300)
    };
    let mut land = Land::under(with_camps([guarded.clone(), guarded]));
    assert_eq!(land.raised(land.camp), [TRUCKS]);
    // one founded later has its own just as well
    let other = land.found(land.bandits, (30, 4), 1);
    assert_eq!(land.raised(other), [TRUCKS]);
    for _ in 0..20 {
        land.end_turn();
    }
    let raid = GameCommand::Raid {
        lair: land.camp,
        target: at((4, 4)),
        with: vec![named(TRUCKS)],
    };
    let refused = land.order(land.bandits, &raid);
    assert!(matches!(refused, Err(CommandRejection::RaidRefused(_))));
}

#[test]
fn test_a_lair_lives_off_the_nearest_nation_still_there() {
    let mut land = Land::new();
    assert_eq!(prey_near(land.world(), at((14, 1))), Some(land.us));
    assert_eq!(prey_near(land.world(), at((16, 1))), Some(land.them));
    // the way round the map
    assert_eq!(prey_near(land.world(), at((38, 4))), Some(land.us));
    assert_eq!(lairs_by(land.world(), land.us), 1);

    let unit = land.place(DIVISION, land.us, (24, 4));
    land.go(unit, &[(25, 4)]).unwrap();
    assert_eq!(prey_near(land.world(), at((20, 4))), Some(land.us));
}

#[test]
fn test_what_enters_a_lair_destroys_it_with_all_its_raiders() {
    let found = Reward {
        goods: [(Resource::Credits, 200), (Resource::Metals, 30)].into(),
        research: 0,
    };
    let guarded = LairLevel {
        guards: vec![named(BAND)],
        reward: found,
        ..keeping(300)
    };
    let mut land = Land::under(with_camps([guarded, keeping(300)]));
    let guard = lairs::raiders_of(land.world(), land.camp).next().unwrap().0;
    land.write(|world| world.remove_unit(guard));
    // one of its own is out, and one that is not stands next to it
    land.place_from(land.camp, BAND, (30, 4));
    let other = land.place(BAND, land.bandits, (14, 0));
    let unit = land.place(DIVISION, land.us, (14, 3));
    // it has to have seen the camp
    land.end_turn();
    let tile = land.world().tile_index(at((14, 1))).unwrap();
    let prizes = prizes_of(land.world(), land.us, unit);
    assert!(
        prizes
            .iter()
            .any(|prize| prize.tile == tile && prize.of == PrizeOf::Lair(land.camp))
    );
    let before = land.credits_of(land.us);
    land.session.drain_events();

    let camp = land.camp;
    land.go(unit, &[(14, 2), (14, 1)]).unwrap();
    assert!(land.world().buildings().get(camp).is_none());
    assert!(land.raised(camp).is_empty(), "wherever they were");
    assert!(
        land.world().units().get(other).is_some(),
        "it was of no lair"
    );
    assert_eq!(land.credits_of(land.us), before + 200);
    let ground = land.world().tile(at((14, 1))).unwrap().artificial();
    assert_eq!((ground.owner(), ground.buildings().len()), (None, 0));
    assert_eq!(
        land.events_of_lairs(),
        [GameEvent::LairCleared {
            nation: land.us,
            from: land.bandits,
            building: camp,
            tile,
            level: 1,
            came: vec![
                Consequence::gain(Resource::Credits, 200),
                Consequence::gain(Resource::Metals, 30),
            ],
        }]
    );
}

#[test]
fn test_raiders_destroy_the_lairs_of_others_for_nothing() {
    let mut rules = with_camps([keeping(300), keeping(300)]);
    rules.sides.get_mut(&named("aliens")).unwrap().levels[0].reward = Reward {
        goods: [(Resource::Credits, 200)].into(),
        research: 0,
    };
    let mut land = Land::under(rules);
    let nest = land.found(land.aliens, (17, 4), 1);
    let band = land.place(BAND, land.bandits, (16, 4));
    let before = land.credits_of(land.bandits);
    land.go(band, &[(17, 4)]).unwrap();
    assert!(land.world().buildings().get(nest).is_none());
    assert_eq!(land.credits_of(land.bandits), before);
    assert!(land.world().buildings().get(land.camp).is_some());
}

#[test]
fn test_an_old_lair_founds_others_away_from_all_there_is() {
    let spreading = LairLevel {
        spreads: Some(Founding {
            after: 2,
            nearest: 3,
            farthest: 5,
        }),
        ..keeping(300)
    };
    let mut land = Land::under(with_camps([spreading, keeping(300)]));
    land.end_turn();
    assert_eq!(land.camps().len(), 1);
    land.end_turn();
    let camps = land.camps();
    assert_eq!(camps.len(), 2);
    let shape = land.world().shape();
    let away = |from, to| shape.distance(at(from), at(to));
    assert!((3..=5).contains(&away(camps[0], camps[1])));
    assert!(away(camps[1], (4, 4)) >= 4 && away(camps[1], (25, 4)) >= 4);
    let told = land.events_of_lairs();
    assert!(
        matches!(
            told[..],
            [GameEvent::LairFounded { from, side: Some(_), .. }] if from == land.bandits
        ),
        "{told:?}"
    );

    // no more than four by a nation, however long
    for _ in 0..40 {
        land.end_turn();
    }
    for nation in [land.us, land.them] {
        assert!(lairs_by(land.world(), nation) <= 4);
    }
    let camps = land.camps();
    for (index, &camp) in camps.iter().enumerate() {
        for &other in &camps[..index] {
            assert!(away(camp, other) >= 3, "{camp:?} and {other:?}");
        }
    }
}

#[test]
fn test_where_no_lair_is_founded() {
    // a strait of land, and the sea all around: (14, 1) to (19, 1), then a mountain on (16, 1)
    let strait = |mountain: bool| {
        move |col, row| match (col, row) {
            (16, 1) if mountain => TerrainKind::Mountains,
            (12..=19, 1) | (2..=6, 4) | (23..=27, 4) => TerrainKind::Flat,
            _ => TerrainKind::DeepWater,
        }
    };
    let spreading = || {
        let level = LairLevel {
            spreads: Some(Founding {
                after: 1,
                nearest: 3,
                farthest: 5,
            }),
            ..keeping(300)
        };
        with_camps([level, keeping(300)])
    };
    let camps = |mut land: Land| {
        land.end_turn();
        land.camps()
    };
    let new = camps(Land::on(spreading(), strait(false), &[]));
    assert!([(17, 1), (18, 1), (19, 1)].contains(&new[1]), "{new:?}");
    // past a mountain, which not everyone crosses
    assert_eq!(camps(Land::on(spreading(), strait(true), &[])).len(), 1);
    // on a deposit never, next to one rather
    for _ in 0..3 {
        let land = Land::on(spreading(), strait(false), &[(19, 1)]);
        assert_eq!(camps(land)[1..], [(18, 1)]);
    }
    // in sight, and then away from an outpost
    let mut land = Land::on(spreading(), strait(false), &[]);
    land.place(DIVISION, land.us, (19, 1));
    land.end_turn();
    land.end_turn();
    assert_eq!(land.camps().len(), 1);
    let mut land = Land::on(spreading(), strait(false), &[]);
    land.fortify((19, 1));
    assert_eq!(camps(land).len(), 1);
}

#[test]
fn test_a_side_comes_back_by_a_nation_left_alone() {
    let mut rules = with_camps([keeping(300), keeping(300)]);
    rules.sides.get_mut(&named("bandits")).unwrap().returns = Some(Founding {
        after: 3,
        nearest: 5,
        farthest: 8,
    });
    let mut land = Land::under(rules);
    let near = |land: &Land, nation| {
        let camps = lairs_of(land.world(), land.bandits);
        let near = camps.filter(|(_, camp)| prey_near(land.world(), camp.position()) == nation);
        near.count()
    };
    for _ in 0..2 {
        land.end_turn();
        assert_eq!(near(&land, Some(land.them)), 0);
    }
    land.end_turn();
    assert_eq!(near(&land, Some(land.them)), 1);
    assert_eq!(near(&land, Some(land.us)), 1, "it had one all along");
    let shape = land.world().shape();
    let new = land.camps()[1];
    assert!((5..=8).contains(&shape.distance(at(new), at((25, 4)))));
}

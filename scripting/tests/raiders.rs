//! Raiders, as scenarios define them and as scripts play them and hear of them.

mod common;

use asterra_core::{
    game::{
        ai::NationView,
        commands::GameCommand,
        events::GameEvent,
        journal::TurnChanges,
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
        ids::{BuildingId, EntityIndex, NationId, SimulationID, UnitId, WithSimulationID},
        incidents::{Waiting, consequences::Consequence},
        military::Unit,
        nations::Nation,
        raiders::{
            Founding, Gathering, Prey, RaiderPace, lairs,
            raids::{Sack, SackedSettlement},
        },
        resources::{Resource, ResourceDataStore},
        settlements::{Settlement, SettlementStage},
    },
};
use asterra_scripting::{
    Alert, AlertFigure, AlertLevel, AlertPlace, AlertRow, AlertSubject, Scenario, ScriptEngine,
    ScriptError, ScriptKind, ScriptSource,
};

use common::{default_alerts, default_raiders, default_scenario, with_modules};

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// A scenario with a camp of bandits, `define` and `hooks` aside.
fn scenario(define: &str, hooks: &str) -> ScriptSource {
    let source = format!(
        r#"
        scenario.define_unit_template(#{{ id: "band", movement: 3, sight: 2, companies: 4 }});
        {define}
        fn nation(slot) {{ #{{ definition: "us", name: "Us" }} }}
        fn starting_units(slot, view, rng) {{ [] }}
        {hooks}
        "#
    );
    ScriptSource::new("test", ScriptKind::Scenario, source)
}

const HOOKS: &str = r#"
    fn threat(lair) {
        if lair.level > 1 { throw "too big"; }
        if lair.turn > 90 { return "much"; }
        if lair.turn > 80 { return -1; }
        if lair.raiders == "bandits" { lair.riches / 100 + lair.settlements } else { lair.industry + lair.people / 10 }
    }
    fn sacked(settlement) {
        if settlement.capital { return #{ leaving: 120 }; }
        if settlement.stage == "foothold" { return #{}; }
        #{ stolen: #{ credits: 25 }, leaving: 15, razed: 1, strength: settlement.population / 10 }
    }
"#;

const RAIDERS: &str = r#"
    scenario.define_raiders(#{ clear_of: 6, apart: 5, most: 4, gathers: 3, lasts: 12, at_once: 1, respite: 10, spared: 15 });
"#;

fn camp(changed: &str, by: &str) -> String {
    let camp = r#"
        scenario.define_lair(#{
            raiders: "bandits", name: "Bandits", id: "camp",
            units: #{ band: #{ strength: 100 } },
            near: #{ nearest: 6, farthest: 10 }, midway: 2,
            returns: #{ after: 30, nearest: 6, farthest: 12 },
            levels: [
                #{ supply: 2, sight: 4, keeps: 300, sends: 3, guards: ["band"], rises_after: 40 },
                #{ keeps: 500, sends: 5, stops_rivals: true, shelters: 1, sprite: "hut",
                   spreads: #{ after: 20, nearest: 5, farthest: 7 },
                   reward: #{ goods: #{ credits: 200 }, research: 12 } }
            ]
        });
    "#;
    assert!(camp.contains(changed), "{changed}");
    camp.replace(changed, by)
}

fn failure(define: &str, hooks: &str) -> String {
    match ScriptEngine::load(&[scenario(define, hooks)]) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected a refusal, it went through: {define}"),
    }
}

#[test]
fn test_a_scenario_defines_raiders_and_their_lairs() {
    let define = RAIDERS.to_string() + camp("", "").as_str();
    let engine = ScriptEngine::load(&[scenario(&define, HOOKS)]).expect("nothing to refuse");
    let scenario = engine.scenario().unwrap();
    let (rules, _) = scenario.raiders().expect("it has some");
    assert_eq!((rules.clear_of, rules.apart, rules.most), (6, 5, 4));
    let raids = (rules.gathers, rules.lasts, rules.at_once);
    assert_eq!(raids, (3, 12, 1));
    assert_eq!((rules.respite, rules.spared), (10, 15));
    let side = &rules.sides[&named("bandits")];
    assert_eq!(side.lair, named("camp"));
    let founding = |after, nearest, farthest| {
        Some(Founding {
            after,
            nearest,
            farthest,
        })
    };
    assert_eq!(side.returns, founding(30, 6, 12));
    let near = side.near.map(|near| (near.nearest, near.farthest));
    assert_eq!((near, side.midway), (Some((6, 10)), Some(2)));
    let band = side.units[&named("band")];
    assert_eq!((band.strength, band.level), (100, 1));
    let [small, big] = &side.levels[..] else {
        panic!("two levels");
    };
    assert_eq!(
        (small.keeps, small.sends, small.rises_after),
        (300, 3, Some(40))
    );
    assert_eq!(small.guards, [named("band")]);
    assert_eq!((small.spreads, big.rises_after), (None, None));
    assert_eq!(big.spreads, founding(20, 5, 7));
    assert_eq!(big.reward.goods, [(Resource::Credits, 200)].into());
    assert_eq!(big.reward.research, 12);

    // what it is on the map
    let mut templates = scenario.building_templates();
    let camp = templates.next().expect("the camp");
    assert!(camp.is_outpost() && camp.max_level() == 2);
    let [small, big] = camp.levels() else {
        panic!("two levels");
    };
    let outpost = small.outpost.as_ref().unwrap();
    assert_eq!((outpost.supply, outpost.sight), (Some(2), 4));
    let outpost = big.outpost.as_ref().unwrap();
    assert!(outpost.stops_rivals && outpost.shelters == 1 && outpost.supply.is_none());
    assert_eq!((&small.sprite[..], &big.sprite[..]), ("camp_1", "hut"));

    let nations = scenario.raider_nations();
    let names: Vec<&str> = nations.iter().map(Nation::name).collect();
    assert_eq!(names, ["Bandits"]);
    assert!(nations.iter().all(Nation::is_raiders));
}

#[test]
fn test_a_scenario_without_raiders_has_none() {
    let engine = ScriptEngine::load(&[scenario("", "")]).expect("it needs nothing of them");
    let scenario = engine.scenario().unwrap();
    assert!(scenario.raiders().is_none() && scenario.raider_nations().is_empty());
}

#[test]
fn test_raiders_that_do_not_hold_together_are_refused() {
    let with = |changed: &str, by: &str| RAIDERS.to_string() + camp(changed, by).as_str();
    for (define, reason) in [
        (RAIDERS.to_string(), "no lair for them"),
        (camp("", ""), "defines no raiders"),
        (RAIDERS.repeat(2), "defined twice"),
        (
            with("", "") + camp("", "").as_str(),
            "`camp` is defined twice",
        ),
        (
            with("", "") + camp("\"camp\"", "\"den\"").as_str(),
            "two kinds of lairs",
        ),
        (with("[\"band\"]", "[\"gang\"]"), "guarded by `gang`"),
        (
            with("band: #{", "gang: #{"),
            "raise `gang`, which is no unit",
        ),
        // nor could it ever have another
        (with("strength: 100", "strength: 400"), "guarded by `band`"),
        (with("farthest: 12", "farthest: 3"), "nowhere to found"),
        (with("farthest: 10", "farthest: 5"), "to be at first"),
        (with("midway: 2", "midway: 3"), "ever of level 3"),
        (with("keeps: 300, ", ""), "`keeps`"),
        (with("sight: 4", "cost: 4"), "has no `cost`"),
        (
            RAIDERS.replace("gathers: 3", "gathers: 0") + camp("", "").as_str(),
            "gathers for a turn",
        ),
        (
            RAIDERS.replace("most: 4, ", "") + camp("", "").as_str(),
            "`most`",
        ),
    ] {
        let told = failure(&define, HOOKS);
        assert!(told.contains(reason), "{reason}: {told}");
    }
    let define = with("", "");
    for missing in ["threat(lair)", "sacked(settlement)"] {
        let hooks = HOOKS.replace(&format!("fn {missing}"), "fn other(it)");
        let told = failure(&define, &hooks);
        assert!(
            told.contains(&format!("does not declare `fn {missing}`")),
            "{told}"
        );
    }
}

#[test]
fn test_a_scenario_says_how_lairs_grow_and_what_a_sack_comes_to() {
    let define = RAIDERS.to_string() + camp("", "").as_str();
    let engine = ScriptEngine::load(&[scenario(&define, HOOKS)]).unwrap();
    let (_, pace) = engine.scenario().unwrap().raiders().unwrap();
    let lair = |side: &str, level, turn| Gathering {
        side: named(side),
        level,
        turn,
        prey: Prey {
            nation: NationId::from_index(0),
            settlements: 3,
            people: 500,
            industry: 7,
            riches: 1_250,
        },
    };
    assert_eq!(pace.gathered(&lair("bandits", 1, 5)), Ok(15));
    assert_eq!(pace.gathered(&lair("aliens", 1, 5)), Ok(57));
    for (lair, reason) in [
        (lair("bandits", 2, 5), "too big"),
        (lair("bandits", 1, 85), "no strength like -1"),
        (
            lair("bandits", 1, 95),
            "must return a whole number, not string",
        ),
    ] {
        let told = pace.gathered(&lair).expect_err(reason);
        assert!(told.contains(reason), "{told}");
    }

    let town = |stage, capital| SackedSettlement {
        settlement: EntityIndex::from_index(0),
        stage,
        capital,
        population: 400,
    };
    let sacked = Sack {
        stolen: [(Resource::Credits, 25)].into(),
        leaving: 15,
        razed: 1,
        strength: 40,
    };
    assert_eq!(pace.sacked(&town(SettlementStage::Town, false)), Ok(sacked));
    let untouched = pace.sacked(&town(SettlementStage::Foothold, false));
    assert_eq!(untouched, Ok(Sack::default()));
    let told = pace.sacked(&town(SettlementStage::Town, true)).unwrap_err();
    assert!(told.contains("`leaving` is out of 100, not 120"), "{told}");
}

/// A nation at (5, 4) and a camp of the default scenario's at (13, 4), on a plain. It has an infantry division
/// on each of the tiles of its `guards`.
fn near_a_camp(raiders: ScriptSource, guards: &[(i16, i16)]) -> (GameSession, BuildingId) {
    near_a_camp_of(1, raiders, guards)
}

fn near_a_camp_of(
    level: u8,
    raiders: ScriptSource,
    guards: &[(i16, i16)],
) -> (GameSession, BuildingId) {
    near_a_camp_with(level, raiders, guards, &[])
}

/// With other towns than the first, each on its tile.
fn near_a_camp_with(
    level: u8,
    raiders: ScriptSource,
    guards: &[(i16, i16)],
    others: &[(i16, i16)],
) -> (GameSession, BuildingId) {
    near_a_camp_where(level, raiders, guards, others, |_, _| {})
}

/// `near_a_camp_with`, `set_up` given the last word on the world.
fn near_a_camp_where(
    level: u8,
    raiders: ScriptSource,
    guards: &[(i16, i16)],
    others: &[(i16, i16)],
    set_up: impl FnOnce(&mut World, &Scenario),
) -> (GameSession, BuildingId) {
    let scripts = with_modules([raiders, default_scenario()]);
    let engine = ScriptEngine::load(&scripts).expect("they load");
    let scenario = engine.scenario().unwrap();

    let shape = RectangularHexMapShape::new(30, 9);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    world.paint_terrain(&vec![TerrainKind::Flat; shape.tiles_count()]);
    for template in scenario.unit_templates() {
        world.register_unit_template(template);
    }
    for template in scenario.building_templates() {
        world.register_building_template(template);
    }
    world.set_settlement_levels(scenario.settlement_levels());
    world.set_combat_rules(scenario.combat_rules().unwrap(), 7);
    world.set_conquest_rules(Box::new(scenario.conquest_rules().unwrap()));
    let (rules, pace) = scenario.raiders().unwrap();
    world.set_raider_rules(rules, Box::new(pace), 7);
    let mut ours = Nation::new(named("ours"), "Ours".to_string());
    ours.resources_mut().replenish(Resource::Credits, 400);
    let us = world.register_nation(ours);
    let raiders: Vec<NationId> = scenario
        .raider_nations()
        .into_iter()
        .map(|nation| world.register_nation(nation))
        .collect();
    let infantry = world.unit_template(&named("infantry_division")).cloned();
    let infantry = infantry.unwrap();

    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    let town = gate.insert_settlement(Settlement::found("Town".to_string(), us, at(5, 4)));
    gate.set_population(town, 800);
    for &(col, row) in others {
        gate.insert_settlement(Settlement::found("Other".to_string(), us, at(col, row)));
    }
    for &(col, row) in guards {
        gate.insert_unit(Unit::recruit(&infantry, us, at(col, row)));
    }
    let camp = lairs::found(&mut gate, raiders[0], at(13, 4), level).unwrap();
    set_up(&mut world, &scenario);

    let mut session = GameSession::new(world, 7, us);
    for &raiders in &raiders {
        if let Some(controller) = engine.raiders_for(raiders, 7) {
            let controller = asterra_core::game::ai::ControllerSlot::Ai(Box::new(controller));
            session.set_controller(raiders, controller);
        }
    }
    session.drain_events();
    (session, camp)
}

fn raiding(source: &str) -> ScriptSource {
    ScriptSource::new("raiding", ScriptKind::Raiders, source)
}

/// Resolve turns, and hand back what happened but for what has nothing to do with raiders.
fn play(session: &mut GameSession, turns: u32) -> Vec<GameEvent> {
    for _ in 0..turns {
        session.begin_turn().expect("nobody has won");
        while !matches!(
            session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }
    let mut events = session.drain_events();
    events.retain(|event| {
        matches!(
            event,
            GameEvent::ControllerLog { .. }
                | GameEvent::CommandRejected { .. }
                | GameEvent::RaidGathering { .. }
                | GameEvent::RaidOver { .. }
                | GameEvent::SettlementSacked { .. }
        )
    });
    events
}

fn printed(events: &[GameEvent]) -> Vec<&str> {
    let logs = events.iter().filter_map(|event| match event {
        GameEvent::ControllerLog { message, .. } => Some(&message[..]),
        _ => None,
    });
    logs.collect()
}

#[test]
fn test_raiders_see_their_lairs_and_all_there_is_to_raid() {
    let (mut session, _) = near_a_camp(
        raiding(
            r#"
        fn plan(view, orders, rng) {
            if view.side != "bandits" || view.turn != 12 { return; }
            for lair in view.lairs {
                print(`${lair.level} ${lair.strength} ${lair.keeps} ${lair.sends} ${lair.guards} ${lair.raises} ${lair.raid}`);
            }
            for mark in view.marks {
                let guards = mark.guards.map(|guard| guard.template);
                print(`${mark.kind} ${mark.owner} ${mark.open} ${mark.people > 0} ${mark.industry} ${mark.riches} ${guards}`);
            }
            for unit in view.units { print(`${unit.template} ${unit.leave} ${unit.lair == view.lairs[0].id}`); }
            print(`${view.visibility(axial(3, 4))} ${view.raids}`);
        }
        "#,
        ),
        &[(5, 5)],
    );
    let events = play(&mut session, 12);
    assert_eq!(
        printed(&events),
        [
            "1 108 300 3 [\"bandit_gun_trucks\"] #{\"bandit_band\": 100} ",
            "settlement 0 true true 0 389 [\"infantry_division\"]",
            "bandit_gun_trucks home true",
            "fogged []",
        ]
    );
}

#[test]
fn test_raiders_raid_as_their_script_orders_and_their_target_hears_of_it() {
    let (mut session, _) = near_a_camp(
        raiding(
            r#"
        fn plan(view, orders, rng) {
            if view.side != "bandits" { return; }
            let lair = view.lairs[0];
            if view.turn == 30 {
                orders.raid(lair.id, view.marks[0].tile, ["bandit_band"]);
            }
            if view.turn == 31 {
                print(`${lair.raid.on} ${lair.raid.sets_out_in} ${view.distance(lair.raid.target, view.marks[0].tile)}`);
                print(`${view.marks[0].open}`);
                // refused, and told so
                orders.raid(lair.id, view.marks[0].tile, ["bandit_band"]);
            }
            if view.turn == 33 { print(`${view.units.map(|unit| unit.leave)}`); }
        }
        "#,
        ),
        &[(5, 5)],
    );
    let events = play(&mut session, 29);
    assert!(events.is_empty(), "{events:?}");
    let events = play(&mut session, 1);
    assert!(
        matches!(events[..], [GameEvent::RaidGathering { turns: 3, .. }]),
        "{events:?}"
    );
    let raids: Vec<_> = {
        use asterra_core::game::ai::NationView;
        let view = NationView::new(session.world(), NationId::from_index(0));
        view.raids_on_us().collect()
    };
    let [raid] = raids[..] else {
        panic!("one: {raids:?}");
    };
    assert_eq!((raid.target, raid.side.name()), (at(5, 4), "east"));
    assert_eq!(raid.sets_out_in, 2);

    let events = play(&mut session, 3);
    assert_eq!(printed(&events), ["0 2 0", "false", "[\"home\", \"free\"]"]);
    let refused = events
        .iter()
        .filter(|event| matches!(event, GameEvent::CommandRejected { .. }));
    assert_eq!(refused.count(), 1);
}

/// What the default alerts say of raids to the nation the bandits are near.
fn raids_told(session: &GameSession) -> Vec<Alert> {
    let view = NationView::new(session.world(), NationId::from_index(0));
    let report = ScriptEngine::load(&with_modules([default_alerts()]))
        .expect("the scripts load")
        .into_alerts()
        .raise(&view);
    assert_eq!(report.log, Vec::<String>::new());
    let alerts = report.alerts.into_iter();
    alerts.filter(|alert| alert.icon == "raid").collect()
}

#[test]
fn test_the_player_is_alerted_to_a_raid() {
    let plan = r#"
        fn plan(view, orders, rng) {
            if view.side == "bandits" && view.turn == 30 {
                orders.raid(view.lairs[0].id, view.marks[0].tile, ["bandit_band"]);
            }
        }
    "#;
    // a division sees the camp from next to it, with a town to supply it there, or nobody ever did
    let told = |division, others: &[_]| {
        let (mut session, camp) = near_a_camp_with(1, raiding(plan), &[division], others);
        play(&mut session, 29);
        assert_eq!(raids_told(&session), []);
        play(&mut session, 1);
        let [alert] = raids_told(&session).try_into().expect("one raid");
        let lair = session.world().buildings().get(camp).unwrap().position();
        (session, alert, lair)
    };
    let row = |label: &str, note: Option<&str>, value: Option<i64>| AlertRow {
        subject: AlertSubject::Text(label.to_string()),
        note: note.map(str::to_string),
        figure: value.map(|value| AlertFigure::Amount { value, of: None }),
    };
    let from = || row("Bandits", Some("from the east"), None);

    let (_, alert, lair) = told((12, 4), &[(10, 4)]);
    assert_eq!(alert.rows, [from(), row("Raiders", None, Some(1))]);
    assert_eq!(alert.opens, [at(5, 4), lair].map(AlertPlace::Tile));

    let (mut session, alert, _) = told((5, 5), &[]);
    assert_eq!(alert.level, AlertLevel::Warning);
    assert_eq!(alert.title, "Raid on Town");
    assert_eq!(alert.figure.as_deref(), Some("in 2 turns"));
    assert_eq!(alert.rows, [from()]);
    assert_eq!(alert.opens, [AlertPlace::Tile(at(5, 4))]);
    play(&mut session, 2);
    let [out] = raids_told(&session).try_into().expect("the same one");
    assert_eq!(out.level, AlertLevel::Critical);
    assert_eq!(out.figure.as_deref(), Some("on its way"));
    assert_eq!(out.id, alert.id, "the one it takes the place of");
}

/// Resolve turns, every event but a ransom answered by what costs nothing.
fn play_up_to_a_ransom(session: &mut GameSession, turns: u32) -> Option<(u32, Waiting)> {
    for _ in 0..turns {
        play(session, 1);
        let us = session.world().nations().get(session.local_player());
        let waiting = us.unwrap().incidents().waiting().to_vec();
        for event in waiting {
            if event.incident == named("ransom") {
                return Some((session.world().turn(), event));
            }
            let choice = event.scene.default_choice().unwrap();
            let option = choice.id.clone();
            let event = event.number;
            session
                .submit(GameCommand::AnswerEvent { event, option })
                .expect("it can be chosen");
        }
    }
    None
}

#[test]
fn test_bandits_take_money_to_go_elsewhere_and_more_each_time() {
    let plan = r#"
        fn plan(view, orders, rng) {
            if view.side == "bandits" && view.turn >= 30 && view.lairs[0].raid == () && view.marks[0].open {
                orders.raid(view.lairs[0].id, view.marks[0].tile, ["bandit_band"]);
            }
        }
    "#;
    let (mut session, camp) = near_a_camp_where(1, raiding(plan), &[(5, 4)], &[], |world, it| {
        let (table, rules) = it.incidents().unwrap();
        world.set_incident_rules(table, Box::new(rules), 7);
        let us = NationId::from_index(0);
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let ours = gate.nation_mut(us).unwrap();
        ours.resources_mut().replenish(Resource::Credits, 1_000);
    });
    let asked = |session: &mut GameSession, after: u32| {
        let (turn, ransom) = play_up_to_a_ransom(session, after).expect("they name a price");
        let [pay, refuse] = &ransom.scene.choices[..] else {
            panic!("{ransom:?}");
        };
        assert!(refuse.is_free() && refuse.does == [Consequence::Nothing]);
        let price = pay.cost[&Resource::Credits];
        let strength = |session: &GameSession| {
            let camp = session.world().buildings().get(camp).unwrap();
            camp.as_lair().unwrap().strength()
        };
        let before = strength(session);
        session.drain_events();
        session
            .submit(GameCommand::AnswerEvent {
                event: ransom.number,
                option: "pay".to_string(),
            })
            .expect("we can pay");
        let told = session.drain_events();
        let is_off = |event: &GameEvent| matches!(event, GameEvent::RaidOver { beaten: false, .. });
        assert!(told.iter().any(is_off), "{told:?}");
        assert_eq!(strength(session), before + price / 2);
        let view = NationView::new(session.world(), session.local_player());
        let truces: Vec<_> = view.truces().map(|(_, turns)| turns).collect();
        assert_eq!(truces, [30]);
        (turn, price)
    };
    assert_eq!(asked(&mut session, 31), (31, 110));

    // the player hears of it as it ends
    assert!(play_up_to_a_ransom(&mut session, 26).is_none());
    assert_eq!(raids_told(&session), []);
    for figure in ["3 turns left", "2 turns left", "last turn"] {
        assert!(play_up_to_a_ransom(&mut session, 1).is_none());
        let [alert] = raids_told(&session).try_into().expect("one truce");
        assert_eq!(alert.level, AlertLevel::Warning);
        assert_eq!(alert.title, "The truce with the bandits ends");
        assert_eq!(alert.figure.as_deref(), Some(figure));
    }

    // and they are back, for more: it has worked once
    assert_eq!(asked(&mut session, 10), (62, 210));
}

/// The turn a raid is announced on, with how many are in it.
fn until_a_raid(session: &mut GameSession) -> (u32, Vec<SimulationID>) {
    for _ in 0..80 {
        let events = play(session, 1);
        if let Some(event) = events.first() {
            assert!(
                matches!(event, GameEvent::RaidGathering { .. }),
                "{event:?}"
            );
            let mut raids = session.command_log().iter().filter_map(|logged| {
                let raid = match &logged.command {
                    GameCommand::Raid { with, .. } => with.clone(),
                    _ => return None,
                };
                Some((logged.turn, raid))
            });
            return raids.next_back().expect("it was ordered");
        }
    }
    panic!("no raid in eighty turns");
}

/// The raiders that are out on a raid, by how far each is from a tile.
fn away_from(session: &GameSession, tile: CubeCoords) -> Vec<u32> {
    let world = session.world();
    let out = world.units().iter().filter(|(_, unit)| unit.is_raiding());
    let steps = out.map(|(_, unit)| world.shape().distance(unit.position(), tile));
    steps.collect()
}

#[test]
fn test_raiders_go_for_a_town_nobody_holds_as_soon_as_they_are_two() {
    let (mut session, _) = near_a_camp_of(2, default_raiders(), &[]);
    let (early, raid) = until_a_raid(&mut session);
    assert_eq!(raid, [named("bandit_band"), named("bandit_band")]);
    let (mut guarded, _) = near_a_camp_of(2, default_raiders(), &[(5, 4)]);
    let (late, raid) = until_a_raid(&mut guarded);
    assert!(raid.len() > 2, "more, for a town that is held: {raid:?}");
    assert!(late > early + 5, "{late} and {early}");

    // it walks in, and nobody else gets there before it
    let events = play(&mut session, 7);
    let [GameEvent::SettlementSacked { stolen, left, .. }] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(stolen[&Resource::Credits] > 0 && *left > 0);
    let world = session.world();
    let (_, town) = world.settlements().iter().next().unwrap();
    assert_eq!(town.owner(), NationId::from_index(0), "it is still ours");
    // and they go home with what they took
    play(&mut session, 8);
    assert!(away_from(&session, at(5, 4)).is_empty());
    let world = session.world();
    for (_, raider) in world.units().iter() {
        assert!(world.shape().distance(raider.position(), at(13, 4)) <= 2);
    }
}

/// Who stands on the camp, by whether it is out on a raid: `None` when nobody does.
fn on_the_camp(session: &GameSession) -> Option<(UnitId, bool)> {
    let mut units = session.world().units().iter();
    let on_it = units.find(|(_, unit)| unit.position() == at(13, 4));
    on_it.map(|(id, unit)| (id, unit.is_raiding()))
}

#[test]
fn test_raiders_never_leave_a_lair_to_itself() {
    let (mut session, _) = near_a_camp(default_raiders(), &[]);
    let (guard, _) = on_the_camp(&session).expect("it is there from the start");
    let mut raids = 0;
    for turn in 1..=60 {
        for event in play(&mut session, 1) {
            raids += u32::from(matches!(event, GameEvent::RaidGathering { .. }));
            assert!(!matches!(event, GameEvent::CommandRejected { .. }));
        }
        assert_eq!(on_the_camp(&session), Some((guard, false)), "turn {turn}");
    }
    assert!(raids > 1, "others went on them");
}

#[test]
fn test_raiders_stop_marching_once_one_of_them_sacked_a_town() {
    // close enough for the first to be there while others are still around the camp: the raid is over for them too
    let (mut session, _) = near_a_camp_with(3, default_raiders(), &[], &[(9, 4)]);
    let events = play(&mut session, 60);
    let is_sack = |event: &GameEvent| matches!(event, GameEvent::SettlementSacked { .. });
    assert!(events.iter().any(is_sack));
    let is_refusal = |event: &GameEvent| matches!(event, GameEvent::CommandRejected { .. });
    assert!(!events.iter().any(is_refusal), "{events:?}");
}

#[test]
fn test_a_guard_that_was_driven_off_goes_back_on_its_lair() {
    let (mut session, _) = near_a_camp_where(1, default_raiders(), &[], &[], |world, scenario| {
        let mut units = world.units().iter();
        let (guard, driven_off) = units.find(|(_, unit)| unit.home().is_some()).unwrap();
        let (raiders, camp) = (driven_off.owner(), driven_off.home().unwrap());
        drop(units);
        let mut trucks = scenario.unit_templates();
        let trucks = trucks.find(|it| *it.id() == named("bandit_gun_trucks"));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        gate.remove_unit(guard);
        gate.insert_unit(Unit::recruit(&trucks.unwrap(), raiders, at(14, 4)).of_lair(camp));
    });
    assert_eq!(on_the_camp(&session), None);
    play(&mut session, 1);
    assert!(on_the_camp(&session).is_some());
}

#[test]
fn test_guards_go_for_who_comes_near_but_the_one_on_the_lair() {
    // at its last level, the camp has two gun trucks: a scout comes two tiles away
    let (mut session, _) = near_a_camp_where(3, default_raiders(), &[], &[], |world, scenario| {
        let mut scouts = scenario.unit_templates();
        let scout = scouts.find(|it| *it.id() == named("recon_division"));
        let us = NationId::from_index(0);
        let mut changes = TurnChanges::new();
        let scout = Unit::recruit(&scout.unwrap(), us, at(15, 4));
        WorldMut::new(world, &mut changes).insert_unit(scout);
    });
    let (guard, _) = on_the_camp(&session).expect("it is there from the start");
    let events = play(&mut session, 1);
    assert!(events.is_empty(), "{events:?}");
    let attackers = session.command_log().iter().filter_map(|logged| {
        let GameCommand::AttackUnit { unit, .. } = &logged.command else {
            return None;
        };
        Some(*unit)
    });
    let attackers: Vec<UnitId> = attackers.collect();
    assert!(!attackers.is_empty() && !attackers.contains(&guard));
    assert_eq!(on_the_camp(&session), Some((guard, false)));
    // and no further than around the camp
    let world = session.world();
    for (_, unit) in world.units().iter().filter(|(_, it)| it.home().is_some()) {
        assert!(world.shape().distance(unit.position(), at(13, 4)) <= 2);
    }
}

#[test]
fn test_a_raid_strikes_together() {
    let (mut session, _) = near_a_camp(default_raiders(), &[(5, 4)]);
    let (_, raid) = until_a_raid(&mut session);
    play(&mut session, 2);
    for _ in 0..8 {
        play(&mut session, 1);
        let away = away_from(&session, at(5, 4));
        let (Some(first), Some(last)) = (away.iter().min(), away.iter().max()) else {
            panic!("they are still out");
        };
        assert!(last - first <= 3, "a turn's march between them: {away:?}");
        if *first <= 1 {
            assert!(away.iter().all(|&steps| steps <= 2), "{away:?}");
            assert_eq!(away.len(), raid.len());
            return;
        }
    }
    panic!("they never got there");
}

#[test]
fn test_bandits_turn_back_once_they_lost_half() {
    let (mut session, camp) = near_a_camp(default_raiders(), &[(5, 4), (4, 4), (5, 3), (5, 5)]);
    let (ordered, _) = until_a_raid(&mut session);
    let events = play(&mut session, 18);
    let over = events
        .iter()
        .any(|event| matches!(event, GameEvent::RaidOver { beaten: false, .. }));
    assert!(over, "ordered on {ordered}: {events:?}");
    let world = session.world();
    let survivors = world
        .units()
        .iter()
        .filter(|(_, unit)| unit.home() == Some(camp));
    assert!(survivors.count() > 0);
}

#[test]
fn test_raiders_have_a_script_of_their_own() {
    let script = |kind, source| ScriptSource::new("den", kind, source);
    let plan = "fn plan(view, orders, rng) {}";
    let engine = ScriptEngine::load(&[script(ScriptKind::Raiders, plan)]).unwrap();
    let nation = NationId::from_index(2);
    assert!(engine.raiders_for(nation, 7).is_some());
    assert!(
        engine.controller_for(nation, 7).is_none(),
        "it is no AI of a nation's"
    );

    let Err(ScriptError::MissingHook { hook, .. }) =
        ScriptEngine::load(&[script(ScriptKind::Raiders, "fn raid() {}")])
    else {
        panic!("it has to plan");
    };
    assert_eq!(hook, "plan(view, orders, rng)");
    let twice = [
        script(ScriptKind::Raiders, plan),
        script(ScriptKind::Raiders, plan),
    ];
    let Err(error) = ScriptEngine::load(&twice) else {
        panic!("a game takes one");
    };
    assert_eq!(
        error.to_string(),
        "script `den` is a second raiders script, and a game takes one"
    );
}

#[test]
fn test_the_raiders_of_the_default_scenario_hold_together() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("they load");
    let scenario = engine.scenario().unwrap();
    let (rules, pace) = scenario.raiders().unwrap();
    let sides: Vec<&str> = rules.sides.keys().map(SimulationID::name).collect();
    assert_eq!(sides, ["aliens", "bandits"]);
    for (id, side) in &rules.sides {
        for (index, level) in side.levels.iter().enumerate() {
            // someone strong guards it, the first being the one on the lair itself
            let strongest = side.units.iter().max_by_key(|(_, price)| price.strength);
            assert_eq!(level.guards.first(), strongest.map(|(unit, _)| unit));
            // what it sends at most can be paid for out of what it keeps
            let cheapest = side
                .units
                .values()
                .map(|price| price.strength)
                .min()
                .unwrap();
            assert!(
                u32::from(level.sends) * cheapest <= level.keeps,
                "{id:?} {index}"
            );
            assert!(level.reward != Default::default());
        }
        let weighed = |turn, figure| {
            let lair = Gathering {
                side: id.clone(),
                level: 1,
                turn,
                prey: Prey {
                    nation: NationId::from_index(0),
                    settlements: 1,
                    people: figure,
                    industry: figure / 50,
                    riches: figure,
                },
            };
            pace.gathered(&lair).unwrap()
        };
        assert!(weighed(1, 800) > 0);
        assert!(weighed(100, 800) > weighed(1, 800), "stronger with time");
        assert!(weighed(1, 3_000) > weighed(1, 800), "and with growth");
        assert!(weighed(1, 900_000) < 3 * weighed(1, 800), "within reason");
    }
    for stage in [SettlementStage::Foothold, SettlementStage::City] {
        let sacked = pace.sacked(&SackedSettlement {
            settlement: EntityIndex::from_index(0),
            stage,
            capital: true,
            population: 1_000,
        });
        assert!(sacked.is_ok(), "{sacked:?}");
    }
    // nobody raises raiders, and they alone hunt in packs
    for template in scenario.unit_templates() {
        let is_raider = rules.sides.values().any(|side| {
            side.units
                .keys()
                .any(|unit| unit.name() == template.r#type())
        });
        assert_eq!(template.hunts_in_packs(), is_raider);
        assert_eq!(template.lives_off_the_land(), is_raider);
        assert_eq!(template.recruitment().is_none(), is_raider);
    }
}

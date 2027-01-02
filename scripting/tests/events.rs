//! Events, as a scenario script defines them: when they come, what they say, and what each option does.

mod common;
#[path = "common/staged.rs"]
mod staged;

use asterra_core::{
    game::{
        ai::stub_ai_for,
        commands::GameCommand,
        events::GameEvent,
        session::{GameSession, TurnRefusal},
        state::World,
        turn::{StepBudget, TurnProgress},
    },
    simulation::{
        effects::{Effects, Modifier, Stat},
        ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        incidents::{
            Subject, Waiting,
            consequences::Consequence,
            table::{Coming, HappeningKind, IncidentPace, SharedClock, SubjectKind},
        },
        memory::Plain,
        resources::{Resource, ResourceDataStore},
        settlements::SettlementStage,
    },
};
use asterra_scripting::{ScriptEngine, ScriptError, ScriptKind, ScriptSource};

use staged::{PLAIN, SEED, Side, WELL_OFF, staged_with};

/// Hooks that answer something valid: nothing here is about them.
const HOOKS: &str = r#"
    fn nation(slot) { #{ definition: `nation_${slot}`, name: `Nation ${slot}` } }
    fn starting_units(slot, view, rng) { [] }
"#;

fn load(events: &str) -> Result<ScriptEngine, ScriptError> {
    let source = format!("{events}\n{HOOKS}");
    ScriptEngine::load(&[ScriptSource::new(
        "under_test",
        ScriptKind::Scenario,
        source,
    )])
}

/// Why a scenario with these events is refused.
fn refused(events: &str) -> String {
    match load(events) {
        Err(ScriptError::Runtime { message, .. }) => message,
        Err(other) => panic!("refused for another reason: {other}"),
        Ok(_) => panic!("accepted: {events}"),
    }
}

/// A game where a town of 2,000 people and a smaller one are the player's, with an infantry division. A rival far
/// away, with a town of 800, does nothing.
struct Played {
    session: GameSession,
    player: NationId,
    towns: Vec<SettlementId>,
    unit: UnitId,
}

impl Played {
    fn new(events: &str) -> Self {
        let engine = load(events).expect("the events load");
        let scenario = engine.scenario().expect("there is one");
        let (table, rules) = scenario.incidents().expect("it has events");
        let rival = Side {
            towns: &[(3, 5, SettlementStage::Town, 800)],
            stock: WELL_OFF,
            income: WELL_OFF,
            ..Side::default()
        };
        let ours = Side {
            towns: &[
                (22, 5, SettlementStage::Town, 2_000),
                (18, 2, SettlementStage::Foothold, 300),
            ],
            units: &[("infantry_division", 20, 5)],
            stock: &[
                (Resource::Credits, 500),
                (Resource::Food, 200),
                (Resource::Water, 200),
            ],
            income: &[(Resource::Credits, 60)],
        };
        let game = staged_with(&PLAIN, rival, ours, |world, _| {
            world.set_incident_rules(table, Box::new(rules), SEED);
        });
        let mut session = game.session;
        session.set_controller(game.ai, stub_ai_for(SEED, game.ai));
        let player = session.local_player();
        let world = session.world();
        let towns = world.settlements().iter();
        let towns = towns.filter(|(_, town)| town.owner() == player);
        let towns = towns.map(|(id, _)| id).collect();
        let mut units = world.units().iter();
        let unit = units.find(|(_, unit)| unit.owner() == player);
        let unit = unit.expect("a division").0;
        drop(units);
        Self {
            player,
            towns,
            unit,
            session,
        }
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn waiting(&self) -> &[Waiting] {
        let holder = self.world().nations().get(self.player).unwrap();
        holder.incidents().waiting()
    }

    /// The one event that waits for an answer.
    fn only(&self) -> &Waiting {
        let [waiting] = self.waiting() else {
            panic!("one event, not {:?}", self.waiting());
        };
        waiting
    }

    /// End a turn, and hand back what the events logged, for either nation: one that fails does for the first to run
    /// it.
    fn end_turn(&mut self) -> Vec<String> {
        self.session.begin_turn().expect("nothing waits");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        let events = self.session.drain_events().into_iter();
        let logged = events.filter_map(|event| match event {
            GameEvent::ControllerLog {
                controller,
                message,
                ..
            } if controller == "events" => Some(message),
            _ => None,
        });
        logged.collect()
    }

    /// Answer the one event that waits, and hand back what came of it.
    fn answer(&mut self, option: &str) -> Vec<Consequence> {
        self.session
            .submit(GameCommand::AnswerEvent {
                event: self.only().number,
                option: option.to_string(),
            })
            .expect("it can be chosen");
        let events = self.session.drain_events().into_iter();
        let mut came = events.filter_map(|event| match event {
            GameEvent::IncidentAnswered { came, .. } => Some(came),
            _ => None,
        });
        came.next().expect("it is told")
    }
}

/// What an option of an event about the larger town does, written down.
fn done(effect: &str) -> Result<Vec<Consequence>, String> {
    let mut played = Played::new(&format!(
        r#"
        scenario.define_event(#{{
            id: "told", about: "settlement", title: "Told", text: "So it is.",
            trigger: |view, city| if city.people > 1000 {{ now() }} else {{ never() }},
            options: [#{{ id: "do", text: "Do it", effect: {effect} }}]
        }});
        scenario.define_event(#{{
            id: "later", about: "settlement", title: "Later", text: "And then.",
            options: [#{{ id: "fine", text: "Fine" }}]
        }});
        scenario.define_event(#{{
            id: "strike", about: "unit", title: "A strike", text: "They want more.",
            options: [#{{ id: "fine", text: "Fine" }}]
        }});
        scenario.define_event(#{{
            id: "news", title: "News", text: "From afar.", options: [#{{ id: "fine", text: "Fine" }}]
        }});
        "#
    ));
    let logged = played.end_turn();
    match logged.first() {
        Some(message) => Err(message.clone()),
        None => Ok(played.only().scene.choices[0].does.clone()),
    }
}

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

#[test]
fn test_events_are_read_as_the_scenario_writes_them() {
    let engine = load(
        r#"
        scenario.define_event_pace(#{ quiet_turns: 3, most_a_turn: 2 });
        scenario.define_event_clock(#{ id: "daily", every: 12, nothing: 5 });
        scenario.define_event(#{
            id: "crowded", about: "settlement", icon: "population", again_after: 40,
            title: "No room", text: "None at all.", trigger: |view, city| about(20),
            options: [#{ id: "fine", text: "Fine" }]
        });
        scenario.define_event(#{
            id: "fair", clock: "daily", title: "A fair", text: "With lights.", trigger: |view| weight(10),
            options: [#{ id: "fine", text: "Fine" }]
        });
        scenario.define_event(#{
            id: "refugees", about: "settlement", on: "settlement_taken", title: "Refugees", text: "On the roads.",
            options: [#{ id: "fine", text: "Fine" }]
        });
        scenario.define_event(#{
            id: "riot", title: "A riot", text: "Then this.", options: [#{ id: "fine", text: "Fine" }]
        });
        "#,
    );
    let engine = engine.expect("they load");
    let (table, _) = engine.scenario().unwrap().incidents().unwrap();
    assert_eq!(
        table.pace(),
        IncidentPace {
            quiet_turns: 3,
            most_a_turn: 2
        }
    );
    assert_eq!(
        table.clocks(),
        [SharedClock {
            id: named("daily"),
            every: 12,
            nothing: 5
        }]
    );
    let read: Vec<_> = table
        .iter()
        .map(|event| {
            let id = event.id.name();
            let icon = event.icon.as_str();
            let coming = event.coming.clone();
            (id, icon, event.about, coming, event.again_after)
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                "crowded",
                "population",
                SubjectKind::Settlement,
                Coming::ByItself,
                Some(40)
            ),
            (
                "fair",
                "alert",
                SubjectKind::Nation,
                Coming::Sharing(named("daily")),
                None
            ),
            (
                "refugees",
                "alert",
                SubjectKind::Settlement,
                Coming::After(HappeningKind::SettlementTaken),
                None
            ),
            ("riot", "alert", SubjectKind::Nation, Coming::Called, None),
        ]
    );
}

#[test]
fn test_a_scenario_without_events_has_none() {
    let engine = load("").unwrap();
    assert!(engine.scenario().unwrap().incidents().is_none());
}

#[test]
fn test_events_that_do_not_hold_together_are_refused_as_they_load() {
    let event = |fields: &str| {
        format!(r#"scenario.define_event(#{{ id: "a", title: "A", text: "It is.", {fields} }});"#)
    };
    let fine = r#"options: [#{ id: "fine", text: "Fine" }]"#;
    let cases = [
        (event(""), "event `a` needs `options`"),
        (event("options: []"), "event `a` needs an option without"),
        (
            event(r#"options: [#{ id: "pay", text: "Pay", cost: #{ credits: 5 } }]"#),
            "event `a` needs an option without a `cost` or a `when`",
        ),
        (
            event(r#"options: [#{ id: "b", text: "B" }, #{ id: "b", text: "C" }]"#),
            "event `a` has two options `b`",
        ),
        (
            event(r#"options: [#{ id: "b", text: "B", effects: 3 }]"#),
            "`effects`",
        ),
        (
            event(r#"options: [#{ id: "b", text: "B", effect: 3 }]"#),
            "option `b` of event `a`'s `effect` must be a function",
        ),
        (
            event(&format!(r#"about: "planet", {fine}"#)),
            "it takes nation, settlement, unit",
        ),
        (
            event(&format!(r#"on: "eclipse", {fine}"#)),
            "comes on `eclipse`, which never happens; it takes settlement_founded",
        ),
        (
            event(&format!(
                r#"on: "unit_lost", clock: "daily", trigger: |view| now(), {fine}"#
            )),
            "not both",
        ),
        (
            event(&format!(
                r#"clock: "daily", trigger: |view| weight(1), {fine}"#
            )),
            "on the clock `daily`, which is none the scenario defines",
        ),
        (
            format!("{0}{0}", event(fine)),
            "event `a` is defined twice",
        ),
        (
            r#"scenario.define_event(#{ id: "a", title: " ", text: "It is.", options: [#{ id: "b", text: "B" }] });"#
                .to_string(),
            "event `a`'s `title` is blank",
        ),
        (
            "scenario.define_event_pace(#{}); scenario.define_event_pace(#{});".to_string(),
            "the pace of events is defined twice",
        ),
    ];
    for (events, expected) in cases {
        let message = refused(&events);
        assert!(message.contains(expected), "`{message}` for {events}");
    }
}

#[test]
fn test_an_event_says_what_its_functions_make_of_the_nation() {
    let mut played = Played::new(
        r#"
        scenario.define_event(#{
            id: "crowded", about: "settlement",
            title: |view, city| `No room in ${city.name}`,
            text: |view, city| `${city.people} people, and ${view.stockpile.credits} credits.`,
            trigger: |view, city| if city.people > 1000 { now() } else { never() },
            options: [
                #{ id: "shelters", text: |view, city| `Shelters for ${city.name}`, when: |view, city| true,
                   cost: |view, city| #{ credits: city.people / 10 },
                   effect: |view, city, it| it.effects(city, 10, #{ housing: percent(20) }) },
                #{ id: "parade", text: "Hold a parade", when: |view, city| "You have no band" },
                #{ id: "hidden", text: "Never shown", when: |view, city| false },
                #{ id: "wait", text: "They will manage" }
            ]
        });
        "#,
    );
    assert_eq!(played.end_turn(), Vec::<String>::new());
    let town = played.towns[0];
    let holder = played.world().nations().get(played.player).unwrap();
    let credits = holder.resources().quantity_of(Resource::Credits);
    let world = played.world();
    let people = world.population_of(world.settlements().get(town).unwrap());
    let event = played.only();
    let scene = &event.scene;
    assert_eq!(event.subject, Subject::Settlement(town));
    assert_eq!(scene.title, "No room in Town 0");
    assert_eq!(
        scene.text,
        format!("{people} people, and {credits} credits.")
    );
    let choices: Vec<_> = scene
        .choices
        .iter()
        .map(|choice| {
            (
                choice.id.as_str(),
                choice.text.as_str(),
                choice.closed.clone(),
            )
        })
        .collect();
    assert_eq!(
        choices,
        [
            ("shelters", "Shelters for Town 0", None),
            (
                "parade",
                "Hold a parade",
                Some("You have no band".to_string())
            ),
            ("wait", "They will manage", None),
        ]
    );
    let price = people / 10;
    assert_eq!(scene.choices[0].cost, [(Resource::Credits, price)].into());
    let shelters = Consequence::Lasting {
        settlement: Some(town),
        turns: 10,
        effects: Effects::from_iter([(Stat::Housing, Modifier::percent(20))]),
    };
    assert_eq!(scene.choices[0].does, std::slice::from_ref(&shelters));

    // the turn waits for it, and what it does is what it showed
    let number = event.number;
    assert_eq!(
        played.session.begin_turn(),
        Err(TurnRefusal::EventsWaiting {
            events: vec![number]
        })
    );
    assert_eq!(played.answer("shelters"), [shelters]);
    let holder = played.world().nations().get(played.player).unwrap();
    assert_eq!(
        holder.resources().quantity_of(Resource::Credits),
        credits - price
    );
    // once: it does not come again
    assert_eq!(played.end_turn(), Vec::<String>::new());
    assert!(played.waiting().is_empty());
}

#[test]
fn test_an_option_writes_down_all_it_does() {
    let played = Played::new(
        r#"scenario.define_event(#{
            id: "a", title: "A", text: "It is.", options: [#{ id: "fine", text: "Fine" }]
        });"#,
    );
    let (town, unit) = (played.towns[0], played.unit);
    let done = done(
        r#"|view, city, it| {
            let unit = view.units[0];
            it.gain(#{ credits: 50 });
            it.lose(#{ food: 5 });
            it.people(city, 100);
            it.people(city.id, percent(-10));
            it.effects(city, 10, #{ taxes: percent(5) });
            it.effects(3, #{ growth: 1 });
            it.unit(city, "infantry_division");
            it.companies(unit, -1);
            it.replace_mayor(city);
            it.research(40);
            it.chance(40, |it| it.people(city, 7), |it| { it.nothing(); it.research(1) });
            it.chance(10, |it| it.chance(20, |it| it.unknown(|it| it.lose(#{ credits: 1 }))));
            it.follow("later", 5);
            it.follow("strike", 2, unit);
            it.follow("news", 1);
            it.remember("signal", #{ heard: true, by: [city.name] });
        }"#,
    );
    let people = |change| Consequence::People {
        settlement: town,
        change,
    };
    let lasting = |settlement, turns, stat, modifier| Consequence::Lasting {
        settlement,
        turns,
        effects: Effects::from_iter([(stat, modifier)]),
    };
    let research = |points| Consequence::Research { points, lost: 0 };
    let follow = |id, turns, subject| Consequence::Follow {
        incident: named(id),
        turns,
        subject,
    };
    let lose = |resource, amount| Consequence::Lose { resource, amount };
    let heard = [
        ("heard".to_string(), Plain::Flag(true)),
        (
            "by".to_string(),
            Plain::List(vec![Plain::Text("Town 0".to_string())]),
        ),
    ];
    let expected = vec![
        Consequence::gain(Resource::Credits, 50),
        lose(Resource::Food, 5),
        people(Modifier::units(100)),
        people(Modifier::percent(-10)),
        lasting(Some(town), 10, Stat::Taxes, Modifier::percent(5)),
        lasting(None, 3, Stat::Growth, Modifier::units(1)),
        Consequence::Unit {
            template: named("infantry_division"),
            settlement: town,
        },
        Consequence::Companies { unit, change: -1 },
        Consequence::ReplaceMayor { settlement: town },
        research(40),
        Consequence::Chance {
            percent: 40,
            then: vec![people(Modifier::units(7))],
            otherwise: vec![Consequence::Nothing, research(1)],
        },
        Consequence::Chance {
            percent: 10,
            then: vec![Consequence::Chance {
                percent: 20,
                then: vec![Consequence::Unknown(vec![lose(Resource::Credits, 1)])],
                otherwise: vec![Consequence::Nothing],
            }],
            otherwise: vec![Consequence::Nothing],
        },
        follow("later", 5, Subject::Settlement(town)),
        follow("strike", 2, Subject::Unit(unit)),
        follow("news", 1, Subject::Nation),
        Consequence::Remember {
            name: "signal".to_string(),
            value: Plain::Map(heard.into()),
        },
    ];
    assert_eq!(done, Ok(expected));
}

#[test]
fn test_an_event_whose_script_fails_is_withdrawn_and_the_turn_goes_on() {
    let cases = [
        ("|view, city, it| it.gain(#{ gold: 5 })", "`gold`"),
        ("|view, city, it| it.people(city, \"many\")", "people"),
        (
            "|view, city, it| it.follow(\"nowhere\", 3)",
            "there is no event `nowhere` to follow",
        ),
        (
            "|view, city, it| it.follow(\"strike\", 3)",
            "event `strike` is about a unit: say which",
        ),
        (
            "|view, city, it| it.follow(\"news\", 3, city)",
            "event `news` is about the nation",
        ),
        (
            "|view, city, it| it.follow(\"later\", 0)",
            "takes 1 turn at least, not 0",
        ),
        (
            "|view, city, it| it.chance(140, |it| it.nothing())",
            "chance(140) is out of range",
        ),
        ("|view, city, it| it.unit(city, \"dragons\")", "dragons"),
        (
            "|view, city, it| it.gain(#{ electricity: 5 })",
            "which is never stored",
        ),
        (
            "|view, city| city.people",
            "option `do`'s `effect` is a function of |view, city, it|",
        ),
        (
            "|view, city, it| view.terrain(city.tile)",
            "an event is not shown the map",
        ),
        (
            "|view, city, it| view.sightings",
            "an event is not shown what was seen of others",
        ),
        ("|view, city, it| { loop {} }", "taken for an endless loop"),
    ];
    for (effect, expected) in cases {
        let message = done(effect).expect_err(effect);
        assert!(
            message.contains("event `told` is withdrawn from the game")
                && message.contains(expected),
            "`{message}` for {effect}"
        );
    }
    // with where it is
    let message = done("|view, city, it| it.research(0 - 1)").unwrap_err();
    assert!(message.contains("under_test.rhai, line"), "{message}");
}

#[test]
fn test_a_trigger_says_when_or_its_event_is_withdrawn() {
    let trigger = |fields: &str| {
        let mut played = Played::new(&format!(
            r#"
            scenario.define_event_clock(#{{ id: "daily", every: 1 }});
            scenario.define_event(#{{
                id: "a", title: "A", text: "It is.", {fields}, options: [#{{ id: "fine", text: "Fine" }}]
            }});
            "#
        ));
        // a clock of 1 turn has rung for sure by the 4th
        let mut logged = Vec::new();
        for _ in 0..4 {
            if played.waiting().is_empty() {
                logged.extend(played.end_turn());
            }
        }
        match logged.first() {
            Some(message) => Err(message.clone()),
            None => Ok(!played.waiting().is_empty()),
        }
    };
    assert_eq!(trigger("trigger: |view| now()"), Ok(true));
    assert_eq!(trigger("trigger: |view| about(1)"), Ok(true));
    assert_eq!(trigger("trigger: |view| about(1.5)"), Ok(true));
    assert_eq!(trigger("trigger: |view| never()"), Ok(false));
    assert_eq!(trigger("trigger: |view| about(5000)"), Ok(false));
    let shared = r#"clock: "daily", trigger: |view| weight(3)"#;
    assert_eq!(trigger(shared), Ok(true));
    let refused = [
        (
            "trigger: |view| 20",
            "its `trigger` returns never(), about(turns)",
        ),
        ("trigger: |view| weight(3)", "can only return about(turns)"),
        (
            r#"clock: "daily", trigger: |view| about(3)"#,
            "as its clock is shared",
        ),
        ("trigger: |view| about(0)", "about(0) is out of range"),
        ("trigger: |view| about(0.5)", "about(0.5) is out of range"),
        (
            "trigger: |view, city| now()",
            "its `trigger` is a function of |view|",
        ),
        ("trigger: |view| view.nothing_such", "nothing_such"),
    ];
    for (fields, expected) in refused {
        let message = trigger(fields).expect_err(fields);
        assert!(message.contains(expected), "`{message}` for {fields}");
    }
}

#[test]
fn test_a_story_follows_from_what_was_chosen_and_remembers_it() {
    let mut played = Played::new(
        r#"
        scenario.define_event(#{
            id: "signal", title: "A signal", text: "Out of the ground.",
            trigger: |view| if view.memory.signal == () { now() } else { never() },
            options: [
                #{ id: "dig", text: "Dig", effect: |view, it| {
                    it.remember("signal", "dug");
                    it.follow("found", 2);
                } },
                #{ id: "leave", text: "Leave it", effect: |view, it| it.remember("signal", "left") }
            ]
        });
        scenario.define_event(#{
            id: "found", title: "Found", text: |view| `It was ${view.memory.signal}.`,
            options: [#{ id: "fine", text: "Fine", effect: |view, it| it.remember("signal", ()) }]
        });
        "#,
    );
    played.end_turn();
    played.answer("dig");
    assert_eq!(played.end_turn(), Vec::<String>::new());
    assert!(played.waiting().is_empty());
    played.end_turn();
    assert_eq!(played.only().scene.text, "It was dug.");
    played.answer("fine");
    let holder = played.world().nations().get(played.player).unwrap();
    assert!(holder.incidents().memory().all().is_empty());
}

#[test]
fn test_an_event_is_asked_about_a_division_and_what_it_prints_is_logged() {
    let mut played = Played::new(
        r#"
        scenario.define_event(#{
            id: "unpaid", about: "unit", title: |view, unit| `Trouble in ${unit.template}`, text: "They grumble.",
            trigger: |view, unit| { print(`asked about ${unit.template}`); now() },
            options: [#{ id: "fine", text: "Fine", effect: |view, unit, it| it.companies(unit, -1) }]
        });
        "#,
    );
    let unit = played.unit;
    assert_eq!(played.end_turn(), ["asked about infantry_division"]);
    assert_eq!(played.only().subject, Subject::Unit(unit));
    assert_eq!(played.only().scene.title, "Trouble in infantry_division");
    let lost = Consequence::Companies { unit, change: -1 };
    assert_eq!(played.answer("fine"), [lost]);
}

#[test]
fn test_functions_of_the_scenario_can_be_called_from_an_event() {
    let mut played = Played::new(
        r#"
        const PRICE = 120;
        fn half(amount) { amount / 2 }
        scenario.define_event(#{
            id: "a", title: "A", text: "It is.", trigger: |view| now(),
            options: [
                #{ id: "pay", text: "Pay", cost: |view| #{ credits: half(PRICE) } },
                #{ id: "fine", text: "Fine" }
            ]
        });
        "#,
    );
    let logged = played.end_turn();
    // closures capture what is around them, and call what is next to them
    assert_eq!(logged, Vec::<String>::new());
    let cost = &played.only().scene.choices[0].cost;
    assert_eq!(*cost, [(Resource::Credits, 60)].into());
    assert!(played.player.index() > 0);
}

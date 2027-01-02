//! Events, as a scenario script defines them: when they come, what they say, and what each option does.

mod common;
#[path = "common/staged.rs"]
mod staged;

use std::collections::{BTreeMap, BTreeSet};

use asterra_core::{
    game::{
        ai::{ControllerSlot, stub_ai_for},
        commands::GameCommand,
        events::GameEvent,
        journal::TurnChanges,
        session::{GameSession, TurnRefusal},
        state::{World, WorldMut},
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

use common::{default_scenario, with_modules};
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
        Self::with(&engine, |_, _| {})
    }

    /// A game with the events of a scenario, `set_up` given the last word, with the player's nation.
    fn with(engine: &ScriptEngine, set_up: impl FnOnce(&mut World, NationId)) -> Self {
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
                (Resource::Metals, 100),
                (Resource::Food, 200),
                (Resource::Water, 200),
                (Resource::SmallArms, 2_500),
            ],
            income: &[(Resource::Credits, 60)],
        };
        let game = staged_with(&PLAIN, rival, ours, |world, [_, player]| {
            world.set_incident_rules(table, Box::new(rules), SEED);
            set_up(world, player);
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

    /// Answer every event that waits, with the option of whoever makes no choice.
    fn answer_all(&mut self) {
        let answers: Vec<GameCommand> = self
            .waiting()
            .iter()
            .map(|event| GameCommand::AnswerEvent {
                event: event.number,
                option: event.scene.default_choice().unwrap().id.clone(),
            })
            .collect();
        for answer in answers {
            // the one before may have done away with what the next was about
            let _ = self.session.submit(answer);
        }
        assert!(self.waiting().is_empty());
        self.session.drain_events();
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
                "info",
                SubjectKind::Nation,
                Coming::Sharing(named("daily")),
                None
            ),
            (
                "refugees",
                "info",
                SubjectKind::Settlement,
                Coming::After(HappeningKind::SettlementTaken),
                None
            ),
            ("riot", "info", SubjectKind::Nation, Coming::Called, None),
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

/// What the default AI answers an event of this kind, with the log of the turn it happened on and of the next.
fn answered_by_the_ai(options: &str) -> (Vec<String>, Vec<String>) {
    let engine = load(&format!(
        r#"
        scenario.define_event(#{{
            id: "asked", about: "settlement", title: "Asked", text: "What now?", trigger: |view, city| now(),
            options: [{options}]
        }});
        "#
    ));
    let engine = engine.expect("the event loads");
    let (table, rules) = engine.scenario().unwrap().incidents().unwrap();
    let ours = Side {
        towns: &[(3, 5, SettlementStage::Town, 2_000)],
        units: &[("infantry_division", 4, 5)],
        stock: &[
            (Resource::Credits, 400),
            (Resource::Metals, 100),
            (Resource::Food, 200),
            (Resource::Water, 200),
        ],
        income: WELL_OFF,
    };
    // it happens to the player too, whose every option has to make sense
    let theirs = Side {
        towns: &[(24, 5, SettlementStage::Town, 800)],
        units: &[("infantry_division", 23, 5)],
        ..Side::default()
    };
    let mut game = staged_with(&PLAIN, ours, theirs, |world, _| {
        world.set_incident_rules(table, Box::new(rules), SEED);
    });
    let mut logged = Vec::new();
    for _ in 0..2 {
        let player = game.session.local_player();
        let holder = game.session.world().nations().get(player).unwrap();
        let waiting = holder.incidents().waiting().iter();
        let waiting: Vec<u32> = waiting.map(|event| event.number).collect();
        for event in waiting {
            let option = "nothing".to_string();
            let answer = GameCommand::AnswerEvent { event, option };
            game.session.submit(answer).expect("everyone can");
        }
        game.session.begin_turn().expect("nothing waits");
        while !matches!(
            game.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        let events = game.session.drain_events().into_iter();
        logged.extend(events.filter_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message),
            GameEvent::CommandRejected { reason, .. } => Some(format!("refused: {reason}")),
            _ => None,
        }));
    }
    let ordered = game.session.command_log().iter();
    let answers = ordered.filter_map(|logged| match &logged.command {
        GameCommand::AnswerEvent { option, .. } if logged.nation == game.ai => Some(option.clone()),
        _ => None,
    });
    (answers.collect(), logged)
}

#[test]
fn test_the_default_ai_answers_with_what_is_worth_the_most_to_it() {
    let nothing = r#"#{ id: "nothing", text: "Do nothing" }"#;
    let option = |id: &str, more: &str, does: &str| {
        format!(
            r#"#{{ id: "{id}", text: "So be it", {more} effect: |view, city, it| {{ {does} }} }}"#
        )
    };
    let cases = [
        // what it gains, and what it does not lose
        (
            "gain",
            vec![option("gain", "", "it.gain(#{ credits: 20 })")],
        ),
        (
            "nothing",
            vec![option("lose", "", "it.lose(#{ credits: 20 })")],
        ),
        // metals are worth 4 credits each, by the default market
        (
            "metals",
            vec![
                option("credits", "", "it.gain(#{ credits: 100 })"),
                option("metals", "", "it.gain(#{ metals: 30 })"),
            ],
        ),
        // what it pays for more than it is worth, or with what it has to live on
        (
            "nothing",
            vec![option(
                "dear",
                "cost: #{ credits: 50 },",
                "it.gain(#{ metals: 5 })",
            )],
        ),
        (
            "nothing",
            vec![option(
                "all",
                "cost: |view, city| #{ credits: if view.stockpile.credits > 100 { view.stockpile.credits - 5 } else { 9 } },",
                "it.gain(#{ metals: 300 })",
            )],
        ),
        (
            "fair",
            vec![option(
                "fair",
                "cost: #{ credits: 50 },",
                "it.gain(#{ metals: 30 })",
            )],
        ),
        (
            "nothing",
            vec![option(
                "closed",
                "when: |view, city| \"no\",",
                "it.gain(#{ metals: 30 })",
            )],
        ),
        // the odds count
        (
            "nothing",
            vec![option(
                "bet",
                "",
                "it.chance(40, |it| it.people(city, 100), |it| it.people(city, -100))",
            )],
        ),
        (
            "bet",
            vec![option(
                "bet",
                "",
                "it.chance(60, |it| it.people(city, 100), |it| it.people(city, -100))",
            )],
        ),
        // and for how long
        (
            "long",
            vec![
                option(
                    "short",
                    "",
                    "it.effects(city, 2, #{ production: #{ metals: percent(20) } })",
                ),
                option(
                    "long",
                    "",
                    "it.effects(10, #{ production: #{ metals: percent(20) } })",
                ),
            ],
        ),
        (
            "nothing",
            vec![option(
                "dearer",
                "",
                "it.effects(city, 5, #{ cost: percent(20) })",
            )],
        ),
        // its divisions
        (
            "unit",
            vec![option(
                "unit",
                "cost: #{ credits: 150 },",
                "it.unit(city, \"infantry_division\")",
            )],
        ),
        (
            "nothing",
            vec![option("blood", "", "it.companies(view.units[0], -1)")],
        ),
    ];
    for (expected, mut options) in cases {
        options.push(nothing.to_string());
        let options = options.join(", ");
        let (answers, logged) = answered_by_the_ai(&options);
        assert_eq!(
            answers.first().map(String::as_str),
            Some(expected),
            "{options}: {logged:?}"
        );
        assert_eq!(logged, Vec::<String>::new(), "{options}");
    }
}

#[test]
fn test_an_ai_is_told_of_an_event_what_its_player_would_be() {
    // plays a turn by answering what it is told
    let ai = ScriptSource::new(
        "answers",
        ScriptKind::Ai,
        r#"
        fn plan(view, orders, rng) {
            for event in view.events {
                let first = event.options[0];
                print(`${event.event} ${event.id} "${event.title}" ${event.about} ${event.settlement == view.settlements[0].id}`);
                print(`${first.id} "${first.text}" ${first.cost.credits} ${first.closed}`);
                for consequence in first.does {
                    print(consequence.to_json());
                }
                print(event.options[1].closed);
                orders.answer(event.event, first.id);
            }
        }
        "#,
    );
    let events = ScriptSource::new(
        "under_test",
        ScriptKind::Scenario,
        format!(
            r#"
            scenario.define_event(#{{
                id: "asked", about: "settlement", title: "Asked", text: "What now?", trigger: |view, city| now(),
                options: [
                    #{{ id: "all", text: "All of it", cost: #{{ credits: 5 }}, effect: |view, city, it| {{
                        it.gain(#{{ credits: 5 }});
                        it.people(city, percent(-10));
                        it.effects(3, #{{ taxes: percent(5) }});
                        it.chance(30, |it| it.research(2), |it| it.unknown(|it| it.lose(#{{ credits: 9 }})));
                        it.remember("secret", 3);
                        it.follow("asked", 4);
                    }} }},
                    #{{ id: "no", text: "No", when: |view, city| "Not today" }},
                    #{{ id: "nothing", text: "Nothing" }}
                ]
            }});
            {HOOKS}
            "#
        ),
    );
    let engine = ScriptEngine::load(&[events, ai]).expect("they load");
    let (table, rules) = engine.scenario().unwrap().incidents().unwrap();
    let side = |towns| Side {
        towns,
        stock: WELL_OFF,
        ..Side::default()
    };
    let ours = side(&[(3, 5, SettlementStage::Town, 2_000)]);
    let theirs = side(&[(24, 5, SettlementStage::Town, 800)]);
    let mut game = staged_with(&PLAIN, ours, theirs, |world, _| {
        world.set_incident_rules(table, Box::new(rules), SEED);
    });
    let controller = engine.controller_for(game.ai, SEED).expect("there is one");
    let player = game.session.local_player();
    let slot = ControllerSlot::Ai(Box::new(controller));
    game.session.set_controller(game.ai, slot);
    game.session
        .set_controller(player, stub_ai_for(SEED, player));
    let mut logged = Vec::new();
    for _ in 0..2 {
        game.session.begin_turn().expect("nothing waits");
        while !matches!(
            game.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        logged.extend(
            game.session
                .drain_events()
                .into_iter()
                .filter_map(|event| match event {
                    GameEvent::ControllerLog {
                        nation, message, ..
                    } if nation == game.ai => Some(message),
                    _ => None,
                }),
        );
    }
    assert_eq!(
        logged,
        [
            r#"1 asked "Asked" settlement true"#,
            r#"all "All of it" 5 "#,
            r#"{"amount":5,"kind":"gain","lost":0,"resource":"credits"}"#,
            // a share of its people is so many of them by now
            r#"{"change":-200,"kind":"people","settlement":0}"#,
            r#"{"effects":[{"figure":"taxes","of":null,"percent":5,"units":0}],"kind":"effects","settlement":null,"turns":3}"#,
            // there is nothing to learn in this game, and what is unknown stays so
            r#"{"kind":"chance","otherwise":[{"kind":"unknown"}],"percent":30,"then":[{"kind":"research","lost":2,"points":0}]}"#,
            // not a word of what is remembered
            r#"{"kind":"follow","turns":4}"#,
            "Not today",
        ]
    );
}

/// The default scenario's events, in a game where settlements have mayors and the player's are poor at paying its
/// division, and where raiders have no lair yet. One of them is to happen on the first turn.
fn default_events(expected: Option<(&SimulationID, SubjectKind)>, memory: &str) -> Played {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("it loads");
    let scenario = engine.scenario().unwrap();
    Played::with(&engine, |world, player| {
        world.set_cultures(scenario.cultures().cloned(), SEED);
        for defined in scenario.traits() {
            world.register_trait(defined.clone());
        }
        world.set_mayor_rules(scenario.mayor_rules().expect("it has mayors"), SEED);
        // what the stage has goes without raiders, and all they come with is only in theirs
        for template in scenario.unit_templates() {
            world.register_unit_template(template);
        }
        for template in scenario.building_templates() {
            world.register_building_template(template);
        }
        let (rules, pace) = scenario.raiders().expect("it has raiders");
        world.set_raider_rules(rules, Box::new(pace), SEED);
        for raiders in scenario.raider_nations() {
            world.register_nation(raiders);
        }
        let mut towns = world.settlements().iter();
        let town = towns.find(|(_, town)| town.owner() == player);
        let town = town.expect("a town").0;
        drop(towns);
        let unit = world.units().iter().next().expect("a division").0;
        let mut changes = TurnChanges::new();
        let culture = scenario.cultures().next().map(|culture| culture.id.clone());
        let mut gate = WorldMut::new(world, &mut changes);
        gate.nation_mut(player).unwrap().set_culture(culture);
        gate.replace_mayor(town);
        let incidents = gate.nation_mut(player).unwrap().incidents_mut();
        let memory = Plain::Text(memory.to_string());
        let kept = incidents.memory_mut().keep("signal".to_string(), memory);
        kept.expect("there is room");
        if let Some((id, about)) = expected {
            let subject = match about {
                SubjectKind::Nation => Subject::Nation,
                SubjectKind::Settlement => Subject::Settlement(town),
                SubjectKind::Unit => Subject::Unit(unit),
            };
            incidents.expect(id.clone(), subject, 1);
        }
    })
}

/// Everything a list of consequences may turn out to be.
fn outcomes(list: &[Consequence]) -> Vec<Vec<Consequence>> {
    let mut all = vec![Vec::new()];
    for consequence in list {
        let ways = match consequence {
            Consequence::Chance {
                then, otherwise, ..
            } => [outcomes(then), outcomes(otherwise)].concat(),
            Consequence::Unknown(list) => outcomes(list),
            plain => vec![vec![plain.clone()]],
        };
        all = all
            .iter()
            .flat_map(|so_far| {
                ways.iter()
                    .map(move |way| [so_far.clone(), way.clone()].concat())
            })
            .collect();
    }
    all
}

#[test]
fn test_every_default_event_does_what_it_shows_whichever_option_is_chosen() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).unwrap();
    let (table, _) = engine.scenario().unwrap().incidents().unwrap();
    assert_eq!(table.iter().count(), 13);
    for incident in table.iter() {
        let name = incident.id.name();
        for memory in ["listened", "dug"] {
            let mut options = 1;
            let mut place = 0;
            while place < options {
                let mut played = default_events(Some((&incident.id, incident.about)), memory);
                assert_eq!(played.end_turn(), Vec::<String>::new(), "{name}");
                let player = played.player;
                let mut waiting = played.waiting().iter();
                let event = waiting.find(|event| event.incident == incident.id);
                let event = event
                    .unwrap_or_else(|| panic!("{name} did not happen"))
                    .clone();
                let scene = &event.scene;
                assert!(!scene.title.is_empty() && !scene.text.is_empty(), "{name}");
                options = scene.choices.len();
                let choice = &scene.choices[place];
                let what = format!("{name}, {}", choice.id);
                let foreseen = event.foreseen(played.world(), player).swap_remove(place);
                let answer = GameCommand::AnswerEvent {
                    event: event.number,
                    option: choice.id.clone(),
                };
                place += 1;
                if choice.closed.is_some() {
                    assert!(played.session.submit(answer).is_err(), "{what}");
                    continue;
                }
                let stock = |played: &Played| {
                    let holder = played.world().nations().get(player).unwrap();
                    let held =
                        Resource::ALL.map(|of| i64::from(holder.resources().quantity_of(of)));
                    Resource::ALL
                        .into_iter()
                        .zip(held)
                        .collect::<BTreeMap<_, _>>()
                };
                let mut expected = stock(&played);
                let submitted = played.session.submit(answer);
                submitted.unwrap_or_else(|refusal| panic!("{what}: {refusal}"));
                let events = played.session.drain_events().into_iter();
                let mut came = events.filter_map(|event| match event {
                    GameEvent::IncidentAnswered { came, .. } => Some(came),
                    _ => None,
                });
                let came = came.next().expect("it is told");
                assert!(
                    outcomes(&foreseen).contains(&came),
                    "{what}: {came:?} came of {foreseen:?}"
                );
                for (&resource, &amount) in &choice.cost {
                    *expected.get_mut(&resource).unwrap() -= i64::from(amount);
                }
                for consequence in &came {
                    match *consequence {
                        Consequence::Gain {
                            resource, amount, ..
                        } => *expected.get_mut(&resource).unwrap() += i64::from(amount),
                        Consequence::Lose { resource, amount } => {
                            *expected.get_mut(&resource).unwrap() -= i64::from(amount);
                        }
                        _ => {}
                    }
                }
                assert_eq!(stock(&played), expected, "{what}");
                // and the game goes on, with whatever lasts and follows
                for _ in 0..3 {
                    played.answer_all();
                    assert_eq!(played.end_turn(), Vec::<String>::new(), "{what}");
                }
            }
        }
    }
}

#[test]
fn test_default_events_come_by_themselves_and_none_of_their_triggers_fails() {
    let mut played = default_events(None, "");
    let mut came = BTreeSet::new();
    for _ in 0..80 {
        assert_eq!(played.end_turn(), Vec::<String>::new());
        let waiting = played.waiting().iter();
        came.extend(waiting.map(|event| event.incident.name().to_string()));
        played.answer_all();
    }
    // a small nation where little is done: still, something happens
    assert!(came.len() >= 4, "{came:?}");
}

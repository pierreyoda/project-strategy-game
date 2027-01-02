//! Experience, as scenarios define it, and what the default one makes of it.

mod common;

use asterra_core::simulation::{
    experience::{
        Bonuses, Deed, Endurance, Engagement, ExperienceRules, Fighter, Find, Tiers, Toll,
    },
    ids::SimulationID,
    settlements::SettlementStage,
};
use asterra_scripting::{ScriptEngine, ScriptKind, ScriptSource, ScriptedExperienceRules};

use common::{default_scenario, with_modules};

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

/// A scenario that says `define` of experience, with `hooks`.
fn scenario(define: &str, hooks: &str) -> ScriptSource {
    let source = format!(
        r#"
        {define}
        fn nation(slot) {{ #{{ definition: "us", name: "Us" }} }}
        fn starting_units(slot, view, rng) {{ [] }}
        {hooks}
        "#
    );
    ScriptSource::new("test", ScriptKind::Scenario, source)
}

const TIERS: &str = r#"
    scenario.define_experience(#{ tiers: [
        #{ id: "raw", name: "Raw", from: 0 },
        #{ id: "old", name: "Old hands", from: 7, chevrons: 2,
           bonuses: #{ attack: 2, defence: 1, recovery: 3, movement: 4, sight: 5, overruns: 60,
                       digs_in_at_once: true, shortage: #{ no_attack: 1, suppressed: 2, losing: 3 } } }
    ] });
"#;

const HOOKS: &str = r#"
    fn earned(division, deed) { 3 }
    fn reinforced(division) { division.experience - 1 }
"#;

fn load(define: &str, hooks: &str) -> Result<ScriptEngine, String> {
    ScriptEngine::load(&[scenario(define, hooks)]).map_err(|error| error.to_string())
}

fn experience(define: &str, hooks: &str) -> Option<(Tiers, ScriptedExperienceRules)> {
    let engine = load(define, hooks).expect("it loads");
    engine.scenario().expect("there is one").experience()
}

fn failure(define: &str, hooks: &str) -> String {
    match load(define, hooks) {
        Err(error) => error,
        Ok(_) => panic!("expected a refusal, it went through: {define}"),
    }
}

/// A division of eight companies, six of which are left.
fn division(unit: &str, experience: u32) -> Fighter {
    Fighter {
        template: named(unit),
        is_raider: false,
        experience,
        tier: "raw".to_string(),
        companies: 6,
        most: 8,
    }
}

fn band() -> Fighter {
    Fighter {
        is_raider: true,
        ..division("bandit_band", 0)
    }
}

fn cost(lost: u8, suppressed: u8) -> Toll {
    Toll {
        lost,
        suppressed,
        ..Toll::default()
    }
}

/// An attack at even odds that did nothing to either.
fn attack() -> Engagement {
    Engagement {
        attacking: true,
        odds: 0,
        enemy: division("infantry_division", 0),
        own: Toll::default(),
        other: Toll::default(),
        helped_by: 0,
    }
}

#[test]
fn test_a_scenario_defines_tiers() {
    let (tiers, _) = experience(TIERS, HOOKS).expect("it has experience");
    let told: Vec<_> = tiers
        .iter()
        .map(|tier| {
            (
                tier.id.as_str(),
                tier.name.as_str(),
                tier.from,
                tier.chevrons,
            )
        })
        .collect();
    assert_eq!(told, [("raw", "Raw", 0, 0), ("old", "Old hands", 7, 2)]);
    assert_eq!(tiers.bonuses_at(6), Bonuses::default());
    let given = Bonuses {
        attack: 2,
        defence: 1,
        recovery: 3,
        movement: 4,
        sight: 5,
        overruns: 60,
        digs_in_at_once: true,
        shortage: Endurance {
            no_attack: 1,
            suppressed: 2,
            losing: 3,
        },
    };
    assert_eq!(tiers.bonuses_at(7), given);
}

#[test]
fn test_a_scenario_without_experience_needs_no_rule_for_it() {
    assert!(experience("", "").is_none());
    for missing in ["earned(division, deed)", "reinforced(division)"] {
        let hooks = HOOKS.replace(&format!("fn {missing}"), "fn other(it)");
        let told = failure(TIERS, &hooks);
        assert!(
            told.contains(&format!("does not declare `fn {missing}`")),
            "{told}"
        );
    }
}

#[test]
fn test_tiers_that_make_no_sense_are_refused() {
    let twice = TIERS.repeat(2);
    let changed = |from: &str, to: &str| {
        assert!(TIERS.contains(from), "{from}");
        TIERS.replace(from, to)
    };
    for (define, expected) in [
        (twice, "experience is defined twice"),
        (
            "scenario.define_experience(#{ tiers: [] });".to_string(),
            "experience has no tiers",
        ),
        (
            changed("from: 0", "from: 3"),
            "units start in the first tier, `raw`, so it is from 0 experience, not 3",
        ),
        (
            changed("chevrons: 2", "chevrons: 6"),
            "the tier `old` has a `chevrons` of 6; it goes up to 5",
        ),
        (
            changed("attack: 2", "attack: 13"),
            "what the tier `old` gives has a `attack` of 13; it goes up to 12",
        ),
        (
            changed("overruns: 60", "overruns: 101"),
            "what the tier `old` gives has a `overruns` of 101; it goes up to 100",
        ),
        (changed("attack: 2", "atack: 2"), "atack"),
        (changed("losing: 3", "loosing: 3"), "loosing"),
    ] {
        let told = failure(&define, HOOKS);
        assert!(told.contains(expected), "{told}");
    }
}

#[test]
fn test_the_rules_are_told_all_there_is_to_know_of_a_deed() {
    // what they are handed is what they refuse with
    let told = r#"
        fn earned(division, deed) { throw `${division} ${deed}`; }
        fn reinforced(division) { throw `${division}`; }
    "#;
    let (_, rules) = experience(TIERS, told).expect("it has experience");
    let guard = division("guard", 5);
    let of_guard = r#"#{"companies": 6, "experience": 5, "most": 8, "raider": false, "tier": "raw", "unit": "guard"}"#;
    let of_band = r#"#{"companies": 6, "experience": 0, "most": 8, "raider": true, "tier": "raw", "unit": "bandit_band"}"#;
    assert_eq!(rules.reinforced(&guard), Err(of_guard.to_string()));

    let fought = Engagement {
        odds: -2,
        enemy: band(),
        own: cost(1, 2),
        other: Toll {
            destroyed: true,
            fell_back: true,
            cornered: true,
            ..cost(3, 4)
        },
        helped_by: 2,
        ..attack()
    };
    let own = r#"#{"cornered": false, "destroyed": false, "fell_back": false, "lost": 1, "suppressed": 2}"#;
    let other =
        r#"#{"cornered": true, "destroyed": true, "fell_back": true, "lost": 3, "suppressed": 4}"#;
    for (deed, expected) in [
        (
            Deed::Fought(fought),
            format!(
                r#"#{{"attacking": true, "did": "fought", "enemy": {of_band}, "helped_by": 2, "odds": -2, "other": {other}, "own": {own}}}"#
            ),
        ),
        (
            Deed::HelpedDestroy {
                enemy: band(),
                others: 1,
            },
            format!(r#"#{{"did": "helped_destroy", "enemy": {of_band}, "others": 1}}"#),
        ),
        (
            Deed::TookSettlement {
                stage: SettlementStage::Town,
                capital: true,
            },
            r#"#{"capital": true, "did": "took_settlement", "stage": "town"}"#.to_string(),
        ),
        (
            Deed::TookOutpost {
                template: named("fort"),
                level: 2,
            },
            r#"#{"did": "took_outpost", "level": 2, "outpost": "fort"}"#.to_string(),
        ),
        (
            Deed::ClearedLair {
                raiders: named("bandits"),
                level: 3,
            },
            r#"#{"did": "cleared_lair", "level": 3, "raiders": "bandits"}"#.to_string(),
        ),
        (
            Deed::Found(Find::Lair),
            r#"#{"did": "found", "what": "lair"}"#.to_string(),
        ),
    ] {
        let told = rules.earned(&guard, &deed);
        assert_eq!(told, Err(format!("{of_guard} {expected}")));
    }
}

#[test]
fn test_an_answer_that_is_no_experience_is_refused() {
    let answering = |answer: &str| {
        let hooks = format!(
            "fn earned(division, deed) {{ {answer} }}\nfn reinforced(division) {{ {answer} }}"
        );
        let (_, rules) = experience(TIERS, &hooks).expect("it has experience");
        let guard = division("guard", 5);
        let deed = Deed::Found(Find::Lair);
        (rules.earned(&guard, &deed), rules.reinforced(&guard))
    };
    assert_eq!(answering("12"), (Ok(12), Ok(12)));
    let (earned, reinforced) = answering("-1");
    for told in [earned, reinforced] {
        let told = told.expect_err("nobody has less than none");
        assert!(told.contains("there is no experience like -1"), "{told}");
    }
    let (earned, _) = answering(r#""a lot""#);
    let told = earned.expect_err("it is no number");
    assert!(
        told.contains("`fn earned(division, deed)` must return a whole number, not"),
        "{told}"
    );
}

fn default_experience() -> (Tiers, ScriptedExperienceRules) {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("it loads");
    let scenario = engine.scenario().expect("there is one");
    scenario.experience().expect("it has experience")
}

#[test]
fn test_the_default_tiers() {
    let (tiers, _) = default_experience();
    let told: Vec<_> = tiers
        .iter()
        .map(|tier| {
            let given = tier.bonuses;
            let odds = (given.attack, given.defence);
            (tier.name.as_str(), tier.from, tier.chevrons, odds)
        })
        .collect();
    assert_eq!(
        told,
        [
            ("Green", 0, 0, (0, 0)),
            ("Hardened", 30, 1, (1, 0)),
            ("Veteran", 80, 2, (2, 1)),
            ("Elite", 160, 3, (3, 1)),
        ]
    );
    // more would have a division that is dug in in a city stand there for good: see `experience.rhai`
    assert!(tiers.iter().all(|tier| tier.bonuses.defence <= 1));
    let [hardened, veteran, elite] = [30, 80, 160].map(|from| tiers.bonuses_at(from));
    assert_eq!(
        [hardened, veteran, elite].map(|given| given.recovery),
        [1; 3]
    );
    let at_once = [hardened, veteran, elite].map(|given| given.digs_in_at_once);
    assert_eq!(at_once, [false, true, true]);
    assert_eq!((elite.movement, elite.overruns), (1, 30));
}

#[test]
fn test_what_fights_teach_by_default() {
    let (_, rules) = default_experience();
    let learned = |fight: Engagement| {
        let infantry = division("infantry_division", 0);
        rules.earned(&infantry, &Deed::Fought(fight)).unwrap()
    };
    let driven_off = Toll {
        fell_back: true,
        ..cost(1, 0)
    };
    let gone = Toll {
        destroyed: true,
        ..cost(2, 0)
    };
    // 4 a company destroyed, 2 one suppressed and 2 one lost
    let trade = Engagement {
        own: cost(1, 0),
        other: cost(1, 3),
        ..attack()
    };
    assert_eq!(learned(trade.clone()), 12);
    let pushed = Engagement {
        other: driven_off,
        ..attack()
    };
    assert_eq!(learned(pushed.clone()), 8);
    let against_the_odds = Engagement {
        odds: -1,
        ..pushed.clone()
    };
    assert_eq!(learned(against_the_odds), 12);
    for (helped_by, expected) in [(0, 14), (1, 11), (2, 10), (9, 8)] {
        let kill = Engagement {
            other: gone,
            helped_by,
            ..attack()
        };
        assert_eq!(learned(kill), expected, "with {helped_by} more");
    }

    let defence = Engagement {
        attacking: false,
        ..attack()
    };
    assert_eq!(learned(defence.clone()), 4, "it held");
    let hard_pressed = Engagement {
        odds: 3,
        ..defence.clone()
    };
    assert_eq!(learned(hard_pressed), 8);
    let lost = Engagement {
        own: driven_off,
        other: cost(0, 1),
        ..defence
    };
    assert_eq!(learned(lost), 4, "and nothing for holding");

    let raiders = Engagement {
        enemy: band(),
        ..trade
    };
    assert_eq!(learned(raiders), 6, "raiders teach half as much");
}

#[test]
fn test_what_the_rest_teaches_by_default() {
    let (_, rules) = default_experience();
    let town = Deed::TookSettlement {
        stage: SettlementStage::Town,
        capital: false,
    };
    let fort = Deed::TookOutpost {
        template: named("fort"),
        level: 1,
    };
    let lair = Deed::ClearedLair {
        raiders: named("bandits"),
        level: 1,
    };
    let helped = |enemy, others| Deed::HelpedDestroy { enemy, others };
    let infantry = || division("infantry_division", 0);
    for (deed, infantry_learns, scouts_learn) in [
        (town, 20, 20),
        (fort, 8, 8),
        (lair, 20, 20),
        (helped(infantry(), 1), 3, 3),
        (helped(band(), 1), 1, 1),
        (Deed::Found(Find::Lair), 0, 6),
        (Deed::Found(Find::Settlement), 0, 6),
        (Deed::Found(Find::Outpost), 0, 0),
    ] {
        let learned = |unit: Fighter| rules.earned(&unit, &deed);
        assert_eq!(learned(infantry()), Ok(infantry_learns), "{deed:?}");
        assert_eq!(learned(division("recon_division", 0)), Ok(scouts_learn));
        assert_eq!(learned(band()), Ok(0), "raiders learn nothing");
    }
}

#[test]
fn test_recruits_dilute_experience_a_little_by_default() {
    let (tiers, rules) = default_experience();
    let left = |companies, experience| {
        let unit = Fighter {
            companies,
            ..division("infantry_division", experience)
        };
        rules.reinforced(&unit).unwrap()
    };
    assert_eq!(left(7, 160), 150, "a sixteenth for the last of eight");
    assert_eq!(left(4, 160), 144, "a tenth for the last of five");
    assert_eq!(left(1, 160), 120);
    assert_eq!(left(7, 0), 0);
    // an elite division that is made whole again out of three companies is still a veteran one
    let whole = (3..8).fold(200, |experience, companies| left(companies, experience));
    assert_eq!(tiers.at(whole).unwrap().id, "veteran");
}

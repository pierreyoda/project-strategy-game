//! Modules: scripts the others import.

use asterra_core::simulation::{
    districts::{DistrictRules, DistrictSite},
    ids::{EntityIndex, SettlementId},
    resources::Resource,
    settlements::SettlementStage,
};
use asterra_scripting::{ScriptEngine, ScriptError, ScriptKind, ScriptLimits, ScriptSource};

/// Hooks that answer something valid, for scripts that test anything but them.
const HOOKS: &str = r#"
    fn nation(slot) { #{ definition: `nation_${slot}`, name: names::numbered(slot) } }
    fn starting_units(slot, view, rng) { [] }
"#;
const NAMES: &str = "fn numbered(slot) {\n    `Nation ${slot + 1}`\n}";

fn module(name: &str, files: &[(&str, &str)]) -> ScriptSource {
    ScriptSource::new(name, ScriptKind::Module, files.iter().copied())
}

fn scenario(files: &[(&str, &str)]) -> ScriptSource {
    ScriptSource::new("under_test", ScriptKind::Scenario, files.iter().copied())
}

/// A scenario importing `common/names`, which is this file.
fn naming(names: &str) -> Result<ScriptEngine, ScriptError> {
    let source = format!("import \"common/names\" as names;\n{HOOKS}");
    ScriptEngine::load(&[
        module("common", &[("names.rhai", names)]),
        scenario(&[("scenario.rhai", &source)]),
    ])
}

fn name_of(engine: &ScriptEngine, slot: usize) -> Result<String, ScriptError> {
    let setup = engine.scenario().unwrap().nation(slot)?;
    Ok(setup.nation.name().to_string())
}

#[test]
fn test_a_hook_calls_the_modules_its_script_imports() {
    let engine = naming(NAMES).expect("loads");
    assert_eq!(name_of(&engine, 1).unwrap(), "Nation 2");
}

#[test]
fn test_a_module_is_what_the_game_was_given() {
    // as a client reloads scripts: the next game is started with the module as it is by then, and the one
    // in progress keeps its own
    let before = naming(NAMES).expect("loads");
    let after = naming("fn numbered(slot) { `Realm ${slot}` }").expect("loads");
    assert_eq!(name_of(&after, 1).unwrap(), "Realm 1");
    assert_eq!(name_of(&before, 1).unwrap(), "Nation 2");
}

#[test]
fn test_an_import_is_for_the_whole_script() {
    // the import is in one file, what uses it in another; at the top level as in a rule asked later on,
    // and through a module that imports one itself
    let engine = ScriptEngine::load(&[
        // whatever the order they are given in
        scenario(&[
            (
                "a.rhai",
                r#"import "common/names" as names; import "common/prices" as prices;"#,
            ),
            ("b.rhai", HOOKS),
            (
                "c.rhai",
                r#"
                scenario.define_storage(#{ oil: prices::twice(50) });
                fn district(settlement) {
                    #{ cost: #{ credits: prices::rising(settlement.districts) }, turns: 1 }
                }
                "#,
            ),
        ]),
        module(
            "common",
            &[
                ("names.rhai", NAMES),
                (
                    "prices.rhai",
                    r#"
                    import "maths/simple" as simple;
                    fn twice(amount) { simple::times(amount, 2) }
                    fn rising(owned) { 100 + twice(owned) }
                    "#,
                ),
            ],
        ),
        module("maths", &[("simple.rhai", "fn times(a, b) { a * b }")]),
    ])
    .expect("loads");
    assert_eq!(name_of(&engine, 0).unwrap(), "Nation 1");
    let scenario = engine.scenario().unwrap();
    assert_eq!(scenario.storage(), [(Resource::Oil, 100)].into());
    let site = DistrictSite {
        settlement: SettlementId::from_index(0),
        stage: SettlementStage::Town,
        capital: true,
        districts: 3,
        population: 6_000,
    };
    let terms = scenario.district_rules().unwrap().terms(&site).unwrap();
    assert_eq!(terms.cost, [(Resource::Credits, 106)].into());
}

#[test]
fn test_a_module_hands_functions_to_the_game_that_go_on_calling_its_own() {
    // the game calls them back, from outside of the module: what they call is found all the same - the module's own
    // functions, and those it imports - whether they are written on the spot or handed by name
    let engine = ScriptEngine::load(&[
        module(
            "common",
            &[(
                "names.rhai",
                r#"
                import "maths/simple" as simple;
                fn weight(number) { simple::times(number % 5, 10) }
                fn worth(number) { #{ weight: weight(number), size: 50 } }
                fn numbered(slot) {
                    let bonus = 7;
                    let spot = pick([3, 4, 5], (), 0, |number| #{ worth: weight(number) + bonus });
                    let named = pick([3, 4, 5], (), 0, worth);
                    `${spot.option}: ${spot.why}, ${named.option}: ${named.why}`
                }
                "#,
            )],
        ),
        module("maths", &[("simple.rhai", "fn times(a, b) { a * b }")]),
        scenario(&[(
            "scenario.rhai",
            // one of the same name, to be left alone
            &format!("import \"common/names\" as names;\nfn weight(number) {{ 0 }}\n{HOOKS}"),
        )]),
    ])
    .expect("loads");
    assert_eq!(
        name_of(&engine, 0).unwrap(),
        "4: worth 47 = 47.0%, 4: size 50 x weight 40 = 20.0%"
    );
    // and what goes wrong in one is told with its file
    let engine = naming(
        "fn numbered(slot) {\n    pick([1], (), 0, |number| #{\n        worth: number / 2.0\n    }).why\n}",
    )
    .expect("loads");
    let error = name_of(&engine, 0).unwrap_err().to_string();
    assert!(
        error.contains(
            "the score's `worth` has to be a whole number, not 0.5 (common/names.rhai, line 2, "
        ),
        "{error}"
    );
}

#[test]
fn test_an_import_of_nothing_is_refused_at_load() {
    for (source, expected) in [
        (
            r#"import "common/mop" as names;"#,
            "there is no module `common/mop`: there is common/names (top.rhai, line 1, position 1)",
        ),
        // in a function no hook has called yet
        (
            "\nfn later() {\n    import \"map\" as map;\n}",
            "there is no module `map`: there is common/names (top.rhai, line 3, position 5)",
        ),
        (
            "let which = \"names\";\nimport \"common/\" + which as names;",
            "an import names its module in full, like `import \"common/map\" as map;` (top.rhai, line 2, position 1)",
        ),
    ] {
        let result = ScriptEngine::load(&[
            module("common", &[("names.rhai", NAMES)]),
            scenario(&[("top.rhai", source), ("hooks.rhai", HOOKS)]),
        ]);
        let expected = ScriptError::Compile {
            script: "under_test".to_string(),
            message: expected.to_string(),
        };
        assert_eq!(result.err(), Some(expected), "{source}");
    }
}

#[test]
fn test_what_goes_wrong_in_a_module_is_told_with_its_file() {
    // as it is compiled
    let error = naming("fn numbered(slot) {\n    let\n}").err();
    let error = error.expect("refused").to_string();
    assert!(
        error.starts_with("script `common/names` does not compile: ")
            && error.ends_with("(common/names.rhai, line 3, position 1)"),
        "{error}"
    );
    // as it is run
    let error = naming("\nthrow \"no names\";").err();
    assert_eq!(
        error.expect("refused").to_string(),
        "script `common/names` failed: Runtime error: no names (common/names.rhai, line 2, position 1)"
    );
    // as it is called: the script that failed, and where
    let engine = naming("fn numbered(slot) {\n    slot.nope()\n}").expect("loads");
    let error = name_of(&engine, 0).unwrap_err().to_string();
    assert!(
        error.starts_with("script `under_test` failed: Function not found: nope (")
            && error.ends_with("(common/names.rhai, line 2, position 10)"),
        "{error}"
    );
    // and in a function of the script's own it is handed: not the module's fault
    let files = [(
        "scenario.rhai",
        r#"import "common/names" as names;
            fn nation(slot) {
                names::through(|one| one.nope())
            }
            fn starting_units(slot, view, rng) { [] }"#,
    )];
    let engine = ScriptEngine::load(&[
        module(
            "common",
            &[(
                "names.rhai",
                "\n\n\n\n\n\nfn through(filter) { filter.call(1) }",
            )],
        ),
        scenario(&files),
    ])
    .expect("loads");
    let error = name_of(&engine, 0).unwrap_err().to_string();
    assert!(
        error.contains("(scenario.rhai, line 3, position "),
        "{error}"
    );
}

#[test]
fn test_modules_that_never_end_are_refused() {
    let limits = ScriptLimits {
        runaway_operations: 10_000,
    };
    let endless = module("common", &[("names.rhai", "loop {}")]);
    assert_eq!(
        ScriptEngine::load_with(&[endless], limits).err(),
        Some(ScriptError::Runaway {
            script: "common/names".to_string(),
            operations: 10_000,
        })
    );
    // importing each other
    let error = ScriptEngine::load(&[module(
        "common",
        &[
            ("a.rhai", r#"import "common/b" as b;"#),
            ("b.rhai", r#"import "common/a" as a;"#),
        ],
    )])
    .err();
    let error = error.expect("refused").to_string();
    assert!(
        error.contains("`common/a`, which imports `common/b`, which imports `common/a` again"),
        "{error}"
    );
}

#[test]
fn test_a_module_there_is_two_of_is_refused() {
    let named = |file| module("common", &[(file, NAMES)]);
    let error = ScriptEngine::load(&[named("names.rhai"), named("names.rhai")]).err();
    assert_eq!(
        error.expect("refused").to_string(),
        "two module scripts are named `common`"
    );
    assert!(ScriptEngine::load(&[named("names.rhai"), named("map.rhai")]).is_ok());
}

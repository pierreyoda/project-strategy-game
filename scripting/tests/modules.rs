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

fn module(name: &str, source: &str) -> ScriptSource {
    ScriptSource::new(name, ScriptKind::Module, source)
}

fn scenario(source: &str) -> ScriptSource {
    ScriptSource::new("under_test", ScriptKind::Scenario, source)
}

/// A scenario importing `common/names`, which is this file.
fn naming(names: &str) -> Result<ScriptEngine, ScriptError> {
    let source = format!("import \"common/names\" as names;\n{HOOKS}");
    ScriptEngine::load(&[module("common/names", names), scenario(&source)])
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

/// A scenario that starts with `imports` and names its nations with what `named` comes to, along with a module that
/// imports another.
fn borrowing(imports: &str, named: &str) -> Result<ScriptEngine, ScriptError> {
    ScriptEngine::load(&[
        module("maths/simple", "fn times(a, b) { a * b }"),
        module(
            "common/names",
            "import \"maths/simple\" as simple;\nfn numbered(slot) { `Nation ${simple::times(slot, 2)}` }",
        ),
        scenario(&format!(
            "{imports}\nfn nation(slot) {{ #{{ definition: \"nation\", name: {named} }} }}\n\
             fn starting_units(slot, view, rng) {{ [] }}"
        )),
    ])
}

#[test]
fn test_a_script_that_uses_another_without_importing_it_is_refused_at_load() {
    const NAMES: &str = "import \"common/names\" as names;";
    let times = "`times` is not a function of this script but of `maths/simple`: that takes \
                 `import \"maths/simple\" as simple;`, and to call it `simple::times`";
    let numbered = "`numbered` is not a function of this script but of `common/names`: that takes \
                    `import \"common/names\" as names;`, and to call it `names::numbered`";
    let simple =
        "`simple` is nothing this script imports: that takes `import \"maths/simple\" as simple;`";
    for (imports, named, expected) in [
        ("", "times(slot, 2)", times),
        // imported, but it says no more where it has it from
        (NAMES, "numbered(slot)", numbered),
        // what a module imports is for that module
        (NAMES, "simple::times(slot, 2)", simple),
        ("", "simple::times(slot, 2)", simple),
        (
            "",
            "nowhere::times(slot, 2)",
            "`nowhere` is nothing this script imports",
        ),
        // in a closure, and handed by its name
        ("", "[slot].map(|one| times(one, 2))[0]", times),
        ("", "[slot].map(numbered)[0]", numbered),
    ] {
        let Some(ScriptError::Compile { script, message }) = borrowing(imports, named).err() else {
            panic!("{named} must be refused");
        };
        assert_eq!(script, "under_test");
        assert!(
            message.starts_with(expected) && message.contains(" (under_test.rhai, line 2, "),
            "{message}"
        );
    }

    // nor has a module anything of the script that imports it
    let source = format!("import \"common/names\" as names;\nfn helper() {{ 1 }}\n{HOOKS}");
    let error = ScriptEngine::load(&[
        module("common/names", "fn numbered(slot) { `${helper()}` }"),
        scenario(&source),
    ]);
    assert_eq!(
        error.err().expect("refused").to_string(),
        "script `common/names` does not compile: `helper` is not a function of this script but of `under_test`, \
         which is no module to import (common/names.rhai, line 1, position 24)"
    );
}

#[test]
fn test_a_script_has_no_function_called_like_one_of_the_games() {
    let error = naming("fn numbered(slot) { `${slot}` }\nfn never() { 1000 }").err();
    assert_eq!(
        error.expect("refused").to_string(),
        "script `common/names` does not compile: `never()` is one of the game's own functions: call this one \
         something else"
    );
    // but for one that takes something else
    naming("fn numbered(slot) { `${never(slot)}` }\nfn never(slot) { slot }").expect("loads");
}

#[test]
fn test_what_only_looks_like_a_function_of_another_script_is_let_through() {
    for (imports, named, expected) in [
        // its own of the same name, whatever the other one does
        ("fn times(a, b) { a + b }", "`${times(slot, 2)}`", "3"),
        // a variable, in a closure or not, and a parameter
        ("", "{ let times = slot; `${times}` }", "1"),
        (
            "",
            "{ let times = 5; [slot].map(|one| `${one + times}`)[0] }",
            "6",
        ),
        ("fn own(numbered) { numbered + 1 }", "`${own(slot)}`", "2"),
        ("", "[slot].map(|numbered| `${numbered}`)[0]", "1"),
        // a function of the game's
        ("", "`${offset(slot, 2) == offset(1, 2)}`", "true"),
    ] {
        let engine = borrowing(imports, named).unwrap_or_else(|error| panic!("{named}: {error}"));
        assert_eq!(name_of(&engine, 1).unwrap(), expected, "{named}");
    }
}

#[test]
fn test_an_import_is_for_the_whole_of_a_script() {
    // at the top level as in a rule asked later on, and through a module that imports one itself
    let source = format!(
        r#"
        import "common/names" as names;
        import "common/prices" as prices;
        {HOOKS}
        scenario.define_storage(#{{ oil: prices::twice(50) }});
        fn district(settlement) {{
            #{{ cost: #{{ credits: prices::rising(settlement.districts) }}, turns: 1 }}
        }}
        "#
    );
    let engine = ScriptEngine::load(&[
        // whatever the order they are given in
        scenario(&source),
        module("common/names", NAMES),
        module(
            "common/prices",
            r#"
            import "maths/simple" as simple;
            fn twice(amount) { simple::times(amount, 2) }
            fn rising(owned) { 100 + twice(owned) }
            "#,
        ),
        module("maths/simple", "fn times(a, b) { a * b }"),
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
            "common/names",
            r#"
                import "maths/simple" as simple;
                fn heft(number) { simple::times(number % 5, 10) }
                fn worth(number) { #{ heft: heft(number), size: 50 } }
                fn numbered(slot) {
                    let bonus = 7;
                    let spot = pick([3, 4, 5], (), 0, |number| #{ worth: heft(number) + bonus });
                    let named = pick([3, 4, 5], (), 0, worth);
                    `${spot.option}: ${spot.why}, ${named.option}: ${named.why}`
                }
            "#,
        ),
        module("maths/simple", "fn times(a, b) { a * b }"),
        // one of the same name, to be left alone
        scenario(&format!(
            "import \"common/names\" as names;\nfn heft(number) {{ 0 }}\n{HOOKS}"
        )),
    ])
    .expect("loads");
    assert_eq!(
        name_of(&engine, 0).unwrap(),
        "4: worth 47 = 47.0%, 4: heft 40 x size 50 = 20.0%"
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

/// Two modules and a scenario that each have a `score` and a `best` of their own, a nation of the scenario being named
/// with what `named` comes to.
fn namesakes(named: &str) -> Result<ScriptEngine, ScriptError> {
    let own = |bonus: u32| format!("fn score(x) {{ x + {bonus} }}\nfn best(x) {{ score(x) }}\n");
    let module = |name, bonus| {
        let calls = "fn each(xs) { xs.map(|x| score(x)) }\nfn named(xs) { xs.map(best) }\n\
                     fn over(f) { f.call(score(0)) }\nfn given() { |x| best(x) }";
        module(name, &(own(bonus) + calls))
    };
    ScriptEngine::load(&[
        module("common/first", 1),
        module("common/second", 100),
        scenario(&format!(
            "import \"common/first\" as first;\nimport \"common/second\" as second;\n{}\
             fn starting_units(slot, view, rng) {{ [] }}\n\
             fn nation(slot) {{ #{{ definition: \"nation\", name: {named} }} }}",
            own(10_000)
        )),
    ])
}

#[test]
fn test_a_script_calls_its_own_functions_whatever_others_have_of_the_same_name() {
    for (named, expected) in [
        (
            "`${first::best(0)} ${second::best(0)} ${best(0)}`",
            "1 100 10000",
        ),
        // Rhai remembers what a name was found to be from the second call on
        (
            "`${first::best(0)} ${first::best(0)} ${second::best(0)} ${second::best(0)}`",
            "1 1 100 100",
        ),
        (
            "`${second::best(0)} ${second::best(0)} ${first::best(0)} ${best(0)}`",
            "100 100 1 10000",
        ),
        (
            "`${best(0)} ${best(0)} ${first::best(0)} ${best(0)} ${second::best(0)}`",
            "10000 10000 1 10000 100",
        ),
        // called back by the engine
        (
            "`${first::each([0, 0])} ${second::each([0, 0])} ${[0, 0].map(|x| best(x))}`",
            "[1, 1] [100, 100] [10000, 10000]",
        ),
        (
            "`${first::named([0, 0])} ${second::named([0, 0])} ${[0, 0].map(best)}`",
            "[1, 1] [100, 100] [10000, 10000]",
        ),
        // a closure handed to a module, or by one, is of the script it is written in
        (
            "`${first::over(|x| best(x))} ${first::over(|x| best(x))} ${second::over(|x| best(x))}`",
            "10001 10001 10100",
        ),
        (
            "`${first::given().call(0)} ${second::over(first::given())} ${best(0)}`",
            "1 101 10000",
        ),
    ] {
        let engine = namesakes(named).unwrap_or_else(|error| panic!("{named}: {error}"));
        assert_eq!(name_of(&engine, 0).unwrap(), expected, "{named}");
    }
}

#[test]
fn test_a_function_handed_over_by_its_name_is_refused_at_load() {
    // it would call the functions of the script it ends up in
    let best = "`best` is handed over by its name, and would call the functions of the script it ends up in: hand \
                over `|x| best(x)`";
    let by_name = "`Fn` leaves the function to be found by its name in whatever script calls it: hand over a \
                   closure, like `|x| f(x)`";
    for (named, expected) in [
        ("first::over(best)", best),
        ("{ let f = best; first::over(f) }", best),
        ("{ let kept = #{ f: best }; first::over(kept.f) }", best),
        ("[0].map(|x| first::over(best))[0]", best),
        ("first::over(best.curry())", best),
        ("first::over(#{ f: best })", best),
        ("first::over(Fn(\"best\"))", by_name),
        ("{ let name = \"best\"; first::over(Fn(name)) }", by_name),
    ] {
        let Some(ScriptError::Compile { script, message }) = namesakes(named).err() else {
            panic!("{named} must be refused");
        };
        assert_eq!(script, "under_test");
        let place = " (under_test.rhai, line 6, ";
        assert!(
            message.starts_with(&format!("{expected}{place}")),
            "{named}: {message}"
        );
    }
}

#[test]
fn test_an_import_of_nothing_is_refused_at_load() {
    for (source, expected) in [
        (
            r#"import "common/mop" as names;"#,
            "there is no module `common/mop`: there is common/map, common/names (under_test.rhai, line 1, position 1)",
        ),
        // in a function no hook has called yet; and those it may have meant
        (
            "\nfn later() {\n    import \"map\" as map;\n}",
            "there is no module `map`: there is common/map (under_test.rhai, line 3, position 5)",
        ),
        (
            "let which = \"names\";\nimport \"common/\" + which as names;",
            "an import names its module in full, like `import \"common/map\" as map;` (under_test.rhai, line 2, position 1)",
        ),
        // what the game calls is not there for the others
        (
            r#"import "under_test" as myself;"#,
            "there is no module `under_test`: there is common/map, common/names (under_test.rhai, line 1, position 1)",
        ),
    ] {
        let result = ScriptEngine::load(&[
            module("common/names", NAMES),
            module("common/map", ""),
            scenario(&format!("{source}\n{HOOKS}")),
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
            && error.ends_with("(common/names.rhai, line 2, position 8)"),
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
    let engine = ScriptEngine::load(&[
        module(
            "common/names",
            "\n\n\n\n\n\nfn through(filter) { filter.call(1) }",
        ),
        scenario(
            r#"import "common/names" as names;
            fn nation(slot) {
                names::through(|one| one.nope())
            }
            fn starting_units(slot, view, rng) { [] }"#,
        ),
    ])
    .expect("loads");
    let error = name_of(&engine, 0).unwrap_err().to_string();
    assert!(
        error.contains("(under_test.rhai, line 3, position "),
        "{error}"
    );
}

#[test]
fn test_modules_that_never_end_are_refused() {
    let limits = ScriptLimits {
        runaway_operations: 10_000,
    };
    let endless = module("common/names", "loop {}");
    assert_eq!(
        ScriptEngine::load_with(&[endless], limits).err(),
        Some(ScriptError::Runaway {
            script: "common/names".to_string(),
            operations: 10_000,
        })
    );
    // importing each other
    let error = ScriptEngine::load(&[
        module("common/a", r#"import "common/b" as b;"#),
        module("common/b", r#"import "common/a" as a;"#),
    ])
    .err();
    let error = error.expect("refused").to_string();
    assert!(
        error.contains("`common/a`, which imports `common/b`, which imports `common/a` again"),
        "{error}"
    );
}

#[test]
fn test_a_module_there_is_two_of_is_refused() {
    let named = |name| module(name, NAMES);
    let error = ScriptEngine::load(&[named("common/names"), named("common/names")]).err();
    assert_eq!(
        error.expect("refused").to_string(),
        "two module scripts are named `common/names`"
    );
    assert!(ScriptEngine::load(&[named("common/names"), named("other/names")]).is_ok());
}

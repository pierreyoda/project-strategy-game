//! The default scripts, as files: what the client bundles is what the tests are run with.

mod common;

use std::{collections::BTreeMap, fs, path::Path};

use asterra_scripting::ScriptEngine;

use common::{FILES, default_ai, default_alerts, default_scenario, with_modules};

/// The client bundles every file of these folders. One left out of the tests' list would be played with, and never
/// tested.
#[test]
fn test_the_tests_have_every_file_the_client_bundles() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts");
    let folders = [
        "ai/common",
        "ai/default",
        "alerts/default",
        "common",
        "scenarios/default",
    ];
    let mut bundled = Vec::new();
    for folder in folders {
        for file in fs::read_dir(scripts.join(folder)).expect("a folder of scripts") {
            let file = file.unwrap().file_name().into_string().unwrap();
            if let Some(name) = file.strip_suffix(".rhai") {
                bundled.push(format!("{folder}/{name}"));
            }
        }
    }
    bundled.sort();
    let mut listed: Vec<&str> = FILES.iter().map(|(name, _)| *name).collect();
    listed.sort_unstable();
    assert_eq!(listed, bundled);
}

#[test]
fn test_the_default_scripts_load_together() {
    let scripts = with_modules([default_scenario(), default_ai(), default_alerts()]);
    let engine = ScriptEngine::load(&scripts);
    assert_eq!(engine.err(), None);
}

/// The functions a script defines and calls by their names alone, with how many parameters each takes.
fn own_functions(source: &str) -> Vec<(&str, usize)> {
    let defined = source.lines().filter_map(|line| {
        let (name, rest) = line.strip_prefix("fn ")?.split_once('(')?;
        let parameters = rest.split_once(')')?.0.split(',');
        let count = parameters.filter(|name| !name.trim().is_empty()).count();
        Some((name, count))
    });
    let is_called = |name: &str| {
        source.match_indices(&format!("{name}(")).any(|(at, _)| {
            let before = &source[..at];
            let within = |last: char| last.is_alphanumeric() || "_:.".contains(last);
            !before.ends_with("fn ") && !before.ends_with(within)
        })
    };
    defined.filter(|(name, _)| is_called(name)).collect()
}

/// Rhai 1.27 looks a function up by its name and its number of parameters, and remembers what it found from a module
/// to the next: of two that define the same one for themselves, either may well be handed the other's.
#[test]
fn test_no_two_scripts_that_run_together_have_a_function_of_their_own_in_common() {
    let mut found = 0;
    for folder in ["ai/", "alerts/", "scenarios/"] {
        let mut owners = BTreeMap::new();
        for (name, source) in FILES {
            if name.starts_with(folder) || name.starts_with("common/") {
                for function in own_functions(source) {
                    let other = owners.insert(function, name);
                    assert_eq!(other, None, "{function:?} is {name}'s too");
                }
            }
        }
        found += owners.len();
    }
    assert!(found > 50, "it reads the scripts right: {found} functions");
}

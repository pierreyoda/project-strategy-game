//! The default scripts, as files: what the client bundles is what the tests are run with.

mod common;

use std::{fs, path::Path};

use asterra_scripting::ScriptEngine;

use common::{FILES, default_ai, default_alerts, default_raiders, default_scenario, with_modules};

/// The client bundles every file of these folders. One left out of the tests' list would be played with, and never
/// tested.
#[test]
fn test_the_tests_have_every_file_the_client_bundles() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts");
    let folders = [
        "ai/common",
        "ai/default",
        "ai/raiders",
        "alerts/default",
        "common",
        "scenarios/default",
        "scenarios/default/events",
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
    let scripts = [
        default_scenario(),
        default_ai(),
        default_raiders(),
        default_alerts(),
    ];
    let scripts = with_modules(scripts);
    let engine = ScriptEngine::load(&scripts);
    assert_eq!(engine.err(), None);
}

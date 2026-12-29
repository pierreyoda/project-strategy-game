//! The default scripts, as files: what the client bundles is what the tests are run with.

mod common;

use std::{fs, path::Path};

use common::{AI_COMMON, COMMON, DEFAULT_AI, DEFAULT_ALERTS, DEFAULT_SCENARIO, Files};

/// The client bundles every script file of a folder, in alphabetical order. One left out of the tests'
/// lists would be played with, and never tested.
#[test]
fn test_the_tests_have_every_file_the_client_bundles_in_the_same_order() {
    let lists: [(&str, Files); 5] = [
        ("common", COMMON),
        ("ai/common", AI_COMMON),
        ("ai/default", DEFAULT_AI),
        ("alerts/default", DEFAULT_ALERTS),
        ("scenarios/default", DEFAULT_SCENARIO),
    ];
    for (folder, files) in lists {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../scripts")
            .join(folder);
        let mut bundled: Vec<String> = fs::read_dir(path)
            .expect("the script's folder")
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".rhai"))
            .collect();
        bundled.sort();
        let listed: Vec<&str> = files.iter().map(|(name, _)| *name).collect();
        assert_eq!(listed, bundled, "scripts/{folder}");
    }
}

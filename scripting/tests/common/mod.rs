//! The scripts the client starts a game with, for the tests of this crate and of the bridge's.
//!
//! Embedded rather than read, since the bridge's tests run in WASM too, where there are no files. The
//! client takes whatever is in the folders: `scripts.rs` checks that this list does as well.

// each test crate has its own copy of this module, and few use all of it
#![allow(dead_code)]

use asterra_scripting::{ScriptKind, ScriptSource};

/// Those a game calls by themselves: every other file is a module.
pub const DEFAULT_SCENARIO: &str = "scenarios/default/scenario";
pub const DEFAULT_AI: &str = "ai/default/plan";
pub const DEFAULT_RAIDERS: &str = "ai/raiders/plan";
pub const DEFAULT_ALERTS: &str = "alerts/default/alerts";

macro_rules! files {
    ($($name:literal),+ $(,)?) => {
        &[$((
            $name,
            include_str!(concat!("../../../scripts/", $name, ".rhai")),
        )),+]
    };
}

/// Every file of `scripts/`, by what it is imported as.
pub const FILES: &[(&str, &str)] = files!(
    "ai/common/arming",
    "ai/common/battle",
    "ai/common/goals",
    "ai/common/groups",
    "ai/common/lines",
    "ai/common/moves",
    "ai/common/scouting",
    "ai/common/sites",
    "ai/common/threat",
    "ai/common/weights",
    "ai/common/works",
    "ai/default/beyond",
    "ai/default/buildings",
    "ai/default/chest",
    "ai/default/economy",
    "ai/default/events",
    "ai/default/land",
    "ai/default/market",
    "ai/default/means",
    "ai/default/needs",
    "ai/default/plan",
    "ai/default/power",
    "ai/default/research",
    "ai/default/roads",
    "ai/default/seats",
    "ai/default/worth",
    "ai/raiders/marches",
    "ai/raiders/plan",
    "ai/raiders/raids",
    "ai/raiders/weights",
    "alerts/default/alerts",
    "alerts/default/divisions",
    "alerts/default/electricity",
    "alerts/default/people",
    "alerts/default/raids",
    "alerts/default/research",
    "alerts/default/settlements",
    "common/map",
    "scenarios/default/buildings",
    "scenarios/default/combat",
    "scenarios/default/conquest",
    "scenarios/default/cultures",
    "scenarios/default/divisions",
    "scenarios/default/events/conquest",
    "scenarios/default/events/daily_life",
    "scenarios/default/events/divisions",
    "scenarios/default/events/events",
    "scenarios/default/events/raiders",
    "scenarios/default/events/settlements",
    "scenarios/default/events/signal",
    "scenarios/default/experience",
    "scenarios/default/leaders",
    "scenarios/default/market",
    "scenarios/default/outposts",
    "scenarios/default/people",
    "scenarios/default/raiders",
    "scenarios/default/research",
    "scenarios/default/roads",
    "scenarios/default/scenario",
    "scenarios/default/settlements",
);

/// What a file of `scripts/` says.
pub fn source_of(name: &str) -> &'static str {
    let file = FILES.iter().find(|(file, _)| *file == name);
    file.expect("a file of `scripts/`").1
}

/// Every module there is to import.
pub fn modules() -> Vec<ScriptSource> {
    let called = [
        DEFAULT_SCENARIO,
        DEFAULT_AI,
        DEFAULT_RAIDERS,
        DEFAULT_ALERTS,
    ];
    let modules = FILES.iter().filter(|(name, _)| !called.contains(name));
    modules
        .map(|&(name, source)| ScriptSource::new(name, ScriptKind::Module, source))
        .collect()
}

/// Some scripts of a game's, along with the modules there are to import.
pub fn with_modules(scripts: impl IntoIterator<Item = ScriptSource>) -> Vec<ScriptSource> {
    modules().into_iter().chain(scripts).collect()
}

pub fn default_scenario() -> ScriptSource {
    let source = source_of(DEFAULT_SCENARIO);
    ScriptSource::new(DEFAULT_SCENARIO, ScriptKind::Scenario, source)
}

pub fn default_ai() -> ScriptSource {
    ScriptSource::new(DEFAULT_AI, ScriptKind::Ai, source_of(DEFAULT_AI))
}

pub fn default_raiders() -> ScriptSource {
    let source = source_of(DEFAULT_RAIDERS);
    ScriptSource::new(DEFAULT_RAIDERS, ScriptKind::Raiders, source)
}

pub fn default_alerts() -> ScriptSource {
    let source = source_of(DEFAULT_ALERTS);
    ScriptSource::new(DEFAULT_ALERTS, ScriptKind::Alerts, source)
}

/// The default scenario without its raiders, for what is staged to be left alone.
pub fn scenario_without_raiders() -> ScriptSource {
    let mut scenario = default_scenario();
    let defined = "raiders::define(scenario);";
    assert!(scenario.source.contains(defined));
    scenario.source = scenario.source.replace(defined, "");
    scenario
}

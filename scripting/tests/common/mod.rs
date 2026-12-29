//! The scripts the client starts a game with, for the tests of this crate and of the bridge's.
//!
//! Embedded rather than read, since the bridge's tests run in WASM too, where there are no files. The
//! client takes whatever is in the folders: `scripts.rs` checks that these lists do as well.

// each test crate has its own copy of this module, and few use all of it
#![allow(dead_code)]

use asterra_scripting::{ScriptKind, ScriptSource};

/// The files of a script: the name and the source of each.
pub type Files = &'static [(&'static str, &'static str)];

macro_rules! files {
    ($folder:literal, $($file:literal),+ $(,)?) => {
        &[$((
            $file,
            include_str!(concat!("../../../scripts/", $folder, "/", $file)),
        )),+]
    };
}

/// `scripts/common`: the modules the others import.
pub const COMMON: Files = files!("common", "map.rhai");

/// `scripts/ai/common`: the modules an AI's behaviour is made of.
pub const AI_COMMON: Files = files!(
    "ai/common",
    "arming.rhai",
    "battle.rhai",
    "goals.rhai",
    "groups.rhai",
    "lines.rhai",
    "moves.rhai",
    "scouting.rhai",
    "sites.rhai",
    "threat.rhai",
    "weights.rhai",
    "works.rhai",
);

/// The modules the default AI imports, for it to be loaded with.
pub fn ai_modules() -> [ScriptSource; 2] {
    [("common", COMMON), ("ai/common", AI_COMMON)]
        .map(|(name, files)| ScriptSource::new(name, ScriptKind::Module, files.iter().copied()))
}

/// `scripts/ai/default`.
pub const DEFAULT_AI: Files = files!(
    "ai/default",
    "beyond.rhai",
    "buildings.rhai",
    "chest.rhai",
    "economy.rhai",
    "land.rhai",
    "market.rhai",
    "means.rhai",
    "needs.rhai",
    "plan.rhai",
    "power.rhai",
    "roads.rhai",
    "seats.rhai",
    "worth.rhai",
);

/// `scripts/alerts/default`.
pub const DEFAULT_ALERTS: Files = files!(
    "alerts/default",
    "alerts.rhai",
    "divisions.rhai",
    "electricity.rhai",
    "people.rhai",
    "settlements.rhai",
);

/// `scripts/scenarios/default`.
pub const DEFAULT_SCENARIO: Files = files!(
    "scenarios/default",
    "buildings.rhai",
    "combat.rhai",
    "conquest.rhai",
    "cultures.rhai",
    "divisions.rhai",
    "leaders.rhai",
    "market.rhai",
    "outposts.rhai",
    "people.rhai",
    "roads.rhai",
    "scenario.rhai",
    "settlements.rhai",
);

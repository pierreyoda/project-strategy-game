//! Scripts: the game's content, and what plays for its nations, written in Rhai and run inside the
//! simulation.
//!
//! `core` knows nothing of any of this. A script plays for a nation through `NationController`,
//! like any other controller: it is handed a fog-filtered view, and all it can do is *ask*, by
//! pushing `GameCommand`s that are judged by the same rules as the player's.
//!
//! *For* a nation, not only *as* one: an AI script plays a whole AI nation, but a human nation will
//! have parts of it played by scripts too - automation the player opts into, a disloyal general.
//!
//! The pieces:
//!
//! - `engine`: the Rhai engine, its limits, and loading a game's scripts;
//! - `script`: a script, a file which has of the others what it imports;
//! - `imports`: seeing to it that it has nothing else of them;
//! - `modules`: those there are to `import`;
//! - `api`: what a script sees - coordinates, the view, its orders, its random numbers;
//! - `controller`: the `NationController` that runs an AI script's `plan`;
//! - `scenario`: what a new game starts with, as a scenario script says it;
//! - `experience`: what its divisions learn from what they do;
//! - `incidents`: when a scenario's events come, and what they say and do;
//! - `alerts`: what a nation's player is alerted to, as the alerts scripts say.
//!
//! Every script must replay: nothing here reads the clock, and the only random numbers a script
//! draws come from its nation's own `GameRng` stream.

mod alerts;
mod api;
mod controller;
mod engine;
mod experience;
mod imports;
mod incidents;
mod modules;
mod scenario;
mod script;

pub use alerts::{
    Alert, AlertFigure, AlertLevel, AlertPanel, AlertPlace, AlertRow, AlertScripts, AlertSubject,
    AlertsReport, SettlementPage,
};
pub use controller::ScriptedController;
pub use engine::{ScriptEngine, ScriptError, ScriptKind, ScriptLimits};
pub use experience::ScriptedExperienceRules;
pub use incidents::ScriptedIncidentRules;
pub use scenario::{
    NationSetup, Scenario, ScriptedConquestRules, ScriptedDistrictRules, ScriptedOutpostRules,
    ScriptedRaiderPace, StartingUnit,
};
pub use script::ScriptSource;

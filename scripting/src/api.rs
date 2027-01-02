//! What a script sees.
//!
//! Rust types never leak to the script side - the rule `properties.rs` already states. Coordinates
//! are object maps `#{q, r}` (axial), IDs are plain integers, terrain and visibility are strings.
//!
//! The custom types a script is handed - `View`, `Orders`, `Alerts`, `Doing`, `Rng`, `Board`, `TileMap` - are shared
//! handles: Rhai clones every value it passes to a function, and a copy of a handle still points at the same orders
//! and the same random stream.
//!
//! **NB** Every number a script hands back is checked before it reaches `core`, whose constructors
//! assert on what they are given: a panic in the worker is the end of the game.

mod alerts;
mod board;
mod choice;
mod common;
mod coords;
mod effects;
mod events;
mod experience;
mod memory;
mod orders;
mod raiders;
mod rng;
mod scenario;
mod surroundings;
mod tile_map;
mod view;

use rhai::{Engine, EvalAltResult, INT};

use asterra_core::simulation::ids::EntityIndex;

pub use alerts::Alerts;
pub use common::Fields;
pub use events::{
    Abouts, Doing, EventDefinition, OptionDefinition, ScriptTiming, Told,
    read_cost as read_event_cost,
};
pub use experience::{deed_figures, fighter_figures};
pub use orders::Orders;
pub use raiders::LairDefinition;
pub use rng::ScriptRng;
pub use scenario::{Definitions, ScenarioHandle, UnitDefinition};
pub use surroundings::Surroundings;
pub use view::ScriptView;

/// What a script calls by itself, not on something it was handed, by how many parameters it takes: no script has a
/// function of its own called so.
pub const FREE_FUNCTIONS: [(&str, usize); 11] = [
    ("about", 1),
    ("assign", 3),
    ("axial", 2),
    ("chance", 1),
    ("never", 0),
    ("now", 0),
    ("offset", 2),
    ("percent", 1),
    ("pick", 4),
    ("rank", 4),
    ("weight", 1),
];

/// Register everything a script may call.
pub fn register(engine: &mut Engine) {
    alerts::register(engine);
    board::register(engine);
    choice::register(engine);
    coords::register(engine);
    effects::register(engine);
    events::register(engine);
    orders::register(engine);
    rng::register(engine);
    scenario::register(engine);
    surroundings::register(engine);
    tile_map::register(engine);
    view::register(engine);
}

/// The result of a function a script calls.
pub type ScriptResult<T> = Result<T, Box<EvalAltResult>>;

/// An entity ID from a script, or why it cannot be one.
fn entity_id<I: EntityIndex>(value: INT, what: &str) -> ScriptResult<I> {
    usize::try_from(value)
        .ok()
        .filter(|&index| index <= I::MAX_INDEX)
        .map(I::from_index)
        .ok_or_else(|| format!("{value} is not a {what} ID").into())
}

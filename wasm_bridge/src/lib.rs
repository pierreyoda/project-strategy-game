mod core;
/// The scripts the client sends, one list of them for both crates' tests.
#[cfg(test)]
#[path = "../../scripting/tests/common/mod.rs"]
mod default_scripts;
#[cfg(test)]
mod duels;
mod procedural;
mod wasm_utils;
mod wire;

// TODO: disable rustc's unused function warnings across the crate

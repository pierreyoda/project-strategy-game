//! The bricks the AI plays with.
//!
//! What an AI wants, what a thing is worth to it and what it does about it are for its scripts to say. What is
//! here is what they would all need and would be slow at: keeping track, spreading figures over a map, playing
//! orders out. So no brick names a goal, a kind of unit or a weight - one that did would take from the scripts
//! what is theirs to tune.
//!
//! Each reads the world through a `NationView`, and so knows no more than the nation it is for. None draws
//! random numbers, and they count in whole numbers alone: a native build and a WASM one choose alike.
//!
//! - `board`: the field as a nation knows it, to play orders out on;
//! - `sightings`: where each unit of a rival was last seen, and when.

pub mod board;
pub mod sightings;

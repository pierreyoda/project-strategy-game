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
//! - `sightings`: where each unit of a rival was last seen, when, and how long ago each tile was;
//! - `tile_map`: a figure for every tile, to add up, spread around and look for the best of;
//! - `choice`: which of several options is worth the most, and who goes for which task;
//! - `board`: the field as a nation knows it, to play orders out on;
//! - `search`: the best of the ways several units could play their turn on one.

pub mod board;
pub mod choice;
pub mod search;
pub mod sightings;
pub mod tile_map;

//! Module (or, if it grows too bug, crate that will be extracted from `core`) which, as an aggregate of its part,
//! is in charge of representing and simulating (at world generation or turn-by-turn in game) all the different
//! entities/concepts and their interactions in Project Unshrouded.

pub mod buildings;
pub mod combat;
pub mod conquest;
pub mod districts;
pub mod economy;
pub mod effects;
pub mod experience;
pub mod fog;
pub mod handover;
pub mod ids;
pub mod incidents;
pub mod infrastructure;
pub mod logistics;
pub mod market;
pub mod memory;
pub mod military;
pub mod movement;
pub mod nations;
pub mod outposts;
pub mod people;
pub mod power;
pub mod properties;
pub mod raiders;
pub mod recruiting;
pub mod research;
pub mod resources;
pub mod roads;
pub mod settlements;
pub mod storage;
pub mod store;
pub mod strength;
pub mod theatre;

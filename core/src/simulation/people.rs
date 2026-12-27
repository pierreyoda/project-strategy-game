//! Module (or, if it grows too bug, crate that will be extracted from `core`) for representing game entities
//! having human, alien or artificial (robots) consciousness; either at the individual level or as a "population aggregate" (from thousands to millions of people).

pub mod leaders;
pub mod mayors;
pub mod names;
pub mod population;
pub mod rules;
pub mod traits;

#[cfg(test)]
mod mayor_tests;

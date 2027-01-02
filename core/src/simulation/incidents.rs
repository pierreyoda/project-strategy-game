//! Events: what happens to a nation without anyone having ordered it, and what it makes of it.
//!
//! **An event is an incident here**, `GameEvent` being a line of the turn log. Scripts and the game say event.
//!
//! Each nation has its own, whoever plays it: what is to come, by `Clock`s, and what its events remember. What is
//! about a settlement or a unit goes with it, once it is gone or another's: IDs are given again, and what was to
//! happen to one would happen to the next.

use std::collections::BTreeMap;

use crate::game::rng::{GameRng, GameSeed, RngPurpose};

use self::clock::Clock;
use super::{
    ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
    memory::Memory,
};

pub mod clock;

/// What an event happens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subject {
    /// The nation as a whole.
    Nation,
    Settlement(SettlementId),
    Unit(UnitId),
}

/// What has happened to a nation, and what is to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Incidents {
    /// How far each event is from happening to each of those it could, for those with a clock of their own.
    clocks: BTreeMap<SimulationID, BTreeMap<Subject, Clock>>,
    /// How many draws were made for each event: see `rng_for`.
    draws: BTreeMap<SimulationID, u32>,
    /// What its events asked to remember.
    memory: Memory,
}

impl Incidents {
    /// The clock of an event for one of those it could happen to, set as it is first asked for.
    pub fn clock(
        &mut self,
        (seed, nation): (GameSeed, NationId),
        incident: &SimulationID,
        subject: Subject,
    ) -> &mut Clock {
        let is_set = self.clocks.get(incident);
        if !is_set.is_some_and(|clocks| clocks.contains_key(&subject)) {
            let clock = Clock::set(&mut self.rng_for((seed, nation), incident));
            let clocks = self.clocks.entry(incident.clone()).or_default();
            clocks.insert(subject, clock);
        }
        let clocks = self.clocks.get_mut(incident);
        clocks
            .and_then(|clocks| clocks.get_mut(&subject))
            .expect("set right above")
    }

    /// The numbers for the next draw about an event.
    ///
    /// From a stream of their own, by the nation, the event and how many draws were made for it before: one event
    /// more or less in a scenario changes nothing of when the others come, and of what comes of them.
    pub fn rng_for(
        &mut self,
        (seed, nation): (GameSeed, NationId),
        incident: &SimulationID,
    ) -> GameRng {
        let draws = self.draws.entry(incident.clone()).or_default();
        let stream = stream_of(nation, incident, *draws);
        *draws += 1;
        GameRng::new(seed, RngPurpose::Incident(stream))
    }

    /// Let go of all there is about a settlement or a unit that is gone. Returns whether there was any.
    pub fn forget(&mut self, subject: Subject) -> bool {
        let mut had_any = false;
        self.clocks.retain(|_, clocks| {
            had_any |= clocks.remove(&subject).is_some();
            !clocks.is_empty()
        });
        had_any
    }

    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    pub fn memory_mut(&mut self) -> &mut Memory {
        &mut self.memory
    }
}

/// A number for a draw that no other is likely to share: FNV-1a, which is the same in every build. Two that do share
/// one draw alike, and nothing worse.
fn stream_of(nation: NationId, incident: &SimulationID, draw: u32) -> u32 {
    let nation = nation.index() as u32;
    let bytes = incident.name().bytes();
    let bytes = bytes.chain(nation.to_le_bytes()).chain(draw.to_le_bytes());
    bytes.fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests;

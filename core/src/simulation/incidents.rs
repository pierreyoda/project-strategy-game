//! Events: what happens to a nation without anyone having ordered it, and what it makes of it.
//!
//! **An event is an incident here**, `GameEvent` being a line of the turn log. Scripts and the game say event.
//!
//! Each nation has its own, whoever plays it: what is to come, by `Clock`s, and what its events remember. What is
//! about a settlement or a unit goes with it, once it is gone or another's: IDs are given again, and what was to
//! happen to one would happen to the next.

use std::collections::BTreeMap;

use crate::game::{
    GameTurnScalar,
    events::GameEvent,
    rng::{GameRng, GameSeed, RngPurpose},
    state::World,
};

use self::{
    clock::Clock,
    consequences::{Consequence, Lasting},
    table::Scene,
};
use super::{
    effects::Effects,
    ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
    memory::Memory,
};

pub mod clock;
pub mod consequences;
pub mod running;
pub mod table;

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
    /// The events that are to follow others, in the order they were said to.
    expected: Vec<Expected>,
    /// Those that happened and wait for an answer, the oldest first.
    waiting: Vec<Waiting>,
    /// How many happened so far.
    raised: u32,
    /// The last turn each one happened on.
    last: BTreeMap<SimulationID, GameTurnScalar>,
    /// The first turn another may come by a clock: see `table::IncidentPace`.
    quiet_until: GameTurnScalar,
    /// What they left to move figures for a while.
    lasting: Vec<Lasting>,
    /// What its events asked to remember.
    memory: Memory,
}

/// An event that is to happen on a given turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    pub incident: SimulationID,
    pub subject: Subject,
    pub turn: GameTurnScalar,
}

/// An event that happened, until its nation answers it.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    /// Its nation's first is 1, and no two of them share one.
    pub number: u32,
    pub incident: SimulationID,
    pub icon: String,
    pub subject: Subject,
    /// What it says and lets its nation do, as written down when it happened: asking its script again could tell
    /// another story.
    pub scene: Scene,
}

impl Waiting {
    /// It, as its nation is told of it: what its options do is what they come to as things stand.
    pub fn told(&self, world: &World, nation: NationId) -> Self {
        let mut told = self.clone();
        let foreseen = self.foreseen(world, nation);
        for (choice, foreseen) in told.scene.choices.iter_mut().zip(foreseen) {
            choice.does = consequences::told(&foreseen);
        }
        told
    }

    /// What each of its options comes to for its nation as things stand, in the order it has them.
    pub fn foreseen(&self, world: &World, nation: NationId) -> Vec<Vec<Consequence>> {
        let choices = self.scene.choices.iter();
        choices
            .map(|choice| consequences::foresee(world, nation, &choice.cost, &choice.does))
            .collect()
    }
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
        let count = |it: &Self| it.expected.len() + it.waiting.len() + it.lasting.len();
        let had = count(self);
        self.waiting.retain(|waiting| waiting.subject != subject);
        self.expected.retain(|expected| expected.subject != subject);
        self.lasting.retain(|lasting| {
            let place = lasting.settlement.map(Subject::Settlement);
            place != Some(subject)
        });
        had_any || had > count(self)
    }

    /// Have an event happen on a given turn.
    pub fn expect(&mut self, incident: SimulationID, subject: Subject, turn: GameTurnScalar) {
        self.expected.push(Expected {
            incident,
            subject,
            turn,
        });
    }

    pub fn expected(&self) -> &[Expected] {
        &self.expected
    }

    /// What events left for a while, those of everywhere included.
    pub fn lasting(&self) -> &[Lasting] {
        &self.lasting
    }

    /// The effects events left on a settlement alone, or all over the nation for none.
    pub fn lasting_on(&self, settlement: Option<SettlementId>) -> impl Iterator<Item = &Effects> {
        self.lasting
            .iter()
            .filter(move |lasting| lasting.settlement == settlement)
            .map(|lasting| &lasting.effects)
    }

    pub fn add_lasting(&mut self, lasting: Lasting) {
        self.lasting.push(lasting);
    }

    /// Let go of what has lasted its time, once `turn` ran its course.
    pub fn end_lasting(&mut self, turn: GameTurnScalar) {
        self.lasting.retain(|lasting| lasting.until > turn);
    }

    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    pub fn memory_mut(&mut self) -> &mut Memory {
        &mut self.memory
    }
}

/// What went wrong with an event, for whoever writes them: it is told like a controller's errors.
pub(super) fn complaint(nation: NationId, message: String) -> GameEvent {
    GameEvent::ControllerLog {
        nation,
        controller: "events".to_string(),
        message,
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

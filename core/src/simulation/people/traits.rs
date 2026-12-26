//! What sets a leader apart, and what that does to what they lead.

use crate::simulation::{
    effects::Effects,
    ids::{SimulationID, WithSimulationID},
};

/// Which aspect of an individual a trait pertains to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TraitKind {
    /// A singular physical characteristic. It must be interesting to keep track of in the simulation.
    ///
    /// Examples: wounded in battle, cannot have children.
    Physical,
    /// A singular aspect of their personality.
    ///
    /// Examples: honest, corrupt.
    Personality,
    /// A singular, publicly-known ability.
    ///
    /// Examples: excellent logistician.
    Ability,
    /// A style of life, by choice or not.
    ///
    /// Examples: athletic.
    Lifestyle,
    /// Any other aspect, made for scripting purposes.
    Custom,
}

impl TraitKind {
    pub const ALL: [Self; 5] = [
        Self::Physical,
        Self::Personality,
        Self::Ability,
        Self::Lifestyle,
        Self::Custom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Physical => "physical",
            Self::Personality => "personality",
            Self::Ability => "ability",
            Self::Lifestyle => "lifestyle",
            Self::Custom => "custom",
        }
    }
}

/// A singular characteristic of a leader.
///
/// Script-defined, so identified by a `SimulationID`: unlike a leader, a trait is a definition, and a
/// leader only ever holds the IDs of theirs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trait {
    /// Must be a `SimulationID::Abstract`.
    pub id: SimulationID,
    /// What it is called.
    pub name: String,
    pub kind: TraitKind,
    /// What it does to the settlement its holder runs.
    pub effects: Effects,
    /// The traits no one has along with it. Said on either side, it goes for both.
    pub excludes: Vec<SimulationID>,
    /// How often it comes up, against the others one is drawn among.
    pub weight: u16,
}

impl Trait {
    /// Whether someone can have both: no one has the same twice, nor two that exclude each other.
    pub fn goes_with(&self, other: &Self) -> bool {
        self.id != other.id
            && !self.excludes.contains(&other.id)
            && !other.excludes.contains(&self.id)
    }
}

impl WithSimulationID for Trait {
    fn id(&self) -> &SimulationID {
        &self.id
    }
}

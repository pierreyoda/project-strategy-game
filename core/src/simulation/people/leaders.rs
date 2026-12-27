//! A leader is an individual entity in the people part of the game simulation.
//!
//! The term "leader" was chosen to better distinguish from the "population" group-level entity,
//! but it concerns anyone which is vital (or just interesting) to model at an individual scale.
//!
//! For many reasons (including performance, but also gameplay-related concerns like UI), the simulated leader "pool"
//! will tend to limit itself to echelons in the society where the leader acts for a "big" group of aspects ot their State.
//!
//! For instance, mayors of significant cities will be important to be represented, but not their entire cabinet.

use std::fmt;

use crate::simulation::{economy::MaintenanceCosts, ids::SimulationID};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndividualName {
    /// Firstname/Surname.
    ///
    /// Note that even for humans in our real world, this does not take all cases into account,
    /// but this is where the needed cut in complexity happens: every leader has
    /// a firstname and surname in the game.
    HumanLike(String, String),
}

impl IndividualName {
    pub fn first(&self) -> &str {
        match self {
            Self::HumanLike(first, _) => first,
        }
    }

    pub fn last(&self) -> &str {
        match self {
            Self::HumanLike(_, last) => last,
        }
    }
}

impl fmt::Display for IndividualName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HumanLike(first, last) => write!(f, "{first} {last}"),
        }
    }
}

/// What the first name of an individual goes by, and their portrait with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Woman,
    Man,
}

impl Gender {
    pub fn name(self) -> &'static str {
        match self {
            Self::Woman => "woman",
            Self::Man => "man",
        }
    }
}

/// Basic information identifying a Leader or Ancestor.
///
/// All information contained here is publicly accessible in the game's world.
///
/// It carries no ID: a leader is a runtime instance, so it is identified by the `LeaderId` of the
/// store it lives in, and an ancestor only ever exists inside the `Lineage` that owns it. The number is
/// for what must stay theirs alone, like their portrait: once a leader is gone another takes their
/// `LeaderId`, while nobody ever takes their number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndividualIDCard {
    /// How many individuals the game had named before.
    number: u32,
    name: IndividualName,
    gender: Gender,
}

impl IndividualIDCard {
    pub fn new(number: u32, name: IndividualName, gender: Gender) -> Self {
        Self {
            number,
            name,
            gender,
        }
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn name(&self) -> &IndividualName {
        &self.name
    }

    pub fn gender(&self) -> Gender {
        self.gender
    }
}

/// An ancestor of a Leader
///
/// Leader present at game start will become an Ancestor if it dies (this may be rare, depending on turns scale).
///
/// An Ancestor is not necessarily dead, but does not have an active impact on the simulation.
/// For instance, your capital's mayors' parents may be alive but their impact, even on their own son/daughter,
/// will not be explicitly modelled (would be too costly performance-wise to do that for every leaders).
/// Still in that case, the parent(s)' influence on that mayor will already be represented in the Leader's properties
/// through the education they imparted in the mayor's childhood.
///
/// An Ancestor will be represented by much less "data" compared to a Leader,
/// which is needed for performance reasons first and foremost (including in-memory or on-disk storage size).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ancestor {
    id_card: IndividualIDCard,
    /// See `Leader.traits`.
    traits: Vec<SimulationID>,
}

impl Ancestor {
    pub fn id_card(&self) -> &IndividualIDCard {
        &self.id_card
    }

    pub fn traits(&self) -> &[SimulationID] {
        &self.traits
    }
}

/// The lineage of a Leader.
///
/// There is no optimization of storage or runtime access speed, so a leader lineage
/// should not be too deep - for now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lineage {
    /// Stored as (parent1, parent2).
    ///
    /// In practically all cases, this corresponds to (mother, father)
    /// in the biological sense.
    ///
    /// However, room is left there to model peculiar situations like a leader being adopted.
    /// For instance, In the Roman Empire of old, their first emperor was Augustus, who was adopted by Ceasar in his will.
    /// Being able to represent a similar situation may be interesting someday, like if you have
    /// an Emperor at the head of the Human civilization.
    ancestors: Vec<(Ancestor, Ancestor)>,
}

impl Lineage {
    pub fn ancestors(&self) -> &[(Ancestor, Ancestor)] {
        &self.ancestors
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leader {
    id_card: IndividualIDCard,
    lineage: Option<Lineage>,
    /// What sets them apart, by the IDs of the traits the scenario defines: see `traits::Trait`.
    traits: Vec<SimulationID>,
    upkeep: MaintenanceCosts,
}

impl Leader {
    /// Someone of whose lineage nothing is known, and who asks for nothing.
    pub fn new(id_card: IndividualIDCard, traits: Vec<SimulationID>) -> Self {
        Self {
            id_card,
            lineage: None,
            traits,
            upkeep: MaintenanceCosts::new(),
        }
    }

    pub fn id_card(&self) -> &IndividualIDCard {
        &self.id_card
    }

    pub fn lineage(&self) -> Option<&Lineage> {
        self.lineage.as_ref()
    }

    pub fn traits(&self) -> &[SimulationID] {
        &self.traits
    }

    pub fn upkeep(&self) -> &MaintenanceCosts {
        &self.upkeep
    }
}

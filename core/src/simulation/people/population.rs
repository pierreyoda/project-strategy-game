//! People simulation at a group aggregate scale.

use crate::simulation::ids::SettlementId;

/// A population group is an abstraction to represent the collective specificities and impact
/// (eg. goods consumption, or voting tendencies).
///
/// A settlement has a single one for now, of all its people: see `WorldMut::set_population`.
#[derive(Debug)]
pub struct PopulationGroup {
    settlement: SettlementId,
    size: u32,
}

impl PopulationGroup {
    pub fn new(settlement: SettlementId, size: u32) -> Self {
        Self { settlement, size }
    }

    pub fn settlement(&self) -> SettlementId {
        self.settlement
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn set_size(&mut self, size: u32) {
        self.size = size;
    }
}

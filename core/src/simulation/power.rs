//! Electricity: a balance struck every turn, never a stock.
//!
//! A nation's plants and its base supply make so much of it, its settlements and buildings ask for
//! so much, and what is not used this turn is not there the next. What it runs is settled in a fixed
//! order - plants, then settlements, then the other buildings, each in ID order - and each is
//! served in full or not at all: a playthrough replays, and what goes dark can be told beforehand.

use crate::game::state::World;

use super::{
    ids::{BuildingId, NationId, SettlementId},
    resources::ResourceQuantity,
    settlements::SettlementStage,
};

/// What a settlement draws per turn, by its size: the scenario's to say, nothing if it does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettlementDemand {
    pub outpost: ResourceQuantity,
    pub colony: ResourceQuantity,
    pub town: ResourceQuantity,
    pub city: ResourceQuantity,
}

impl SettlementDemand {
    pub fn of(&self, size: SettlementStage) -> ResourceQuantity {
        match size {
            SettlementStage::Outpost => self.outpost,
            SettlementStage::Colony => self.colony,
            SettlementStage::Town => self.town,
            // a capital is a role rather than a size: `for_population` never comes to it
            SettlementStage::City | SettlementStage::Capital => self.city,
        }
    }
}

/// A nation's electricity over one turn, as it is being settled.
///
/// Wider than a `ResourceQuantity`: it adds up what a whole nation makes and asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    supply: u32,
    asked: u32,
    served: u32,
}

impl Ledger {
    /// A turn started with `base`: what the nation has without a plant.
    pub fn new(base: ResourceQuantity) -> Self {
        Self {
            supply: u32::from(base),
            ..Self::default()
        }
    }

    pub fn supply(&mut self, made: ResourceQuantity) {
        self.supply += u32::from(made);
    }

    /// Ask for `demand`. Returns whether there is enough left for all of it: less serves nothing,
    /// and leaves what there is to whatever asks next.
    pub fn draw(&mut self, demand: ResourceQuantity) -> bool {
        let demand = u32::from(demand);
        self.asked += demand;
        let enough = self.served + demand <= self.supply;
        if enough {
            self.served += demand;
        }
        enough
    }
}

/// What a nation's electricity comes to next turn, as things stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    pub supply: u32,
    /// What its settlements and its buildings ask for, served or not. One switched off, being
    /// built, or whose upkeep cannot be paid asks for nothing.
    pub demand: u32,
    /// How much of `demand` is its settlements'.
    pub settlements: u32,
    /// How much the balance changes by once the works under way complete, all else being equal.
    pub coming: i32,
    /// The buildings going without, in the order they are settled in. Switched off, none of them
    /// asks for anything, and everything else runs as it would have: that is what clears it.
    pub short: Vec<BuildingId>,
    /// The settlements going without. They cannot be switched off.
    pub dark: Vec<SettlementId>,
}

impl Grid {
    pub fn balance(&self) -> i64 {
        i64::from(self.supply) - i64::from(self.demand)
    }

    pub(super) fn close(&mut self, ledger: &Ledger) {
        self.supply = ledger.supply;
        self.demand = ledger.asked;
    }
}

/// Something a nation's turn settles the electricity of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Consumer {
    Building(BuildingId),
    Settlement(SettlementId),
}

/// Everything a nation's turn settles, in order: its plants, for what they make to be there to draw
/// on; its settlements, which cannot be switched off; then its other buildings, the first built
/// first.
pub fn settling_order(world: &World, nation: NationId) -> Vec<Consumer> {
    let (plants, others): (Vec<BuildingId>, Vec<BuildingId>) = world
        .buildings()
        .iter()
        .filter(|(_, building)| building.owner() == nation)
        .map(|(id, _)| id)
        .partition(|&id| is_plant(world, id));
    let settlements = world
        .settlements()
        .iter()
        .filter(|(_, settlement)| settlement.owner() == nation)
        .map(|(id, _)| Consumer::Settlement(id));
    plants
        .into_iter()
        .map(Consumer::Building)
        .chain(settlements)
        .chain(others.into_iter().map(Consumer::Building))
        .collect()
}

/// Whether a building makes electricity at the level it works at.
fn is_plant(world: &World, id: BuildingId) -> bool {
    world
        .buildings()
        .get(id)
        .and_then(|building| {
            world
                .building_template(building.template())?
                .level(building.level())
        })
        .is_some_and(|level| level.power_supply() > 0)
}

/// How much a nation's balance changes by once every works under way on its buildings completes.
/// One switched off stays off, and counts for nothing.
pub fn coming(world: &World, nation: NationId) -> i32 {
    world
        .buildings()
        .iter()
        .filter(|(_, building)| {
            building.owner() == nation && building.works().is_some() && !building.switched_off()
        })
        .filter_map(|(_, building)| {
            let template = world.building_template(building.template())?;
            // level 0, a building still being built, neither makes nor draws anything
            let net = |level| {
                template.level(level).map_or(0, |level| {
                    i32::from(level.power_supply()) - i32::from(level.power_demand())
                })
            };
            Some(net(building.level() + 1) - net(building.level()))
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{Ledger, SettlementDemand};
    use crate::simulation::settlements::SettlementStage;

    #[test]
    fn test_a_ledger_serves_in_full_or_not_at_all() {
        let mut ledger = Ledger::new(2);
        ledger.supply(3);
        assert!(ledger.draw(3));
        assert!(!ledger.draw(3), "2 left");
        assert!(ledger.draw(2), "which still serve who asks for that much");
        assert!(ledger.draw(0), "nothing left, and nothing asked");
        assert!(!ledger.draw(1));
        assert_eq!((ledger.supply, ledger.asked, ledger.served), (5, 9, 5));
    }

    #[test]
    fn test_a_ledger_holds_more_than_any_one_building_makes() {
        let mut ledger = Ledger::new(u16::MAX);
        ledger.supply(u16::MAX);
        assert!(ledger.draw(u16::MAX));
        assert!(ledger.draw(u16::MAX));
        assert!(!ledger.draw(1));
    }

    #[test]
    fn test_a_settlement_draws_by_its_size() {
        let demand = SettlementDemand {
            outpost: 1,
            colony: 2,
            town: 4,
            city: 8,
        };
        for (people, draws) in [(0, 1), (1_000, 2), (5_000, 4), (20_000, 8)] {
            assert_eq!(demand.of(SettlementStage::for_population(people)), draws);
        }
        assert_eq!(
            SettlementDemand::default().of(SettlementStage::City),
            0,
            "nothing, unless the scenario says"
        );
    }
}

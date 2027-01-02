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
};

/// A nation's electricity over one turn, as it is being settled.
///
/// Wider than a `ResourceQuantity`: it adds up what a whole nation makes and asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    supply: u64,
    asked: u64,
    served: u64,
}

impl Ledger {
    /// A turn started with `base`: what the nation has without a plant.
    pub fn new(base: ResourceQuantity) -> Self {
        Self {
            supply: base.into(),
            ..Self::default()
        }
    }

    pub fn supply(&mut self, made: ResourceQuantity) {
        self.supply += u64::from(made);
    }

    /// Ask for `demand`. Returns whether there is enough left for all of it: less serves nothing,
    /// and leaves what there is to whatever asks next.
    pub fn draw(&mut self, demand: ResourceQuantity) -> bool {
        let demand = u64::from(demand);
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
    pub supply: u64,
    /// What its settlements and its buildings ask for, served or not. One switched off, being
    /// built, or whose upkeep cannot be paid asks for nothing.
    pub demand: u64,
    /// How much of `demand` is its settlements'.
    pub settlements: u64,
    /// How much the balance changes by once the works under way complete, all else being equal.
    pub coming: i64,
    /// The buildings going without, in the order they are settled in. Switched off, none of them
    /// asks for anything, and everything else runs as it would have: that is what clears it.
    pub short: Vec<BuildingId>,
    /// The settlements going without. They cannot be switched off.
    pub dark: Vec<SettlementId>,
}

impl Grid {
    pub fn balance(&self) -> i64 {
        self.supply as i64 - self.demand as i64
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
            let template = world.building_template(building.template())?;
            template.level(building.level())
        })
        .is_some_and(|level| level.power_supply() > 0)
}

/// How much a nation's balance changes by once every works under way on its buildings and its
/// settlements completes. A building switched off stays off, and counts for nothing.
pub fn coming(world: &World, nation: NationId) -> i64 {
    let raised: i64 = world
        .settlements()
        .iter()
        .filter(|(_, settlement)| settlement.owner() == nation && settlement.works().is_some())
        .filter_map(|(id, _)| {
            let (_, next) = world.next_settlement_level(id)?;
            let now = world.settlement_level(id)?;
            Some(i64::from(now.power_demand) - i64::from(next.power_demand))
        })
        .sum();
    let built: i64 = world
        .buildings()
        .iter()
        .filter(|(_, building)| {
            building.owner() == nation && building.works().is_some() && !building.switched_off()
        })
        .filter_map(|(_, building)| {
            let template = world.building_template(building.template())?;
            // level 0, a building still being built, neither makes nor draws anything
            let net = |level| {
                let level = world.building_figures(template, level, nation, building.settlement());
                level.map_or(0, |level| {
                    i64::from(level.power_supply()) - i64::from(level.power_demand())
                })
            };
            Some(net(building.level() + 1) - net(building.level()))
        })
        .sum();
    raised + built
}

#[cfg(test)]
mod tests {
    use crate::simulation::resources::ResourceQuantity;

    use super::Ledger;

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
        let most = ResourceQuantity::MAX;
        let mut ledger = Ledger::new(most);
        ledger.supply(most);
        assert!(ledger.draw(most));
        assert!(ledger.draw(most));
        assert!(!ledger.draw(1));
    }
}

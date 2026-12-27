//! What a nation has room for.
//!
//! The scenario caps what a nation holds of some resources, wherever it holds them; the buildings that
//! `store` one raise that cap while they work. What a turn would add beyond it is not made: a well at a
//! full stock leaves its oil in the ground, and a factory at one leaves alone the metals it makes it of.
//!
//! A cap that comes down takes nothing away: a stock above it is kept, and takes nothing in until there is
//! room again. Only pulling down the building it is kept in loses what no longer fits.

use std::collections::BTreeMap;

use crate::game::state::{World, WorldMut};

use super::{
    buildings::Building,
    ids::NationId,
    outposts,
    resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceQuantity},
};

/// Quantities of the resources there is only so much room for; any other has no limit.
pub type Storage = BTreeMap<Resource, ResourceQuantity>;

/// The most a nation holds of each resource next turn: what the scenario gives it room for, and what its
/// buildings at work store on top. Read before the turn's economy runs, by the turn and its forecast both.
pub fn limits_of(world: &World, nation: NationId) -> Storage {
    // nothing to look for in a scenario without a limit
    if world.storage().is_empty() {
        return Storage::new();
    }
    let cut_off = outposts::cut_off(world, nation);
    let stores = world
        .buildings()
        .iter()
        .filter(|(id, building)| {
            building.owner() == nation
                && !building.switched_off()
                && !building.halted()
                && !cut_off.contains(id)
        })
        .map(|(_, building)| building);
    with_stores(world, stores)
}

/// What the scenario gives room for, and `buildings` at the level they stand at.
fn with_stores<'a>(world: &World, buildings: impl Iterator<Item = &'a Building>) -> Storage {
    let mut limits = world.storage().clone();
    for building in buildings {
        for (resource, limit) in &mut limits {
            *limit = limit.saturating_add(stored_by(world, building, *resource));
        }
    }
    limits
}

/// The room a building adds for a resource at the level it stands at: none while it is being built.
fn stored_by(world: &World, building: &Building, resource: Resource) -> ResourceQuantity {
    world
        .building_template(building.template())
        .and_then(|template| template.level(building.level()))
        .and_then(|level| level.stores.get(&resource).copied())
        .unwrap_or(0)
}

/// How much more of a resource fits under `limits`, in a stockpile that is about to spend `spent` of it.
pub fn room_for(
    limits: &Storage,
    stockpile: &ResourceDataStorage,
    resource: Resource,
    spent: ResourceQuantity,
) -> ResourceQuantity {
    match limits.get(&resource) {
        Some(limit) => limit.saturating_sub(stockpile.quantity_of(resource).saturating_sub(spent)),
        None => ResourceQuantity::MAX,
    }
}

/// Hand a nation goods that no turn made, as far as there is room for them. Returns what it took in.
pub fn take_in(world: &mut WorldMut<'_>, nation: NationId, goods: &Storage) -> Storage {
    let limits = limits_of(world.world(), nation);
    let Some(taker) = world.nation_mut(nation).filter(|_| !goods.is_empty()) else {
        return Storage::new();
    };
    let stockpile = taker.resources_mut();
    let taken: Storage = goods
        .iter()
        .map(|(&resource, &amount)| {
            let room = room_for(&limits, stockpile, resource, 0);
            (resource, amount.min(room))
        })
        .filter(|&(_, amount)| amount > 0)
        .collect();
    for (&resource, &amount) in &taken {
        stockpile.replenish(resource, amount);
    }
    taken
}

/// Lose what no longer fits once a building that stored it is gone, whether or not those left are at work:
/// what they hold is theirs. Returns what was lost.
pub fn spill(world: &mut WorldMut<'_>, removed: &Building) -> Storage {
    let state = world.world();
    let owner = removed.owner();
    let standing = state
        .buildings()
        .iter()
        .map(|(_, building)| building)
        .filter(|building| building.owner() == owner);
    let limits = with_stores(state, standing);
    let Some(nation) = state.nations().get(owner) else {
        return Storage::new();
    };
    let lost: Storage = limits
        .into_iter()
        .filter_map(|(resource, limit)| {
            let excess = nation
                .resources()
                .quantity_of(resource)
                .saturating_sub(limit)
                .min(stored_by(state, removed, resource));
            (excess > 0).then_some((resource, excess))
        })
        .collect();
    if let Some(nation) = world.nation_mut(owner).filter(|_| !lost.is_empty()) {
        for (&resource, &amount) in &lost {
            nation.resources_mut().consume(resource, amount);
        }
    }
    lost
}

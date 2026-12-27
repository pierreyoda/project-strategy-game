//! Combat: what a unit makes of the ground next to it, and what comes of attacking.
//!
//! After Unity of Command 2. Nations are not at peace or at war: any other is an enemy.
//!
//! A unit with companies enough to hold the ground around it has a **zone of control**, the tiles next to
//! it: an enemy that enters one goes no further that turn, and the enemy's supply does not get through.
//!
//! The figures are the scenario's, `CombatRules`; without any, units neither fight nor hold any ground.

use std::collections::BTreeSet;

use crate::game::state::{TileIndex, World};

use super::{fog::TileVisibility, ids::NationId, military::Unit};

/// How far a zone of control goes: the tiles next to the unit.
const ZONE_REACH: u32 = 1;

/// The scenario's figures for combat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatRules {
    /// The active companies a unit needs to hold the ground next to it.
    pub zone_companies: u8,
}

/// The tiles in the zone of control of an enemy of `nation`, as things stand: for an order or for supply.
/// What the nation knows of them is `known_zones`.
pub fn zones_against(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    zones(world, nation, |_| true)
}

/// The tiles where a nation has to expect an enemy to stop it: in the zones of the units it sees.
pub fn known_zones(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    let Some(fog) = world.fog_of(nation) else {
        return BTreeSet::new();
    };
    zones(world, nation, |tile| {
        fog.visibility(tile as usize) == TileVisibility::Visible
    })
}

fn zones(world: &World, nation: NationId, seen: impl Fn(TileIndex) -> bool) -> BTreeSet<TileIndex> {
    let Some(rules) = world.combat_rules() else {
        return BTreeSet::new();
    };
    world
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() != nation && holds_ground(rules, unit))
        .filter(|(_, unit)| world.tile_index(unit.position()).is_some_and(&seen))
        .flat_map(|(_, unit)| world.tiles_within(unit.position(), ZONE_REACH))
        .collect()
}

/// Whether a unit has a zone of control.
fn holds_ground(rules: &CombatRules, unit: &Unit) -> bool {
    unit.strength().active() >= rules.zone_companies
}

/// Those of `zones` where a nation's supply is stopped: not where a unit of its own stands, which keeps the
/// way open, nor on its settlements, which supply starts from.
pub fn stopping_supply(
    world: &World,
    nation: NationId,
    mut zones: BTreeSet<TileIndex>,
) -> BTreeSet<TileIndex> {
    if zones.is_empty() {
        return zones;
    }
    let units = world
        .units()
        .iter()
        .map(|(_, unit)| (unit.owner(), unit.position()));
    let seats = world
        .settlements()
        .iter()
        .map(|(_, seat)| (seat.owner(), seat.position()));
    for (owner, position) in units.chain(seats) {
        if owner == nation
            && let Some(index) = world.tile_index(position)
        {
            zones.remove(&index);
        }
    }
    zones
}

#[cfg(test)]
mod tests;

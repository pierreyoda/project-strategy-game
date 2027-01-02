//! Putting what a nation has in another's hands: a settlement or an outpost, with all that goes with it.
//!
//! This is the change of owner alone, whatever the reason for it. What a capture costs a settlement on top of
//! that is said elsewhere, and nothing here knows of a fight.

use crate::{
    game::state::{World, WorldMut},
    hex_map::coordinates::CubeCoords,
};

use super::{
    districts::District,
    ids::{BuildingId, NationId, SettlementId},
    incidents::Subject,
    outposts, roads,
};

/// Hand a settlement over with its districts, its land, and the buildings that belong to it. Its people, its
/// mayor and its level are as they were.
///
/// Its old nation keeps the land of its other settlements, and what its outposts hold: an extractor out there
/// belongs to the nearest of its settlements left. The largest of those is the capital, if this one was.
pub fn settlement(world: &mut WorldMut<'_>, id: SettlementId, to: NationId) {
    let state = world.world();
    let Some(from) = state.settlements().get(id).map(|seat| seat.owner()) else {
        return;
    };
    if from == to {
        return;
    }
    let land = land_of(state, from, id);
    let next_capital = largest_but(state, from, id);
    let buildings: Vec<(BuildingId, CubeCoords)> = state
        .buildings()
        .iter()
        .filter(|(_, building)| building.settlement() == Some(id))
        .map(|(building, standing)| (building, standing.position()))
        .collect();
    // founded next to an outpost, it took the land that one held: the outpost stands on it still
    let outposts: Vec<BuildingId> = state
        .buildings()
        .iter()
        .filter(|(_, building)| building.owner() == from && building.is_outpost())
        .filter(|(_, building)| land.contains(&building.position()))
        .map(|(outpost, _)| outpost)
        .collect();

    if let Some(seat) = world.settlement_mut(id) {
        seat.set_owner(to);
    }
    if let Some(nation) = world.nation_mut(from) {
        nation.remove_settlement(id, next_capital);
    }
    if let Some(nation) = world.nation_mut(to) {
        nation.add_settlement(id);
    }
    world.forget_incidents(from, Subject::Settlement(id));
    for &tile in &land {
        give(world, tile, to);
    }
    for (building, position) in buildings {
        // what stands on an outpost's land stays with that outpost's nation, as long as it has a settlement
        let stays = Some(position)
            .filter(|position| !land.contains(position))
            .and_then(|position| world.world().nearest_settlement(from, position));
        match stays {
            Some(other) => {
                if let Some(building) = world.building_mut(building) {
                    building.set_settlement(other);
                }
            }
            None => {
                if let Some(building) = world.building_mut(building) {
                    building.set_owner(to);
                }
                give(world, position, to);
            }
        }
    }
    for id in outposts {
        outpost(world, id, to);
    }
    roads::pave_streets(world);
}

/// Hand an outpost over with the land it holds, what stands next to it and works with it, and the extractors
/// on that land: they belong to the nearest settlement of their new nation, and are gone if it has none.
pub fn outpost(world: &mut WorldMut<'_>, id: BuildingId, to: NationId) {
    let state = world.world();
    if !state
        .buildings()
        .get(id)
        .is_some_and(|building| building.is_outpost() && building.owner() != to)
    {
        return;
    }
    let beside = outposts::hosted_by(state, id).map(|(annex, _)| annex);
    let standing: Vec<BuildingId> = std::iter::once(id).chain(beside).collect();
    for id in standing {
        let Some(building) = world.building_mut(id) else {
            continue;
        };
        building.set_owner(to);
        let position = building.position();
        for tile in outposts::held_by(world.world(), id, position) {
            if let Some(ground) = world.tile_mut(tile) {
                ground.artificial_mut().set_owner(Some(to));
            }
            hand_extractors(world, tile, to);
        }
    }
}

/// Hand over the buildings on a tile that belong to a settlement.
fn hand_extractors(world: &mut WorldMut<'_>, tile: CubeCoords, to: NationId) {
    let state = world.world();
    let nearest = state.nearest_settlement(to, tile);
    let standing = state.tile(tile).map(|ground| ground.artificial());
    let extractors: Vec<BuildingId> = standing
        .into_iter()
        .flat_map(|artificial| artificial.buildings().iter().copied())
        .filter(|&id| {
            let building = state.buildings().get(id);
            building.is_some_and(|building| building.settlement().is_some())
        })
        .collect();
    for id in extractors {
        match nearest {
            Some(settlement) => {
                if let Some(building) = world.building_mut(id) {
                    building.set_owner(to);
                    building.set_settlement(settlement);
                }
            }
            None => {
                world.remove_building(id);
            }
        }
    }
}

/// Make a tile a nation's own land, held by no outpost.
fn give(world: &mut WorldMut<'_>, tile: CubeCoords, to: NationId) {
    if let Some(ground) = world.tile_mut(tile) {
        ground.artificial_mut().set_owner(Some(to));
        ground.artificial_mut().set_held_by(None);
    }
}

/// The land that goes with a settlement: what its districts and its buildings stand on, and of the rest of its
/// nation's, what no other settlement is nearer to. Not what an outpost holds.
fn land_of(world: &World, nation: NationId, id: SettlementId) -> Vec<CubeCoords> {
    world
        .shape()
        .coords()
        .filter(|&coords| {
            let Some(artificial) = world.tile(coords).map(|tile| tile.artificial()) else {
                return false;
            };
            if artificial.owner() != Some(nation) || artificial.held_by().is_some() {
                return false;
            }
            let built_by = || {
                let standing = artificial.buildings().iter();
                let mut standing = standing.filter_map(|&id| world.buildings().get(id));
                standing.find_map(|building| building.settlement())
            };
            artificial
                .settlement()
                .or_else(|| artificial.district().map(District::settlement))
                .or_else(built_by)
                .or_else(|| world.nearest_settlement(nation, coords))
                == Some(id)
        })
        .collect()
}

/// The settlement of a nation with the most people, `but` one aside, ties to the lowest ID.
fn largest_but(world: &World, nation: NationId, but: SettlementId) -> Option<SettlementId> {
    world
        .settlements()
        .iter()
        .filter(|(id, seat)| *id != but && seat.owner() == nation)
        .max_by_key(|(id, seat)| (world.population_of(seat), std::cmp::Reverse(*id)))
        .map(|(id, _)| id)
}

#[cfg(test)]
mod tests;

//! Taking what a rival has, by standing on it.
//!
//! A unit that holds the ground it stands on takes the settlement or the outpost there for its nation, as its
//! move ends or as its nation's turn begins. An outpost is taken as it stands. A settlement is hurt by it: all
//! that was under way in it is lost, whoever ran it is gone, and the scenario says the rest.
//!
//! A nation that loses its last settlement falls, and the last one standing wins.
//!
//! What goes with a settlement or an outpost is `handover`'s to say.

use std::{collections::BTreeSet, fmt::Debug};

use crate::game::{
    events::{EventBuffer, GameEvent},
    state::{TileIndex, World, WorldMut},
};

use super::{
    combat,
    fog::TileVisibility,
    handover,
    ids::{BuildingId, NationId, SettlementId, UnitId},
    settlements::{Settlement, SettlementStage},
};

/// What the scenario makes of a settlement that is taken.
pub trait ConquestRules: Debug {
    /// What becomes of it - or why it cannot be taken.
    fn aftermath(&self, taken: &TakenSettlement) -> Result<Aftermath, String>;
}

/// A settlement about to be taken, as the scenario's rules weigh it: as its old nation had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakenSettlement {
    pub settlement: SettlementId,
    /// The level it was raised to: a capital's too, its role being `capital`.
    pub stage: SettlementStage,
    pub capital: bool,
    /// Its people, across its population groups.
    pub population: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aftermath {
    /// How many of its people leave, out of 100.
    pub leaving: u8,
    pub buildings: BuildingsFate,
}

/// What becomes of the buildings that stand in a settlement that is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingsFate {
    Kept,
    Razed,
}

impl BuildingsFate {
    pub const ALL: [Self; 2] = [Self::Kept, Self::Razed];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Razed => "razed",
        }
    }
}

/// A settlement a nation lost to a rival.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LostSettlement {
    pub settlement: SettlementId,
    /// As it was called then.
    pub name: String,
    pub tile: TileIndex,
    /// The nation that took it.
    pub to: NationId,
}

/// The settlements a nation lost: those since its turn began, and those from the turn before it to that point,
/// which are what its player - or its script - is told of all through the turn. Like `combat::AttacksSuffered`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    told: Vec<LostSettlement>,
    since: Vec<LostSettlement>,
}

impl Losses {
    pub fn told(&self) -> &[LostSettlement] {
        &self.told
    }

    /// Its turn begins: what happened since the last one is what there is to tell.
    pub fn turn_begins(&mut self) {
        self.told = std::mem::take(&mut self.since);
    }
}

/// The tiles of the settlements `nation` could take: entering one stops a unit of its for the turn.
///
/// As things stand, for an order. What a nation knows of it is `seats_seen_by`.
pub fn seats_against(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    seats_of_rivals(world, nation, |_, _| true)
}

/// Those `viewer` can tell of: its own, and the rest on the ground it explored.
pub fn seats_seen_by(world: &World, viewer: NationId, nation: NationId) -> BTreeSet<TileIndex> {
    let fog = world.fog_of(viewer);
    seats_of_rivals(world, nation, |tile, seat| {
        let explored =
            || fog.is_some_and(|fog| fog.visibility(tile as usize) != TileVisibility::Unexplored);
        seat.owner() == viewer || explored()
    })
}

fn seats_of_rivals(
    world: &World,
    nation: NationId,
    is_known: impl Fn(TileIndex, &Settlement) -> bool,
) -> BTreeSet<TileIndex> {
    if world.conquest_rules().is_none() {
        return BTreeSet::new();
    }
    world
        .settlements()
        .iter()
        .filter(|(_, seat)| seat.owner() != nation)
        .filter_map(|(_, seat)| Some((world.tile_index(seat.position())?, seat)))
        .filter(|&(tile, seat)| is_known(tile, seat))
        .map(|(tile, _)| tile)
        .collect()
}

/// Have a unit take the settlement or the outpost it stands on, if a rival has one there and it holds the
/// ground.
pub fn take_ground(world: &mut WorldMut<'_>, unit: UnitId, events: &mut EventBuffer) {
    let state = world.world();
    if state.conquest_rules().is_none() {
        return;
    }
    let units = state.units();
    let Some(unit) = units
        .get(unit)
        .filter(|unit| combat::is_holding(state, unit))
    else {
        return;
    };
    let nation = unit.owner();
    let Some((tile, ground)) = state
        .tile_index(unit.position())
        .zip(state.tile(unit.position()))
    else {
        return;
    };
    let artificial = ground.artificial();
    let seat = artificial.settlement().filter(|&id| {
        let seat = state.settlements().get(id);
        seat.is_some_and(|seat| seat.owner() != nation)
    });
    if let Some(settlement) = seat {
        take_settlement(world, settlement, nation, tile, events);
        return;
    }
    let outpost = artificial.buildings().iter().copied().find(|&id| {
        let building = state.buildings().get(id);
        building.is_some_and(|building| building.is_outpost() && building.owner() != nation)
    });
    if let Some(outpost) = outpost {
        take_outpost(world, outpost, nation, tile, events);
    }
}

fn take_outpost(
    world: &mut WorldMut<'_>,
    id: BuildingId,
    nation: NationId,
    tile: TileIndex,
    events: &mut EventBuffer,
) {
    let Some(outpost) = world.world().buildings().get(id) else {
        return;
    };
    let from = outpost.owner();
    handover::outpost(world, id, nation);
    events.push(GameEvent::OutpostTaken {
        nation,
        from,
        building: id,
        tile,
    });
}

fn take_settlement(
    world: &mut WorldMut<'_>,
    id: SettlementId,
    nation: NationId,
    tile: TileIndex,
    events: &mut EventBuffer,
) {
    let state = world.world();
    let Some((seat, rules)) = state.settlements().get(id).zip(state.conquest_rules()) else {
        return;
    };
    let (from, name) = (seat.owner(), seat.name().to_string());
    let old_nation = state.nations().get(from);
    let taken = TakenSettlement {
        settlement: id,
        stage: seat.stage(),
        capital: old_nation.is_some_and(|nation| nation.capital() == Some(id)),
        population: state.population_of(seat),
    };
    let aftermath = match rules.aftermath(&taken) {
        Ok(aftermath) => aftermath,
        Err(reason) => {
            events.push(GameEvent::Log {
                nation: Some(nation),
                message: format!("{name} cannot be taken: {reason}."),
            });
            return;
        }
    };

    handover::settlement(world, id, nation);
    drop_works(world, id, aftermath.buildings);
    let leaving = u64::from(taken.population) * u64::from(aftermath.leaving.min(100)) / 100;
    if leaving > 0 {
        world.set_population(id, taken.population - leaving as u32);
    }
    world.replace_mayor(id);
    if let Some(bereft) = world.nation_mut(from) {
        bereft.losses_mut().since.push(LostSettlement {
            settlement: id,
            name: name.clone(),
            tile,
            to: nation,
        });
    }

    events.push(GameEvent::SettlementTaken {
        nation,
        from,
        settlement: id,
        tile,
    });
    let state = world.world();
    let left = match leaving {
        0 => String::new(),
        people => format!(" {people} of its people left."),
    };
    let mayor = state.mayor_of(id).map_or_else(String::new, |mayor| {
        format!(" {} runs it from now on.", mayor.id_card().name())
    });
    let taker = state
        .nations()
        .get(nation)
        .map_or("a rival", |taker| taker.name());
    events.push(GameEvent::Log {
        nation: Some(from),
        message: format!("{name} was lost to {taker}."),
    });
    events.push(GameEvent::Log {
        nation: Some(nation),
        message: format!("{name} was taken.{left}{mayor}"),
    });
    let old_nation = world.world().nations().get(from);
    if old_nation.is_some_and(|nation| nation.settlements().is_empty()) {
        fall(world, from, nation, events);
    }
}

/// Take a nation that lost its last settlement out of the game: its units disband for nothing, and its outposts
/// go, with what stands next to them.
fn fall(world: &mut WorldMut<'_>, nation: NationId, by: NationId, events: &mut EventBuffer) {
    let state = world.world();
    let turn = state.turn();
    let units = state.units().iter();
    let units: Vec<UnitId> = units
        .filter(|(_, unit)| unit.owner() == nation)
        .map(|(id, _)| id)
        .collect();
    let buildings = state.buildings().iter();
    let mut buildings: Vec<(bool, BuildingId)> = buildings
        .filter(|(_, building)| building.owner() == nation)
        .map(|(id, building)| (building.is_outpost(), id))
        .collect();
    // an outpost last, once nothing depends on it any more
    buildings.sort_unstable();
    for unit in units {
        world.remove_unit(unit);
    }
    for (_, building) in buildings {
        world.remove_building(building);
    }
    if let Some(nation) = world.nation_mut(nation) {
        nation.fall(turn);
    }
    events.push(GameEvent::NationFell { nation, by });
    if let Some(outcome) = world.world().outcome() {
        let nation = outcome.winner;
        events.push(GameEvent::GameWon { nation });
    }
}

/// What was under way in a settlement is lost: its own works, the unit it was raising, the districts being laid
/// out and the buildings under construction - and those that stand as well, if they are razed.
fn drop_works(world: &mut WorldMut<'_>, id: SettlementId, fate: BuildingsFate) {
    if let Some(seat) = world.settlement_mut(id) {
        seat.drop_works();
    }
    let state = world.world();
    let unfinished: Vec<_> = state
        .districts_of(id)
        .into_iter()
        .filter(|(_, district)| !district.is_laid_out())
        .map(|(tile, _)| tile)
        .collect();
    let buildings: Vec<(BuildingId, bool)> = state
        .buildings()
        .iter()
        .filter(|(_, building)| building.settlement() == Some(id))
        .map(|(id, building)| (id, building.is_operating() && fate == BuildingsFate::Kept))
        .collect();
    for tile in unfinished {
        if let Some(ground) = world.tile_mut(tile) {
            ground.artificial_mut().set_district(None);
        }
    }
    for (id, stands) in buildings {
        if !stands {
            world.remove_building(id);
        } else if let Some(building) = world.building_mut(id) {
            building.drop_works();
        }
    }
}

#[cfg(test)]
mod tests;

//! Where units move and fight: all that movement and combat read, and nothing else.
//!
//! The rules ask a `Theatre`, not the `World`, so that the very same ones answer whoever asks: an order, which is
//! judged on the world as things stand (`Truth`); a forecast or the preview of a move, on what a nation knows of
//! it (`KnownTo`); and a plan, on a field that is only imagined, once a unit has gone there or an enemy has been
//! driven off (the `Board` of the `ai` crate).

use std::collections::BTreeSet;

use crate::{
    game::state::{TileIndex, World},
    hex_map::{
        coordinates::CubeCoords, shape::RectangularHexMapShape, terrain::TerrainKind,
        vegetation::Vegetation,
    },
};

use super::{
    combat::CombatRules,
    experience::Tiers,
    fog::TileVisibility,
    ids::{NationId, SimulationID, UnitId},
    military::{Unit, UnitTemplate},
    outposts::{self, OutpostLevel},
    raiders::truces,
    roads::Exits,
};

pub trait Theatre {
    fn shape(&self) -> RectangularHexMapShape;

    /// The scenario's; without any, units neither fight nor hold any ground.
    fn combat_rules(&self) -> Option<&CombatRules>;

    /// What experience makes of units there.
    fn tiers(&self) -> &Tiers;

    fn unit_template(&self, id: &SimulationID) -> Option<&UnitTemplate>;

    /// What a tile is made of, whether or not anyone explored it.
    fn ground(&self, tile: TileIndex) -> Option<Ground>;

    /// Whether whoever this is told to has explored a tile: a move is only planned over those.
    fn is_explored(&self, tile: TileIndex) -> bool;

    /// The units there are to reckon with, in ID order.
    fn units(&self) -> impl Iterator<Item = (UnitId, &Unit)>;

    /// One of those.
    fn unit(&self, id: UnitId) -> Option<&Unit>;

    /// The tiles besides theirs that a nation's units do not enter: those of the units it has yet to see. A step
    /// its order would be refused is not one to promise.
    fn barred_to(&self, nation: NationId) -> Vec<TileIndex>;

    /// The tiles of the settlements, with whose each is.
    fn seats(&self) -> impl Iterator<Item = (TileIndex, NationId)>;

    /// Whether entering a rival's takes it.
    fn is_conquest_on(&self) -> bool;

    fn posts(&self) -> impl Iterator<Item = Post>;

    /// Whether a nation's supply reaches a tile.
    fn supplies(&self, nation: NationId, tile: TileIndex) -> bool;

    /// Whether raiders were paid to leave a nation alone: see `truces`.
    fn is_paid_off(&self, raiders: NationId, nation: NationId) -> bool;
}

/// What a tile is made of, for a unit that enters it, leaves it or defends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    pub terrain: TerrainKind,
    pub vegetation: Vegetation,
    pub exits: Exits,
}

/// An outpost, and what it does for the units around it: nothing for one that does not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Post {
    pub tile: TileIndex,
    pub owner: NationId,
    /// Whether a rival's unit has to stop next to it.
    pub stops_rivals: bool,
    /// How much harder it makes attacking a unit of its nation's that stands on it.
    pub shelters: u8,
}

/// The world as things stand.
#[derive(Clone, Copy, Debug)]
pub struct Truth<'a>(pub &'a World);

impl Theatre for Truth<'_> {
    fn shape(&self) -> RectangularHexMapShape {
        self.0.shape()
    }

    fn combat_rules(&self) -> Option<&CombatRules> {
        self.0.combat_rules()
    }

    fn tiers(&self) -> &Tiers {
        self.0.tiers()
    }

    fn unit_template(&self, id: &SimulationID) -> Option<&UnitTemplate> {
        self.0.unit_template(id)
    }

    fn ground(&self, tile: TileIndex) -> Option<Ground> {
        ground_of(self.0, tile)
    }

    fn is_explored(&self, _tile: TileIndex) -> bool {
        true
    }

    fn units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.0.units().iter()
    }

    fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.0.units().get(id)
    }

    fn barred_to(&self, _nation: NationId) -> Vec<TileIndex> {
        Vec::new()
    }

    fn seats(&self) -> impl Iterator<Item = (TileIndex, NationId)> {
        seats_of(self.0)
    }

    fn is_conquest_on(&self) -> bool {
        self.0.conquest_rules().is_some()
    }

    fn posts(&self) -> impl Iterator<Item = Post> {
        let outposts = self.0.buildings().iter();
        outposts
            .filter(|(_, building)| building.is_outpost())
            .filter_map(|(_, building)| {
                let tile = self.0.tile_index(building.position())?;
                let level = outposts::at_work(self.0, building);
                Some(Post::new(tile, building.owner(), level))
            })
    }

    fn supplies(&self, nation: NationId, tile: TileIndex) -> bool {
        supplies(self.0, nation, tile)
    }

    fn is_paid_off(&self, raiders: NationId, nation: NationId) -> bool {
        truces::left(self.0, raiders, nation).is_some()
    }
}

/// The world as a nation knows it: units out of its sight are not there, a rival's fort is taken to work, and so
/// on. What a nation cannot tell but the rules need - how far a rival's supply goes, the ground a rival could
/// fall back over - is as it is: an answer drawn from it is no more than what its player is shown already.
#[derive(Clone, Copy, Debug)]
pub struct KnownTo<'a> {
    pub world: &'a World,
    pub nation: NationId,
}

impl KnownTo<'_> {
    fn visibility(&self, tile: TileIndex) -> TileVisibility {
        let fog = self.world.fog_of(self.nation);
        fog.map_or(TileVisibility::Unexplored, |fog| {
            fog.visibility(tile as usize)
        })
    }

    /// A nation always knows where its own units are.
    fn sees(&self, unit: &Unit) -> bool {
        let tile = self.world.tile_index(unit.position());
        unit.owner() == self.nation
            || tile.is_some_and(|tile| self.visibility(tile) == TileVisibility::Visible)
    }
}

impl Theatre for KnownTo<'_> {
    fn shape(&self) -> RectangularHexMapShape {
        self.world.shape()
    }

    fn combat_rules(&self) -> Option<&CombatRules> {
        self.world.combat_rules()
    }

    fn tiers(&self) -> &Tiers {
        self.world.tiers()
    }

    fn unit_template(&self, id: &SimulationID) -> Option<&UnitTemplate> {
        self.world.unit_template(id)
    }

    fn ground(&self, tile: TileIndex) -> Option<Ground> {
        ground_of(self.world, tile)
    }

    fn is_explored(&self, tile: TileIndex) -> bool {
        self.visibility(tile) != TileVisibility::Unexplored
    }

    fn units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        let units = self.world.units().iter();
        units.filter(|(_, unit)| self.sees(unit))
    }

    fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.world.units().get(id).filter(|unit| self.sees(unit))
    }

    fn barred_to(&self, nation: NationId) -> Vec<TileIndex> {
        // what bars a rival's way is not told: it would say where its other units are
        if nation != self.nation {
            return Vec::new();
        }
        let units = self.world.units().iter();
        units
            .filter(|(_, unit)| !self.sees(unit))
            .filter_map(|(_, unit)| self.world.tile_index(unit.position()))
            .collect()
    }

    fn seats(&self) -> impl Iterator<Item = (TileIndex, NationId)> {
        seats_of(self.world).filter(|&(tile, owner)| owner == self.nation || self.is_explored(tile))
    }

    fn is_conquest_on(&self) -> bool {
        self.world.conquest_rules().is_some()
    }

    fn posts(&self) -> impl Iterator<Item = Post> {
        let outposts = self.world.buildings().iter();
        outposts
            .filter(|(_, building)| building.is_outpost())
            .filter_map(|(_, building)| {
                let tile = self.world.tile_index(building.position())?;
                let owner = building.owner();
                // of its own, it knows which work
                let level = if owner == self.nation {
                    outposts::at_work(self.world, building)
                } else if self.is_explored(tile) {
                    outposts::level_of(self.world, building)
                } else {
                    return None;
                };
                Some(Post::new(tile, owner, level))
            })
    }

    fn supplies(&self, nation: NationId, tile: TileIndex) -> bool {
        supplies(self.world, nation, tile)
    }

    fn is_paid_off(&self, raiders: NationId, nation: NationId) -> bool {
        // what others paid is not told
        let is_known = [raiders, nation].contains(&self.nation);
        is_known && truces::left(self.world, raiders, nation).is_some()
    }
}

impl Post {
    fn new(tile: TileIndex, owner: NationId, level: Option<&OutpostLevel>) -> Self {
        Self {
            tile,
            owner,
            stops_rivals: level.is_some_and(|level| level.stops_rivals),
            shelters: level.map_or(0, |level| level.shelters),
        }
    }
}

fn ground_of(world: &World, tile: TileIndex) -> Option<Ground> {
    let tile = world.tile(world.tile_coords(tile)?)?;
    Some(Ground {
        terrain: tile.natural().terrain(),
        vegetation: tile.natural().vegetation(),
        exits: tile.artificial().exits(),
    })
}

fn seats_of(world: &World) -> impl Iterator<Item = (TileIndex, NationId)> {
    let seats = world.settlements().iter();
    seats.filter_map(|(_, seat)| Some((world.tile_index(seat.position())?, seat.owner())))
}

fn supplies(world: &World, nation: NationId, tile: TileIndex) -> bool {
    let area = world.supply_of(nation);
    area.is_some_and(|area| area.contains(tile as usize))
}

/// Every tile within `radius` of `center`, itself included, wrapping around east-west: in ascending order.
pub fn tiles_within(
    shape: RectangularHexMapShape,
    center: TileIndex,
    radius: u32,
) -> BTreeSet<TileIndex> {
    let mut seen = BTreeSet::from([center]);
    let mut frontier: Vec<CubeCoords> = shape.coords_at(center).into_iter().collect();
    for _ in 0..radius {
        let around = frontier.iter().flat_map(|&coords| shape.neighbors(coords));
        let around: Vec<CubeCoords> = around.collect();
        frontier = around
            .into_iter()
            .filter(|&coords| shape.index_of(coords).is_some_and(|tile| seen.insert(tile)))
            .collect();
    }
    seen
}

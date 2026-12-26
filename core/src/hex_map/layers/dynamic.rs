//! The dynamic layer of an `HexMap` will involve geographically static, artificially built objects like buildings.
//!
//! A tile only ever *references* what stands on it: the entities themselves live in the `World`'s
//! stores. Owning them here would give every entity two owners, and would make a tile impossible to
//! hand out for the cheap, copy-free projection the client reads.

use crate::simulation::{
    districts::District,
    ids::{BuildingId, InfrastructureId, NationId, SettlementId},
    roads::{Edge, Exits},
};

#[derive(Debug, Default)]
pub struct HexMapArtificialTileData {
    owner: Option<NationId>,
    /// The outpost that holds it for its owner, if it is an outpost's land rather than a settlement's:
    /// gone with the outpost, see `simulation::outposts`.
    held_by: Option<BuildingId>,
    infrastructure: Vec<InfrastructureId>,
    settlement: Option<SettlementId>,
    /// Unlike what else stands on a tile, kept here rather than referenced: a district is a state
    /// of its tile, see `simulation::districts`.
    district: Option<District>,
    buildings: Vec<BuildingId>,
    /// The edges its streets leave by, worked out from the districts: see `simulation::roads`.
    streets: Exits,
    /// The edges the roads laid on it leave by.
    roads: Exits,
}

impl HexMapArtificialTileData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn owner(&self) -> Option<NationId> {
        self.owner
    }

    pub fn set_owner(&mut self, owner: Option<NationId>) {
        self.owner = owner;
    }

    pub fn held_by(&self) -> Option<BuildingId> {
        self.held_by
    }

    pub fn set_held_by(&mut self, outpost: Option<BuildingId>) {
        self.held_by = outpost;
    }

    pub fn infrastructure(&self) -> &[InfrastructureId] {
        &self.infrastructure
    }

    pub fn add_infrastructure(&mut self, infrastructure: InfrastructureId) {
        self.infrastructure.push(infrastructure);
    }

    pub fn settlement(&self) -> Option<SettlementId> {
        self.settlement
    }

    pub fn set_settlement(&mut self, settlement: Option<SettlementId>) {
        self.settlement = settlement;
    }

    pub fn district(&self) -> Option<&District> {
        self.district.as_ref()
    }

    pub fn district_mut(&mut self) -> Option<&mut District> {
        self.district.as_mut()
    }

    pub fn set_district(&mut self, district: Option<District>) {
        self.district = district;
    }

    pub fn buildings(&self) -> &[BuildingId] {
        &self.buildings
    }

    pub fn add_building(&mut self, building: BuildingId) {
        self.buildings.push(building);
    }

    pub fn remove_building(&mut self, building: BuildingId) {
        self.buildings.retain(|&standing| standing != building);
    }

    /// Every edge a road leaves it by, streets included: they are all the same to go along.
    pub fn exits(&self) -> Exits {
        self.streets | self.roads
    }

    pub fn streets(&self) -> Exits {
        self.streets
    }

    pub fn set_streets(&mut self, exits: Exits) {
        self.streets = exits;
    }

    /// Lay a road out of the tile by one more edge: see `simulation::roads::link`.
    pub fn add_road(&mut self, edge: Edge) {
        self.roads |= 1 << edge;
    }
}

//! What one nation is shown of the world.
//!
//! Two shapes, one rule: a projection is always built **for a viewing nation**, and never contains
//! anything that nation cannot see. Shipping the whole world and hiding it client-side would be
//! simpler and would survive exactly until someone opens the devtools. The one exception is asked for
//! by name: the debug menu's whole map, see `Viewer`.
//!
//! The buffers are structure-of-arrays on purpose. They cross into JavaScript as typed arrays, one
//! copy each, and a 1024x1024 map is a million tiles: an object per tile is not an option. The dense
//! IDs of `simulation::ids` are what makes this cheap, since an ID is already an index.

use crate::{
    game::{
        GameTurnScalar,
        journal::{StateVersion, TurnChanges},
        state::{Outcome, TileIndex, World},
    },
    simulation::{
        buildings::{Building, BuildingFigures, BuildingLevel, BuildingTemplate, HaltCause},
        combat::CombatRules,
        conquest::Fall,
        districts::{self, DistrictTerms},
        economy::{self, ConstructionCosts, MaintenanceCosts, NationForecast, Share},
        effects::{Effects, Figure},
        experience::{Tier, is_dug_in},
        fog::TileVisibility,
        ids::{BuildingId, DepositId, EntityRef, NationId, SettlementId, SimulationID, UnitId},
        incidents::{Waiting, consequences::Lasting},
        market::Market,
        military::{Recruitment, Unit},
        people::{
            leaders::{Gender, Leader},
            rules::Need,
            traits::Trait,
        },
        power::{Consumer, Grid},
        recruiting,
        research::Technology,
        resources::{Resource, ResourceData, ResourceDataStore, ResourceDeposit, ResourceQuantity},
        roads::planning::{self, RoadRules},
        settlements::{Settlement, SettlementLevel, SettlementStage},
        storage,
        theatre::Truth,
    },
};
use std::collections::{BTreeMap, BTreeSet};

mod raiders;

pub use raiders::{LairMeta, RaidMeta, SeenLair};

/// The "no nation" value of the owner buffers: the sentinel `NationId` reserves (see `EntityIndex`).
pub const NO_NATION: u16 = u16::MAX;

/// The kind of a building whose template is not registered, which only a corrupt world produces.
pub const UNKNOWN_BUILDING_KIND: u8 = u8::MAX;

/// The kind of a unit whose template is not registered, likewise.
pub const UNKNOWN_UNIT_KIND: u8 = u8::MAX;

/// The resource of a deposit holding none, which only a corrupt world produces.
pub const UNKNOWN_RESOURCE: u8 = u8::MAX;

/// The turns-left value of a deposit nothing draws on.
pub const NO_TURNS_LEFT: u16 = u16::MAX;

/// Who a projection is for, and how much of the map it shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub nation: NationId,
    /// Show the whole map as if all of it were in sight, rather than what the nation knows of it: for
    /// debugging. The `visibility` buffers still tell what it really sees, which its orders are judged by, and
    /// what is only told of its own is still not told of the others.
    pub whole_map: bool,
}

impl From<NationId> for Viewer {
    fn from(nation: NationId) -> Self {
        Self {
            nation,
            whole_map: false,
        }
    }
}

impl Viewer {
    /// Whether it is shown the ground of a tile, and what does not move on it.
    fn knows(self, world: &World, index: TileIndex) -> bool {
        self.whole_map
            || visibility_of(world, self.nation, index as usize) != TileVisibility::Unexplored
    }

    /// Whether it is shown the units on a tile.
    fn watches(self, world: &World, index: TileIndex) -> bool {
        self.whole_map
            || visibility_of(world, self.nation, index as usize) == TileVisibility::Visible
    }
}

/// What a unit template tells the client: enough to name a unit and to show its figures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTemplateMeta {
    /// What an order to raise one names it by: its ID.
    pub id: String,
    pub r#type: String,
    pub movement: u8,
    pub sight: u8,
    /// Companies a unit is recruited with.
    pub companies: u8,
    /// What each of them counts for, when it attacks and when it is attacked.
    pub attack: u8,
    pub defence: u8,
    pub armored: bool,
    /// Whether it gets over mountains.
    pub climbs: bool,
    /// What one takes every turn.
    pub upkeep: MaintenanceCosts,
    /// What raising one asks; `None` for one no settlement raises.
    pub recruitment: Option<Recruitment>,
}

/// What a building template tells the client: what to order it by, what it is called, what it
/// extracts, and every level - the sprite it is drawn with, and the figures the panels show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingTemplateMeta {
    /// What a construct order names it by: its ID, which a scenario may give a type of another's.
    pub id: String,
    pub r#type: String,
    pub deposit: Option<Resource>,
    /// The ID of the outposts it stands beside, for one that does.
    pub beside: Option<String>,
    /// Whether it is a lair of raiders', which nobody orders.
    pub lair: bool,
    pub levels: Vec<BuildingLevel>,
}

/// Bits of the per-building state buffer.
pub mod building_states {
    /// Its first construction is under way: it is level 0, and works nothing yet.
    pub const UNDER_CONSTRUCTION: u8 = 1 << 0;
    /// An upgrade is under way: it works at its level meanwhile.
    pub const UPGRADING: u8 = 1 << 1;
    /// Its maintenance went unpaid: it makes nothing. Only ever set for its owner, like the next two.
    pub const HALTED: u8 = 1 << 2;
    /// Its owner switched it off: it pays, makes and draws nothing.
    pub const SWITCHED_OFF: u8 = 1 << 3;
    /// It went without electricity: it makes nothing.
    pub const UNPOWERED: u8 = 1 << 4;
}

/// Bits of the per-tile flags buffer.
pub mod tile_flags {
    pub const SETTLEMENT: u8 = 1 << 0;
    pub const BUILDING: u8 = 1 << 1;
    /// In supply of the viewer's own nation: a rival's supply is not for it to know.
    pub const SUPPLIED: u8 = 1 << 2;
    pub const INFRASTRUCTURE: u8 = 1 << 3;
    pub const DEPOSIT: u8 = 1 << 4;
    /// A district is laid out on it, or is being: see `DISTRICT_WORKS`.
    pub const DISTRICT: u8 = 1 << 5;
    /// Its district is still being laid out: nothing can be built on it yet.
    pub const DISTRICT_WORKS: u8 = 1 << 6;
}

/// Past this share of the map being dirty, a delta costs more than a snapshot.
const FULL_SNAPSHOT_DIRTY_RATIO: f32 = 0.2;

/// A stockpile, and what the next turn does to it: `income - depletion` is the change it will see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceMeta {
    pub resource: Resource,
    pub quantity: ResourceQuantity,
    /// Gained next turn: the nation's income, and what its buildings make (see `economy::forecast`).
    pub income: ResourceQuantity,
    /// Lost next turn: the nation's depletion, its buildings' maintenance and its units' upkeep.
    pub depletion: ResourceQuantity,
    /// The most of it the nation has room for next turn; `None` without a limit.
    pub limit: Option<ResourceQuantity>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NationMeta {
    pub id: u16,
    pub name: String,
    /// Which side of raiders it is, "bandits" for instance; `None` for a nation that plays to win.
    pub raiders: Option<String>,
    /// Its capital, once the viewer knows where it stands.
    pub capital: Option<u32>,
    /// How it fell, which everyone is told; `None` while it stands.
    pub fallen: Option<Fall>,
    /// Stockpiles, only for the viewer: what another nation holds is not public knowledge.
    pub resources: Vec<ResourceMeta>,
    /// What its electricity comes to next turn, which is no stockpile. Only for the viewer, likewise.
    pub grid: Option<Grid>,
    /// What each of its settlements' next district asks. Only for the viewer, likewise.
    pub district_offers: Vec<DistrictOfferMeta>,
    /// Its outposts, and what one more asks. Only for the viewer, likewise.
    pub outposts: Option<OutpostsMeta>,
    /// What its units take, and those that go without. Only for the viewer, likewise.
    pub payroll: Option<PayrollMeta>,
    /// What laying a road asks, and those it is laying: none in a scenario without any. Only for the
    /// viewer, likewise.
    pub roads: Option<RoadsMeta>,
    /// The market as it has it: none in a scenario without one. Only for the viewer, likewise.
    pub market: Option<Market>,
    /// What it knows and learns: none in a scenario without research. Only for the viewer, likewise.
    pub research: Option<ResearchMeta>,
    /// The events that wait for its answer, the oldest first: what each option does is what it comes to as things
    /// stand, and nothing nobody is to know. Only for the viewer, likewise.
    pub waiting: Vec<Waiting>,
    /// What events left to move its figures for a while, by the turns each still counts for. Only for the viewer,
    /// likewise.
    pub lasting: Vec<(GameTurnScalar, Lasting)>,
    /// The raids there are against it. Only for the viewer, likewise.
    pub raids: Vec<RaidMeta>,
    /// The raiders that leave it alone, each for how many turns still, this one included. Only for the viewer,
    /// likewise.
    pub truces: BTreeMap<u16, GameTurnScalar>,
}

/// What a nation's units take of its next turn, all together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PayrollMeta {
    pub paid: BTreeMap<Resource, ResourceQuantity>,
    /// Those that went unpaid the last turn, in ID order.
    pub unpaid: Vec<u32>,
    /// Those there will be nothing left for the next one, likewise.
    pub short: Vec<u32>,
}

/// The roads a nation can lay, by the scenario's rules, and those it has under way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadsMeta {
    pub rules: RoadRules,
    /// In the order they were asked for.
    pub works: Vec<RoadWorksMeta>,
}

/// A road being laid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadWorksMeta {
    /// What is left to lay, from the tile it has reached.
    pub path: Vec<TileIndex>,
    /// The tile being worked on.
    pub front: TileIndex,
    pub turns_left: u16,
    pub turns_total: u16,
}

/// What a nation has out of its settlements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutpostsMeta {
    /// What the next one costs on top of its template's price, by the scenario's rules - or why there
    /// cannot be one: the terms its order will be judged by.
    pub surcharge: Result<ConstructionCosts, String>,
    /// In ID order, those still being built included, and what stands beside them.
    pub buildings: Vec<BuildingShare>,
    /// The outpost each building beside one works with.
    pub hosts: BTreeMap<u32, u32>,
    /// Those cut off, and the buildings on land they opened that stop with them (see
    /// `outposts::cut_off`).
    pub cut_off: Vec<u32>,
    /// What each level of the outposts, and of what stands beside them, comes to for the nation: like
    /// `SettlementHoldings::building_figures`, which has the others.
    pub building_figures: BTreeMap<String, Vec<BuildingFigures>>,
}

/// What a nation knows and learns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchMeta {
    /// The points its next turn gives.
    pub points: Figure,
    /// Technologies by their IDs, as in `SnapshotMeta::technologies`.
    pub known: Vec<String>,
    /// What it already put into those it does not know yet.
    pub progress: BTreeMap<String, Figure>,
    /// Those it researches, one after the other.
    pub queue: Vec<String>,
    /// The points of its last turn that went to nothing.
    pub lost: Figure,
}

/// What one settlement's next district costs and takes, by the scenario's rules - or why it cannot
/// have one: the terms its order will be judged by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistrictOfferMeta {
    pub settlement: u32,
    /// The tiles it could go on, in tile order, whatever its terms.
    pub sites: Vec<TileIndex>,
    /// How many rings around the settlement it lays districts out on as things stand: 1, then 2 once
    /// the first has no room left.
    pub rings: u32,
    pub terms: Result<DistrictTerms, String>,
    /// The people it would house once laid out.
    pub housing: u32,
}

/// A settlement the viewer knows of: its name, and for the viewer's own what it is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementMeta {
    pub id: u32,
    pub name: String,
    /// Only for the viewer's own: what a rival's settlement makes is not public knowledge.
    pub holdings: Option<SettlementHoldings>,
}

/// What belongs to a settlement, and what each part of it changes of the next turn (see
/// `economy::Share`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementHoldings {
    /// The level it was raised to.
    pub level: SettlementLevelMeta,
    /// What it can be raised to next, whether or not it can be yet; none at the last level.
    pub next_level: Option<SettlementLevelMeta>,
    /// Turns the works raising it have left, and take in all; zero without any, as for a building.
    pub turns_left: u16,
    pub turns_total: u16,
    /// The unit it is raising, if it is.
    pub raising: Option<RaisingMeta>,
    /// The people it can raise units out of; `None` at a level that raises none.
    pub recruits: Option<u32>,
    pub people: PeopleMeta,
    /// The most districts it can have, with its level and its people.
    pub most_districts: u8,
    /// The people it takes for one more; `None` when it takes its next level.
    pub more_districts_at: Option<u32>,
    /// Its districts in tile order, those being laid out included.
    pub districts: Vec<DistrictMeta>,
    /// What it takes itself, its people and its buildings aside.
    pub own: BTreeMap<Resource, i64>,
    /// Its buildings in ID order, those still being built included.
    pub buildings: Vec<BuildingShare>,
    /// Who runs it; none in a scenario without any mayors.
    pub mayor: Option<LeaderMeta>,
    /// What each level of each building template comes to in it, by the template's name: what
    /// `SnapshotMeta::building_templates` says before anything moves it. An outpost belongs to no
    /// settlement, and is left out.
    pub building_figures: BTreeMap<String, Vec<BuildingFigures>>,
}

/// A unit a settlement is raising.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaisingMeta {
    /// Its rank among the unit templates, as in the `unit_kinds` buffers.
    pub kind: u8,
    pub turns_left: u16,
    pub turns_total: u16,
}

/// Who leads something: a settlement, for now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaderMeta {
    /// What their portrait goes by, with their gender: see `IndividualIDCard::number`.
    pub number: u32,
    pub name: String,
    pub gender: Gender,
    pub traits: Vec<Trait>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictMeta {
    pub tile: TileIndex,
    /// Turns its works have left, and take in all; zero once it is laid out, as for a building.
    pub turns_left: u16,
    pub turns_total: u16,
}

/// A level of a settlement's, by the scenario's rules: what it takes to be raised to, and what it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementLevelMeta {
    pub stage: SettlementStage,
    pub rules: SettlementLevel,
}

/// The people of a settlement, and what the next turn does to them (see `economy::forecast`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeopleMeta {
    pub count: u32,
    /// How many more there are next turn, or fewer.
    pub change: i32,
    /// What they want for, the most pressing first; empty when they grow as fast as they can.
    pub wants: Vec<Need>,
    /// Whether they go unfed.
    pub starving: bool,
    /// How many are housed by the settlement itself, by its districts and by its buildings at work.
    pub housed_by_level: u32,
    pub housed_by_districts: u32,
    pub housed_by_buildings: u32,
    /// What they eat and drink, whether or not there is enough of it.
    pub meals: BTreeMap<Resource, ResourceQuantity>,
    /// What they change of the turn: their taxes, less what they do eat and drink.
    pub changes: BTreeMap<Resource, i64>,
    /// The points of research they make.
    pub research: Figure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingShare {
    pub id: u32,
    pub changes: BTreeMap<Resource, i64>,
    /// The points of research it makes.
    pub research: Figure,
}

impl BuildingShare {
    fn of(id: BuildingId, forecast: &NationForecast) -> Self {
        let share = forecast.share_of(Consumer::Building(id));
        Self {
            id: id.raw(),
            changes: share.changes,
            research: share.research,
        }
    }
}

/// The small, irregular part of a projection, which travels as JSON rather than as a buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotMeta {
    pub version: StateVersion,
    pub turn: GameTurnScalar,
    pub viewer: u16,
    /// Whether the whole map is shown: see `Viewer`.
    pub whole_map: bool,
    pub active_nation: u16,
    pub nations: Vec<NationMeta>,
    /// The settlements on explored tiles, in ID order: those of the `settlement_ids` buffers.
    pub settlements: Vec<SettlementMeta>,
    /// The lairs of raiders' on explored tiles, in ID order.
    pub lairs: Vec<LairMeta>,
    /// The registered building templates, in the fixed order the `building_kinds` buffers index
    /// into. Templates are script-defined, so the list is the game's rather than a hardcoded enum;
    /// it is small and never changes during a playthrough.
    pub building_templates: Vec<BuildingTemplateMeta>,
    /// The registered unit templates, in the fixed order the `unit_kinds` buffers index into. Same
    /// reasoning as `building_templates`.
    pub unit_templates: Vec<UnitTemplateMeta>,
    /// The tiers of experience units go through, in order, which the `unit_tiers` buffers index into: none in a scenario
    /// without any.
    pub tiers: Vec<Tier>,
    /// What there is to research, in the order the scenario defines it: likewise.
    pub technologies: Vec<Technology>,
    /// The scenario's figures for combat, the game's rules likewise; `None` when it has none.
    pub combat: Option<CombatRules>,
    /// How the game ended; `None` while it goes on.
    pub outcome: Option<Outcome>,
}

/// Everything the viewer can see, from scratch.
#[derive(Clone, Debug)]
pub struct WorldSnapshot {
    pub meta: SnapshotMeta,
    pub columns: i16,
    pub rows: i16,
    /// In meters, zeroed on tiles the viewer has never explored.
    pub elevations: Vec<i16>,
    /// `TileVisibility` discriminants.
    pub visibility: Vec<u8>,
    /// Owning nation per tile, `NO_NATION` where none or unknown.
    pub tile_owner: Vec<u16>,
    /// Nation whose sphere of influence holds each tile (see `WorldGenesis`), `NO_NATION` where
    /// none or unknown: the viewer's own sphere everywhere, a rival's only once the tile is explored.
    pub tile_sphere: Vec<u16>,
    /// `tile_flags` bits.
    pub tile_flags: Vec<u8>,
    /// The edges a road leaves each tile by, streets included (see `roads::Exits`): none on a tile the
    /// viewer has never explored.
    pub tile_roads: Vec<u8>,
    pub unit_ids: Vec<u32>,
    pub unit_tiles: Vec<u32>,
    pub unit_owners: Vec<u16>,
    /// `Strength`: every company, then those suppressed and those lost - the viewer's own units'
    /// and a rival's alike, since what is in sight is in sight.
    pub unit_companies: Vec<u8>,
    pub unit_suppressed: Vec<u8>,
    pub unit_lost: Vec<u8>,
    /// Indices into the meta's `unit_templates`, or `UNKNOWN_UNIT_KIND`.
    pub unit_kinds: Vec<u8>,
    /// Movement left this turn, in half points: see `movement::POINT`.
    pub unit_movement_left: Vec<u8>,
    /// `Unit::turns_unsupplied`, capped at 255; zero for a rival's, whose supply is its own to know.
    pub unit_turns_unsupplied: Vec<u8>,
    /// The rank of each unit's tier in the meta's `tiers`, whoever's it is.
    pub unit_tiers: Vec<u8>,
    /// `Unit::experience`; zero for a rival's, which shows its tier alone.
    pub unit_experience: Vec<u32>,
    /// `unit_states` bits.
    pub unit_states: Vec<u8>,
    pub settlement_ids: Vec<u32>,
    pub settlement_tiles: Vec<u32>,
    pub settlement_owners: Vec<u16>,
    /// `SettlementStage` discriminants.
    pub settlement_stages: Vec<u8>,
    pub building_ids: Vec<u32>,
    pub building_tiles: Vec<u32>,
    pub building_owners: Vec<u16>,
    /// Indices into the meta's `building_templates`, or `UNKNOWN_BUILDING_KIND`.
    pub building_kinds: Vec<u8>,
    /// `Building::level`: 0 while it is first being built.
    pub building_levels: Vec<u8>,
    /// `building_states` bits: its works, and for the viewer's own whether it runs.
    pub building_states: Vec<u8>,
    /// Turns its works have left, and take in all; zero without works, and for a rival's.
    pub building_turns_left: Vec<u16>,
    pub building_turns_total: Vec<u16>,
    pub deposits: DepositsBuffers,
}

/// What `unit_states` bits mean.
pub mod unit_states {
    /// It has made its attack of the turn. Only ever set for its owner.
    pub const HAS_ATTACKED: u8 = 1 << 0;
    /// It has dug in where it stands, which shows.
    pub const DUG_IN: u8 = 1 << 1;
}

/// The deposits the viewer knows of, as parallel arrays: every deposit on an explored tile.
///
/// Known rather than watched, like settlements: a deposit does not walk away, and the ground the
/// viewer has explored is the ground it has surveyed. TODO: a survey of its own, once there is one.
#[derive(Clone, Debug, Default)]
pub struct DepositsBuffers {
    pub ids: Vec<u32>,
    pub tiles: Vec<u32>,
    /// `Resource` discriminants, in the order of the client's `RESOURCES`, or `UNKNOWN_RESOURCE`.
    pub resources: Vec<u8>,
    /// `ResourceDeposit::level`: 1 to `DEPOSIT_LEVELS`, 0 once exhausted.
    pub levels: Vec<u8>,
    /// The stock left, zero for a deposit that springs back instead.
    pub quantities: Vec<ResourceQuantity>,
    /// What it recharges per turn, zero for a stock.
    pub recharges: Vec<ResourceQuantity>,
    /// `ResourceDeposit::turns_left`, or `NO_TURNS_LEFT`.
    pub turns_left: Vec<u16>,
}

impl DepositsBuffers {
    fn push(&mut self, id: DepositId, tile: TileIndex, deposit: &ResourceDeposit) {
        let resource = deposit.resource();
        let data = resource.and_then(|resource| deposit.resources().get(&resource));
        self.ids.push(id.raw());
        self.tiles.push(tile);
        self.resources
            .push(resource.map_or(UNKNOWN_RESOURCE, |resource| resource as u8));
        self.levels.push(deposit.level());
        self.quantities.push(data.map_or(0, ResourceData::quantity));
        self.recharges
            .push(data.and_then(ResourceData::income).unwrap_or(0));
        self.turns_left
            .push(deposit.turns_left().unwrap_or(NO_TURNS_LEFT));
    }
}

/// What changed for the viewer since a given version.
///
/// The tile arrays are parallel to `tile_indices`, not to the map.
#[derive(Clone, Debug)]
pub struct WorldDelta {
    pub meta: SnapshotMeta,
    pub tile_indices: Vec<TileIndex>,
    pub elevations: Vec<i16>,
    pub visibility: Vec<u8>,
    pub tile_owner: Vec<u16>,
    pub tile_sphere: Vec<u16>,
    pub tile_flags: Vec<u8>,
    pub tile_roads: Vec<u8>,
    pub unit_ids: Vec<u32>,
    pub unit_tiles: Vec<u32>,
    pub unit_owners: Vec<u16>,
    /// `Strength`: every company, then those suppressed and those lost - the viewer's own units'
    /// and a rival's alike, since what is in sight is in sight.
    pub unit_companies: Vec<u8>,
    pub unit_suppressed: Vec<u8>,
    pub unit_lost: Vec<u8>,
    /// Indices into the meta's `unit_templates`, or `UNKNOWN_UNIT_KIND`.
    pub unit_kinds: Vec<u8>,
    /// Movement left this turn, in half points: see `movement::POINT`.
    pub unit_movement_left: Vec<u8>,
    /// `Unit::turns_unsupplied`, capped at 255; zero for a rival's, whose supply is its own to know.
    pub unit_turns_unsupplied: Vec<u8>,
    /// The rank of each unit's tier in the meta's `tiers`, whoever's it is.
    pub unit_tiers: Vec<u8>,
    /// `Unit::experience`; zero for a rival's, which shows its tier alone.
    pub unit_experience: Vec<u32>,
    /// `unit_states` bits.
    pub unit_states: Vec<u8>,
    /// Units the viewer must drop: destroyed, or simply no longer in sight.
    pub units_removed: Vec<u32>,
    pub settlement_ids: Vec<u32>,
    pub settlement_tiles: Vec<u32>,
    pub settlement_owners: Vec<u16>,
    /// `SettlementStage` discriminants.
    pub settlement_stages: Vec<u8>,
    pub settlements_removed: Vec<u32>,
    pub building_ids: Vec<u32>,
    pub building_tiles: Vec<u32>,
    pub building_owners: Vec<u16>,
    /// Indices into the meta's `building_templates`, or `UNKNOWN_BUILDING_KIND`.
    pub building_kinds: Vec<u8>,
    /// `Building::level`: 0 while it is first being built.
    pub building_levels: Vec<u8>,
    /// `building_states` bits: its works, and for the viewer's own whether it runs.
    pub building_states: Vec<u8>,
    /// Turns its works have left, and take in all; zero without works, and for a rival's.
    pub building_turns_left: Vec<u16>,
    pub building_turns_total: Vec<u16>,
    pub buildings_removed: Vec<u32>,
    /// Deposits on the tiles that changed and that the viewer knows: those just explored, and those
    /// an extractor drew on - `deposit_mut` marks the tile. None is ever removed: one run dry stays,
    /// at level 0.
    pub deposits: DepositsBuffers,
}

/// Either a catch-up, or an order to start over.
///
/// Which one it is is **core's** decision, not the client's: one rule, in one place.
#[derive(Clone, Debug)]
pub enum Projection {
    Delta(WorldDelta),
    Full(WorldSnapshot),
}

/// Build everything the viewer can see.
pub fn snapshot(world: &World, viewer: Viewer, version: StateVersion) -> WorldSnapshot {
    let shape = world.shape();
    let tiles_count = world.tiles_count();
    let mut snapshot = WorldSnapshot {
        meta: meta(world, viewer, version),
        columns: shape.columns(),
        rows: shape.rows(),
        elevations: vec![0; tiles_count],
        visibility: vec![TileVisibility::Unexplored as u8; tiles_count],
        tile_owner: vec![NO_NATION; tiles_count],
        tile_sphere: vec![NO_NATION; tiles_count],
        tile_flags: vec![0; tiles_count],
        tile_roads: vec![0; tiles_count],
        unit_ids: Vec::new(),
        unit_tiles: Vec::new(),
        unit_owners: Vec::new(),
        unit_companies: Vec::new(),
        unit_suppressed: Vec::new(),
        unit_lost: Vec::new(),
        unit_kinds: Vec::new(),
        unit_movement_left: Vec::new(),
        unit_turns_unsupplied: Vec::new(),
        unit_tiers: Vec::new(),
        unit_experience: Vec::new(),
        unit_states: Vec::new(),
        settlement_ids: Vec::new(),
        settlement_tiles: Vec::new(),
        settlement_owners: Vec::new(),
        settlement_stages: Vec::new(),
        building_ids: Vec::new(),
        building_tiles: Vec::new(),
        building_owners: Vec::new(),
        building_kinds: Vec::new(),
        building_levels: Vec::new(),
        building_states: Vec::new(),
        building_turns_left: Vec::new(),
        building_turns_total: Vec::new(),
        deposits: DepositsBuffers::default(),
    };

    for (index, coords) in shape.coords().enumerate() {
        let known = viewer.knows(world, index as TileIndex);
        snapshot.visibility[index] = visibility_of(world, viewer.nation, index) as u8;
        snapshot.tile_sphere[index] = sphere_of(world, viewer.nation, index as TileIndex, known);
        if !known {
            continue;
        }
        let Some(tile) = world.tile(coords) else {
            continue;
        };
        snapshot.elevations[index] = tile.elevation();
        snapshot.tile_owner[index] = tile
            .artificial()
            .owner()
            .map_or(NO_NATION, |owner| owner.raw());
        snapshot.tile_flags[index] = flags_of(world, viewer.nation, coords);
        snapshot.tile_roads[index] = tile.artificial().exits();
    }

    let unit_kinds = unit_kinds(world);
    for (id, unit) in world.units().iter() {
        let Some(index) = world.tile_index(unit.position()) else {
            continue;
        };
        // a unit is only ever seen where the viewer is actually looking
        if !viewer.watches(world, index) {
            continue;
        }
        snapshot.unit_ids.push(id.raw());
        snapshot.unit_tiles.push(index);
        snapshot.unit_owners.push(unit.owner().raw());
        let strength = unit.strength();
        snapshot.unit_companies.push(strength.companies());
        snapshot.unit_suppressed.push(strength.suppressed());
        snapshot.unit_lost.push(strength.lost());
        snapshot.unit_kinds.push(unit_kind_of(&unit_kinds, unit));
        snapshot.unit_movement_left.push(unit.movement_left());
        snapshot
            .unit_turns_unsupplied
            .push(turns_unsupplied_of(viewer.nation, unit));
        snapshot.unit_tiers.push(tier_of(world, unit));
        snapshot
            .unit_experience
            .push(experience_of(viewer.nation, unit));
        snapshot
            .unit_states
            .push(unit_state(world, viewer.nation, unit));
    }

    for (id, settlement) in world.settlements().iter() {
        let Some(index) = world.tile_index(settlement.position()) else {
            continue;
        };
        // a settlement stays on the map once seen: it is not going anywhere
        if !viewer.knows(world, index) {
            continue;
        }
        snapshot.settlement_ids.push(id.raw());
        snapshot.settlement_tiles.push(index);
        snapshot.settlement_owners.push(settlement.owner().raw());
        snapshot.settlement_stages.push(settlement.stage() as u8);
    }

    let kinds = building_kinds(world);
    for (id, building) in world.buildings().iter() {
        let Some(index) = world.tile_index(building.position()) else {
            continue;
        };
        // like a settlement: once seen, it stays on the map
        if !viewer.knows(world, index) {
            continue;
        }
        snapshot.building_ids.push(id.raw());
        snapshot.building_tiles.push(index);
        snapshot.building_owners.push(building.owner().raw());
        snapshot.building_kinds.push(kind_of(&kinds, building));
        snapshot.building_levels.push(building.level());
        let (state, turns_left, turns_total) = building_state(building, viewer.nation);
        snapshot.building_states.push(state);
        snapshot.building_turns_left.push(turns_left);
        snapshot.building_turns_total.push(turns_total);
    }

    for (id, deposit) in world.deposits().iter() {
        let Some(index) = world.tile_index(deposit.position()) else {
            continue;
        };
        if viewer.knows(world, index) {
            snapshot.deposits.push(id, index, deposit);
        }
    }

    snapshot
}

/// Build the catch-up for a viewer that last saw `changes`' starting version.
pub fn delta(world: &World, viewer: Viewer, changes: &TurnChanges) -> WorldDelta {
    let mut delta = WorldDelta {
        meta: meta(world, viewer, changes.version()),
        tile_indices: Vec::with_capacity(changes.tiles_count()),
        elevations: Vec::with_capacity(changes.tiles_count()),
        visibility: Vec::with_capacity(changes.tiles_count()),
        tile_owner: Vec::with_capacity(changes.tiles_count()),
        tile_sphere: Vec::with_capacity(changes.tiles_count()),
        tile_flags: Vec::with_capacity(changes.tiles_count()),
        tile_roads: Vec::with_capacity(changes.tiles_count()),
        unit_ids: Vec::new(),
        unit_tiles: Vec::new(),
        unit_owners: Vec::new(),
        unit_companies: Vec::new(),
        unit_suppressed: Vec::new(),
        unit_lost: Vec::new(),
        unit_kinds: Vec::new(),
        unit_movement_left: Vec::new(),
        unit_turns_unsupplied: Vec::new(),
        unit_tiers: Vec::new(),
        unit_experience: Vec::new(),
        unit_states: Vec::new(),
        units_removed: Vec::new(),
        settlement_ids: Vec::new(),
        settlement_tiles: Vec::new(),
        settlement_owners: Vec::new(),
        settlement_stages: Vec::new(),
        settlements_removed: Vec::new(),
        building_ids: Vec::new(),
        building_tiles: Vec::new(),
        building_owners: Vec::new(),
        building_kinds: Vec::new(),
        building_levels: Vec::new(),
        building_states: Vec::new(),
        building_turns_left: Vec::new(),
        building_turns_total: Vec::new(),
        buildings_removed: Vec::new(),
        deposits: DepositsBuffers::default(),
    };

    let dirty_tiles: Vec<TileIndex> = changes.tiles().collect();
    for &index in &dirty_tiles {
        let Some(coords) = world.tile_coords(index) else {
            continue;
        };
        let known = viewer.knows(world, index);
        let visibility = visibility_of(world, viewer.nation, index as usize);
        delta.tile_indices.push(index);
        delta.visibility.push(visibility as u8);
        delta
            .tile_sphere
            .push(sphere_of(world, viewer.nation, index, known));
        if !known {
            delta.elevations.push(0);
            delta.tile_owner.push(NO_NATION);
            delta.tile_flags.push(0);
            delta.tile_roads.push(0);
            continue;
        }
        let elevation = world.tile(coords).map_or(0, |tile| tile.elevation());
        let owner = world
            .tile(coords)
            .and_then(|tile| tile.artificial().owner())
            .map_or(NO_NATION, |owner| owner.raw());
        delta.elevations.push(elevation);
        delta.tile_owner.push(owner);
        delta
            .tile_flags
            .push(flags_of(world, viewer.nation, coords));
        let roads = world
            .tile(coords)
            .map_or(0, |tile| tile.artificial().exits());
        delta.tile_roads.push(roads);
    }

    // Entities the turn touched, plus every entity standing on a tile whose visibility moved: a
    // unit that did not budge while the viewer lost sight of it still has to leave the client's map.
    let mut units: Vec<UnitId> = changes.units().collect();
    let mut settlements: Vec<SettlementId> = changes.settlements().collect();
    let mut buildings: Vec<BuildingId> = changes.buildings().collect();
    // what is gone was not necessarily touched before it went - unless something took its ID since,
    // and is what the client has to be told of
    for entity in changes.removed() {
        match entity {
            EntityRef::Unit(id) if !units.contains(&id) => units.push(id),
            EntityRef::Settlement(id) if !settlements.contains(&id) => settlements.push(id),
            EntityRef::Building(id) if !buildings.contains(&id) => buildings.push(id),
            _ => {}
        }
    }
    for &index in &dirty_tiles {
        for (id, unit) in world.units().iter() {
            if world.tile_index(unit.position()) == Some(index) && !units.contains(&id) {
                units.push(id);
            }
        }
        for (id, settlement) in world.settlements().iter() {
            if world.tile_index(settlement.position()) == Some(index) && !settlements.contains(&id)
            {
                settlements.push(id);
            }
        }
        for (id, building) in world.buildings().iter() {
            if world.tile_index(building.position()) == Some(index) && !buildings.contains(&id) {
                buildings.push(id);
            }
        }
    }
    units.sort_unstable();
    settlements.sort_unstable();
    buildings.sort_unstable();

    for &index in &dirty_tiles {
        if !viewer.knows(world, index) {
            continue;
        }
        let Some(tile) = world
            .tile_coords(index)
            .and_then(|coords| world.tile(coords))
        else {
            continue;
        };
        for &id in tile.natural().deposits() {
            if let Some(deposit) = world.deposits().get(id) {
                delta.deposits.push(id, index, deposit);
            }
        }
    }

    let unit_kinds = unit_kinds(world);
    for id in units {
        match world.units().get(id) {
            Some(unit) => {
                let index = world.tile_index(unit.position());
                let visible = index.is_some_and(|index| viewer.watches(world, index));
                if visible {
                    delta.unit_ids.push(id.raw());
                    delta.unit_tiles.push(index.unwrap_or_default());
                    delta.unit_owners.push(unit.owner().raw());
                    let strength = unit.strength();
                    delta.unit_companies.push(strength.companies());
                    delta.unit_suppressed.push(strength.suppressed());
                    delta.unit_lost.push(strength.lost());
                    delta.unit_kinds.push(unit_kind_of(&unit_kinds, unit));
                    delta.unit_movement_left.push(unit.movement_left());
                    delta
                        .unit_turns_unsupplied
                        .push(turns_unsupplied_of(viewer.nation, unit));
                    delta.unit_tiers.push(tier_of(world, unit));
                    delta
                        .unit_experience
                        .push(experience_of(viewer.nation, unit));
                    delta
                        .unit_states
                        .push(unit_state(world, viewer.nation, unit));
                } else {
                    delta.units_removed.push(id.raw());
                }
            }
            None => delta.units_removed.push(id.raw()),
        }
    }

    for id in settlements {
        match world.settlements().get(id) {
            Some(settlement) => {
                let index = world.tile_index(settlement.position());
                let known = index.is_some_and(|index| viewer.knows(world, index));
                if known {
                    delta.settlement_ids.push(id.raw());
                    delta.settlement_tiles.push(index.unwrap_or_default());
                    delta.settlement_owners.push(settlement.owner().raw());
                    delta.settlement_stages.push(settlement.stage() as u8);
                } else {
                    delta.settlements_removed.push(id.raw());
                }
            }
            None => delta.settlements_removed.push(id.raw()),
        }
    }

    let kinds = building_kinds(world);
    for id in buildings {
        match world.buildings().get(id) {
            Some(building) => {
                let index = world.tile_index(building.position());
                let known = index.is_some_and(|index| viewer.knows(world, index));
                if known {
                    delta.building_ids.push(id.raw());
                    delta.building_tiles.push(index.unwrap_or_default());
                    delta.building_owners.push(building.owner().raw());
                    delta.building_kinds.push(kind_of(&kinds, building));
                    delta.building_levels.push(building.level());
                    let (state, turns_left, turns_total) = building_state(building, viewer.nation);
                    delta.building_states.push(state);
                    delta.building_turns_left.push(turns_left);
                    delta.building_turns_total.push(turns_total);
                } else {
                    delta.buildings_removed.push(id.raw());
                }
            }
            None => delta.buildings_removed.push(id.raw()),
        }
    }

    delta
}

/// Whether a delta of this many dirty tiles is still worth sending.
pub fn delta_is_worth_it(world: &World, changes: &TurnChanges) -> bool {
    let tiles_count = world.tiles_count();
    tiles_count == 0
        || (changes.tiles_count() as f32) < (tiles_count as f32 * FULL_SNAPSHOT_DIRTY_RATIO)
}

/// The rank of every unit template, which is its kind in the buffers (see `SnapshotMeta`).
fn unit_kinds(world: &World) -> BTreeMap<&SimulationID, u8> {
    world
        .unit_templates()
        .enumerate()
        .map(|(rank, (id, _))| (id, rank as u8))
        .collect()
}

fn unit_kind_of(kinds: &BTreeMap<&SimulationID, u8>, unit: &Unit) -> u8 {
    kinds
        .get(unit.template())
        .copied()
        .unwrap_or(UNKNOWN_UNIT_KIND)
}

/// The rank of every building template, which is its kind in the buffers (see `SnapshotMeta`).
fn building_kinds(world: &World) -> BTreeMap<&SimulationID, u8> {
    world
        .building_templates()
        .enumerate()
        .map(|(rank, (id, _))| (id, rank as u8))
        .collect()
}

fn kind_of(kinds: &BTreeMap<&SimulationID, u8>, building: &Building) -> u8 {
    kinds
        .get(building.template())
        .copied()
        .unwrap_or(UNKNOWN_BUILDING_KIND)
}

/// What the viewer is shown of how a building fares: its `building_states` bits, and its works' turns
/// left and total.
///
/// All of it for its own buildings; for a rival's only that works are under way - scaffolding can be
/// seen from across the border, how long it has to go and whether it runs cannot.
fn building_state(building: &Building, viewer: NationId) -> (u8, u16, u16) {
    let mut state = 0;
    if building.works().is_some() {
        state |= if building.is_operating() {
            building_states::UPGRADING
        } else {
            building_states::UNDER_CONSTRUCTION
        };
    }
    if building.owner() != viewer {
        return (state, 0, 0);
    }
    if building.switched_off() {
        state |= building_states::SWITCHED_OFF;
    }
    state |= match building.halt() {
        Some(HaltCause::Unpaid) => building_states::HALTED,
        Some(HaltCause::Unpowered) => building_states::UNPOWERED,
        None => 0,
    };
    let (turns_left, turns_total) = building
        .works()
        .map_or((0, 0), |works| (works.turns_left(), works.turns_total()));
    (state, turns_left, turns_total)
}

/// The sphere of influence the viewer is shown on a tile.
///
/// The viewer's own sphere is shown everywhere from turn 1 - it is where they are meant to grow,
/// and keeping it from them would make the generator's work invisible to the one it was done for.
/// A rival's only shows once the tile is explored, like its borders: an unexplored tile reveals
/// nothing, whoever it was meant for.
fn sphere_of(world: &World, viewer: NationId, index: TileIndex, known: bool) -> u16 {
    match world.genesis().sphere_of(index) {
        Some(nation) if nation == viewer || known => nation.raw(),
        _ => NO_NATION,
    }
}

fn visibility_of(world: &World, viewer: NationId, index: usize) -> TileVisibility {
    world
        .fog_of(viewer)
        .map_or(TileVisibility::Unexplored, |fog| fog.visibility(index))
}

fn flags_of(
    world: &World,
    viewer: NationId,
    coords: crate::hex_map::coordinates::CubeCoords,
) -> u8 {
    let Some(tile) = world.tile(coords) else {
        return 0;
    };
    let (natural, artificial) = (tile.natural(), tile.artificial());
    let mut flags = 0;
    if artificial.settlement().is_some() {
        flags |= tile_flags::SETTLEMENT;
    }
    if !artificial.buildings().is_empty() {
        flags |= tile_flags::BUILDING;
    }
    if world.supplies(viewer, coords) {
        flags |= tile_flags::SUPPLIED;
    }
    if !artificial.infrastructure().is_empty() {
        flags |= tile_flags::INFRASTRUCTURE;
    }
    if !natural.deposits().is_empty() {
        flags |= tile_flags::DEPOSIT;
    }
    if let Some(district) = artificial.district() {
        flags |= tile_flags::DISTRICT;
        if !district.is_laid_out() {
            flags |= tile_flags::DISTRICT_WORKS;
        }
    }
    flags
}

/// The turns a unit has gone without supply, for its owner alone.
fn turns_unsupplied_of(viewer: NationId, unit: &Unit) -> u8 {
    if unit.owner() == viewer {
        unit.turns_unsupplied()
    } else {
        0
    }
}

/// What a unit has learned, for its owner alone.
fn experience_of(viewer: NationId, unit: &Unit) -> u32 {
    if unit.owner() == viewer {
        unit.experience()
    } else {
        0
    }
}

/// The rank of a unit's tier in the meta's `tiers`.
fn tier_of(world: &World, unit: &Unit) -> u8 {
    let rank = world.tiers().rank_at(unit.experience());
    u8::try_from(rank).unwrap_or(u8::MAX)
}

/// What the viewer is shown of what a unit did: its `unit_states` bits.
fn unit_state(world: &World, viewer: NationId, unit: &Unit) -> u8 {
    let mut state = 0;
    if unit.owner() == viewer && unit.has_attacked() {
        state |= unit_states::HAS_ATTACKED;
    }
    if is_dug_in(&Truth(world), unit) {
        state |= unit_states::DUG_IN;
    }
    state
}

/// What a nation has out of its settlements, `forecast` being its own.
fn outposts_of(world: &World, nation: NationId, forecast: &NationForecast) -> OutpostsMeta {
    OutpostsMeta {
        surcharge: world.outpost_surcharge(nation),
        buildings: world
            .buildings()
            .iter()
            .filter(|(_, building)| building.owner() == nation && building.settlement().is_none())
            .map(|(id, _)| BuildingShare::of(id, forecast))
            .collect(),
        hosts: world
            .buildings()
            .iter()
            .filter(|(_, building)| building.owner() == nation)
            .filter_map(|(id, building)| Some((id.raw(), building.host()?.raw())))
            .collect(),
        cut_off: forecast.cut_off.iter().map(|id| id.raw()).collect(),
        building_figures: figures_of(
            world,
            |template| !template.is_settled(),
            &world.effects_across(nation),
        ),
    }
}

/// What each level of the building templates `which` tells comes to under some effects, by the template's name.
fn figures_of(
    world: &World,
    which: fn(&BuildingTemplate) -> bool,
    effects: &Effects,
) -> BTreeMap<String, Vec<BuildingFigures>> {
    let templates = world.building_templates();
    templates
        .filter(|(_, template)| which(template))
        .map(|(id, template)| {
            let levels = template.levels().iter();
            let figures = levels.map(|level| level.under(effects)).collect();
            (id.name().to_string(), figures)
        })
        .collect()
}

/// What a nation knows and learns, `forecast` being its own: `None` in a scenario without research.
fn research_of(world: &World, id: NationId, forecast: &NationForecast) -> Option<ResearchMeta> {
    let technologies = world.technologies();
    if technologies.is_empty() {
        return None;
    }
    let research = world.nations().get(id)?.research();
    let named = |id: &SimulationID| id.name().to_string();
    let unknown = technologies.iter().map(|technology| &technology.id);
    let unknown = unknown.filter(|id| !research.knows(id));
    Some(ResearchMeta {
        points: forecast.research,
        known: research.known().map(named).collect(),
        progress: unknown
            .map(|id| (named(id), research.progress_on(id)))
            .filter(|&(_, points)| points > Figure::default())
            .collect(),
        queue: research.queue().iter().map(named).collect(),
        lost: research.lost(),
    })
}

/// What a nation's units take, `forecast` being its own.
fn payroll_of(world: &World, nation: NationId, forecast: &NationForecast) -> PayrollMeta {
    let unpaid = world
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() == nation && unit.unpaid());
    PayrollMeta {
        paid: forecast.payroll.paid.clone(),
        unpaid: unpaid.map(|(id, _)| id.raw()).collect(),
        short: forecast.payroll.unpaid.iter().map(|id| id.raw()).collect(),
    }
}

/// What a nation is to know of roads, `None` in a scenario without any to lay.
fn roads_of(world: &World, id: NationId) -> Option<RoadsMeta> {
    let (rules, nation) = world.road_rules().zip(world.nations().get(id))?;
    let turns = planning::turns_left(world, id);
    let works = nation.road_works().iter().zip(turns);
    Some(RoadsMeta {
        rules: rules.clone(),
        works: works
            .filter_map(|(works, turns_left)| {
                let path = works.path().iter();
                Some(RoadWorksMeta {
                    path: path.filter_map(|&tile| world.tile_index(tile)).collect(),
                    front: world.tile_index(works.front(world))?,
                    turns_left,
                    // more than it was to take, when something kept it waiting
                    turns_total: works.turns_total().max(turns_left),
                })
            })
            .collect(),
    })
}

/// The next district of each of a nation's settlements, in ID order.
fn district_offers(world: &World, nation: NationId) -> Vec<DistrictOfferMeta> {
    world
        .settlements()
        .iter()
        .filter(|(_, settlement)| settlement.owner() == nation)
        .map(|(id, _)| DistrictOfferMeta {
            settlement: id.raw(),
            sites: districts::sites_of(world, id)
                .into_iter()
                .filter_map(|tile| world.tile_index(tile))
                .collect(),
            rings: districts::reach_of(world, id),
            terms: world.district_terms(id),
            housing: world.district_housing(id),
        })
        .collect()
}

/// What belongs to a settlement, `forecast` being its nation's.
fn holdings_of(
    world: &World,
    id: SettlementId,
    settlement: &Settlement,
    forecast: &NationForecast,
) -> SettlementHoldings {
    let effects = world.effects_on(id);
    // a settlement's share is its people's, but for its electricity
    let mut share = forecast.share_of(Consumer::Settlement(id));
    let own = share.changes.remove(&Resource::Electricity);
    let own = own.map(|power| (Resource::Electricity, power));
    let works = settlement.works();
    let level = world
        .settlement_levels()
        .of(settlement.stage())
        .under(&effects);
    let population = world.population_of(settlement);
    SettlementHoldings {
        most_districts: level.districts_with(population),
        more_districts_at: level.people_for_more_districts(population),
        level: SettlementLevelMeta {
            stage: settlement.stage(),
            rules: level,
        },
        next_level: world
            .next_settlement_level(id)
            .map(|(stage, rules)| SettlementLevelMeta { stage, rules }),
        mayor: world.mayor_of(id).map(|mayor| leader(world, mayor)),
        building_figures: figures_of(world, BuildingTemplate::is_settled, &effects),
        turns_left: works.map_or(0, |works| works.turns_left()),
        turns_total: works.map_or(0, |works| works.turns_total()),
        raising: settlement.raising().map(|raising| RaisingMeta {
            kind: unit_kinds(world)
                .get(raising.template())
                .copied()
                .unwrap_or(UNKNOWN_UNIT_KIND),
            turns_left: raising.works().turns_left(),
            turns_total: raising.works().turns_total(),
        }),
        recruits: recruiting::recruits_in(world, id),
        people: people_of(world, id, forecast, share),
        districts: world
            .districts_of(id)
            .into_iter()
            .filter_map(|(coords, district)| {
                let works = district.works();
                Some(DistrictMeta {
                    tile: world.tile_index(coords)?,
                    turns_left: works.map_or(0, |works| works.turns_left()),
                    turns_total: works.map_or(0, |works| works.turns_total()),
                })
            })
            .collect(),
        own: own.into_iter().collect(),
        buildings: world
            .buildings()
            .iter()
            .filter(|(_, building)| building.settlement() == Some(id))
            .map(|(id, _)| BuildingShare::of(id, forecast))
            .collect(),
    }
}

/// Someone who leads something of the viewer's: nobody else is told who they are.
fn leader(world: &World, leader: &Leader) -> LeaderMeta {
    let id_card = leader.id_card();
    let traits = leader.traits().iter();
    LeaderMeta {
        number: id_card.number(),
        name: id_card.name().to_string(),
        gender: id_card.gender(),
        traits: traits
            .filter_map(|had| world.trait_named(had))
            .cloned()
            .collect(),
    }
}

/// The people of a settlement, `share` being theirs of its nation's turn.
fn people_of(
    world: &World,
    id: SettlementId,
    forecast: &NationForecast,
    share: Share,
) -> PeopleMeta {
    let Some(outlook) = forecast
        .people
        .iter()
        .find(|outlook| outlook.settlement == id)
    else {
        return PeopleMeta::default();
    };
    let by_level = world.settlement_level(id).map_or(0, |level| level.housing);
    let without_buildings = world.housing_of(id);
    PeopleMeta {
        count: outlook.people,
        change: outlook.change,
        wants: outlook.wants.clone(),
        starving: outlook.starving,
        housed_by_level: by_level,
        housed_by_districts: without_buildings - by_level,
        housed_by_buildings: outlook.housing.saturating_sub(without_buildings),
        meals: outlook.meals.clone(),
        changes: share.changes,
        research: share.research,
    }
}

/// The settlements the viewer knows of, `forecast` being its own.
fn settlements_of(world: &World, viewer: Viewer, forecast: &NationForecast) -> Vec<SettlementMeta> {
    world
        .settlements()
        .iter()
        .filter(|(_, settlement)| {
            world
                .tile_index(settlement.position())
                .is_some_and(|index| viewer.knows(world, index))
        })
        .map(|(id, settlement)| SettlementMeta {
            id: id.raw(),
            name: settlement.name().to_string(),
            holdings: (settlement.owner() == viewer.nation)
                .then(|| holdings_of(world, id, settlement, forecast)),
        })
        .collect()
}

fn meta(world: &World, viewer: Viewer, version: StateVersion) -> SnapshotMeta {
    // the viewer's alone: what a rival holds is not public knowledge
    let forecast = economy::forecast(world, viewer.nation);
    let settlements = settlements_of(world, viewer, &forecast);
    SnapshotMeta {
        version,
        turn: world.turn(),
        viewer: viewer.nation.raw(),
        whole_map: viewer.whole_map,
        active_nation: world.active_nation().raw(),
        nations: world
            .nations()
            .iter()
            .map(|(id, nation)| {
                let mut meta = NationMeta {
                    id: id.raw(),
                    name: nation.name().to_string(),
                    raiders: raiders::side_of(world, id),
                    capital: nation
                        .capital()
                        .map(|capital| capital.raw())
                        .filter(|&capital| settlements.iter().any(|known| known.id == capital)),
                    fallen: nation.fallen().cloned(),
                    resources: Vec::new(),
                    grid: None,
                    district_offers: Vec::new(),
                    outposts: None,
                    payroll: None,
                    roads: None,
                    market: None,
                    research: None,
                    waiting: Vec::new(),
                    lasting: Vec::new(),
                    raids: Vec::new(),
                    truces: BTreeMap::new(),
                };
                if id == viewer.nation {
                    let limits = storage::limits_of(world, id);
                    // one there is only so much room for says so before the nation has any of it
                    let shown: BTreeSet<Resource> = forecast
                        .stocks
                        .keys()
                        .chain(limits.keys())
                        .copied()
                        .collect();
                    meta.resources = shown
                        .into_iter()
                        .map(|resource| {
                            let turn = forecast.stocks.get(&resource).copied().unwrap_or_default();
                            ResourceMeta {
                                resource,
                                quantity: nation.resources().quantity_of(resource),
                                income: turn.gained,
                                depletion: turn.spent,
                                limit: limits.get(&resource).copied(),
                            }
                        })
                        .collect();
                    meta.grid = Some(forecast.grid.clone());
                    meta.district_offers = district_offers(world, id);
                    meta.outposts = Some(outposts_of(world, id, &forecast));
                    meta.payroll = Some(payroll_of(world, id, &forecast));
                    meta.roads = roads_of(world, id);
                    meta.market = Market::of(world, id);
                    meta.research = research_of(world, id, &forecast);
                    let waiting = nation.incidents().waiting().iter();
                    meta.waiting = waiting.map(|it| it.told(world, id)).collect();
                    let lasting = nation.incidents().lasting().iter();
                    meta.lasting = lasting
                        // the last turn it counts for is one of them
                        .map(|it| ((it.until + 1).saturating_sub(world.turn()), it.clone()))
                        .filter(|&(turns, _)| turns > 0)
                        .collect();
                    meta.raids = raiders::raids_on(world, viewer);
                    meta.truces = raiders::truces_of(world, viewer);
                }
                meta
            })
            .collect(),
        settlements,
        lairs: raiders::lairs_known_to(world, viewer),
        building_templates: world
            .building_templates()
            .map(|(id, template)| BuildingTemplateMeta {
                id: id.name().to_string(),
                r#type: template.r#type().to_string(),
                deposit: template.deposit(),
                beside: template.stands_beside().map(|id| id.name().to_string()),
                lair: world.raider_rules().is_some_and(|rules| rules.is_lair(id)),
                levels: template.levels().to_vec(),
            })
            .collect(),
        unit_templates: world
            .unit_templates()
            .map(|(id, template)| UnitTemplateMeta {
                id: id.name().to_string(),
                r#type: template.r#type().to_string(),
                movement: template.movement(),
                sight: template.sight(),
                companies: template.companies(),
                attack: template.attack(),
                defence: template.defence(),
                armored: template.is_armored(),
                climbs: template.climbs(),
                upkeep: template.upkeep().clone(),
                recruitment: template.recruitment().cloned(),
            })
            .collect(),
        tiers: world.tiers().iter().cloned().collect(),
        technologies: world.technologies().iter().cloned().collect(),
        combat: world.combat_rules().cloned(),
        outcome: world.outcome(),
    }
}

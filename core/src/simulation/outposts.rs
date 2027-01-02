//! Outposts: buildings that stand on their own, away from any settlement.
//!
//! An outpost is a building like the others - levels, works, upkeep, electricity, the off switch -
//! that belongs to no settlement and lives off its nation's supply instead: out of it, it stops
//! working and its works wait. It keeps clear of the tiles next to any settlement, which are left to its
//! districts. Further out, on the second ring, a tile goes to whichever comes first. It holds the tile it
//! stands on for its nation, and one that opens the land also holds the free tiles next to it, for
//! extractors to stand on.
//!
//! Some buildings stand next to an outpost - a silo by a node that carries supply - one of each kind to an
//! outpost. They are on the same ground, hold their tile likewise, and work whenever it does.
//!
//! What supply reaches is worked out once a turn (see `logistics`), so what is cut off is known
//! before a turn is played: the forecast and the turn read the same thing.

use std::{collections::BTreeSet, fmt::Debug};

use crate::{
    game::state::{TileIndex, World, WorldMut},
    hex_map::coordinates::CubeCoords,
};

use super::{
    buildings::{Building, BuildingTemplate},
    economy::ConstructionCosts,
    effects::{Effects, Stat},
    fog::TileVisibility,
    ids::{BuildingId, NationId, SimulationID, WithSimulationID},
    military::Unit,
    theatre::{KnownTo, Theatre, Truth, tiles_within},
};

/// How far an outpost watches around itself while it works, unless its level says otherwise.
pub const OUTPOST_SIGHT: u8 = 2;

/// How far one watches that does not work, or is still being built: the tiles next to it.
const IDLE_SIGHT: u8 = 1;

/// How far an outpost reaches with what it does to the land: the tiles next to it.
pub const OUTPOST_REACH: u32 = 1;

/// How far around a settlement, anyone's, no outpost stands: on the tiles next to it.
pub const SETTLEMENT_CLEARANCE: u32 = 1;

/// What an outpost does while it works at a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutpostLevel {
    /// How far it carries supply on, in movement points, once supply reaches it.
    pub supply: Option<u8>,
    /// How far it watches around itself.
    pub sight: u8,
    /// Whether it opens the land next to it to extractors.
    pub opens: bool,
    /// Whether a rival's unit has to stop next to it, and a rival's supply does not pass there.
    pub stops_rivals: bool,
    /// How much harder it makes attacking a unit of its nation's that stands on it: see `combat`.
    pub shelters: u8,
}

impl OutpostLevel {
    /// What it comes to for a nation under `effects`.
    pub fn under(&self, effects: &Effects) -> Self {
        let moved = |stat, figure: u8| {
            let moved = effects.moved(stat, figure);
            u8::try_from(moved).unwrap_or(u8::MAX)
        };
        Self {
            supply: self.supply.map(|range| moved(Stat::Supply, range)),
            sight: moved(Stat::Sight, self.sight),
            ..*self
        }
    }
}

impl Default for OutpostLevel {
    /// One that only watches.
    fn default() -> Self {
        Self {
            supply: None,
            sight: OUTPOST_SIGHT,
            opens: false,
            stops_rivals: false,
            shelters: 0,
        }
    }
}

/// The scenario's rule for how the price of outposts rises: a script's function in a game, a plain
/// struct in a test. Like `DistrictRules`, it is handed what it weighs and nothing else.
pub trait OutpostRules: Debug {
    /// What the next outpost costs on top of its template's price, for a nation that has `owned`
    /// already, of any kind - or why it cannot have one more.
    fn surcharge(&self, owned: u32) -> Result<ConstructionCosts, String>;
}

/// How many outposts a nation has, of any kind, those still being built included.
pub fn owned_by(world: &World, nation: NationId) -> u32 {
    world
        .buildings()
        .iter()
        .filter(|(_, building)| building.owner() == nation && building.is_outpost())
        .count() as u32
}

/// What a standing outpost does at its level, whether or not it works.
pub fn level_of<'a>(world: &'a World, building: &Building) -> Option<&'a OutpostLevel> {
    world
        .building_template(building.template())?
        .level(building.level())?
        .outpost
        .as_ref()
}

/// What an outpost does right now: nothing while it is being built, switched off, out of supply, or
/// halted the last time the economy ran.
pub fn at_work<'a>(world: &'a World, building: &Building) -> Option<&'a OutpostLevel> {
    if !world.supplies(building.owner(), building.position()) {
        return None;
    }
    able_to_work(world, building)
}

/// Likewise, supply aside: what it does if supply reaches it.
pub fn able_to_work<'a>(world: &'a World, building: &Building) -> Option<&'a OutpostLevel> {
    if building.switched_off() || building.halted() {
        return None;
    }
    level_of(world, building)
}

/// How far an outpost watches around itself, whatever becomes of it.
pub fn sight_of(world: &World, building: &Building) -> u8 {
    let effects = world.effects_across(building.owner());
    let level = at_work(world, building);
    let sight = level.map(|level| level.under(&effects).sight);
    sight.unwrap_or(IDLE_SIGHT).max(IDLE_SIGHT)
}

/// The buildings of a nation that are cut off, in ID order: its outposts out of supply, what stands next to
/// one that does not work, and the extractors on land no outpost at work opens any longer. They neither
/// cost, make nor draw anything, and their works wait.
pub fn cut_off(world: &World, nation: NationId) -> BTreeSet<BuildingId> {
    world
        .buildings()
        .iter()
        .filter(|(_, building)| building.owner() == nation)
        .filter(|(_, building)| {
            if building.is_outpost() {
                return !world.supplies(nation, building.position());
            }
            if let Some(host) = building.host() {
                let host = world.buildings().get(host);
                return host.is_none_or(|host| at_work(world, host).is_none());
            }
            let held = world
                .tile(building.position())
                .is_some_and(|tile| tile.artificial().held_by().is_some());
            held && openers(world, nation, building.position())
                .all(|(_, opener)| at_work(world, opener).is_none())
        })
        .map(|(id, _)| id)
        .collect()
}

/// The outposts of a nation next to a tile that stand at a level that opens the land, at work or not.
fn openers(
    world: &World,
    nation: NationId,
    tile: CubeCoords,
) -> impl Iterator<Item = (BuildingId, &Building)> {
    let around: Vec<CubeCoords> = world.shape().neighbors(tile).collect();
    around
        .into_iter()
        .filter_map(|neighbor| world.tile(neighbor))
        .flat_map(|ground| ground.artificial().buildings().iter().copied())
        .filter_map(|id| Some((id, world.buildings().get(id)?)))
        .filter(move |(_, building)| {
            building.owner() == nation && level_of(world, building).is_some_and(|level| level.opens)
        })
}

/// Who holds a tile for its nation once `leaving` is gone: the outpost standing on it, or what stands
/// there next to one, else an outpost that opens the land next to it. `None`, and the tile is nobody's.
fn heir(
    world: &World,
    nation: NationId,
    tile: CubeCoords,
    leaving: BuildingId,
) -> Option<BuildingId> {
    let standing = world.tile(tile).and_then(|ground| {
        ground.artificial().buildings().iter().copied().find(|&id| {
            let holds = |building: &Building| building.settlement().is_none();
            id != leaving && world.buildings().get(id).is_some_and(holds)
        })
    });
    standing.or_else(|| {
        openers(world, nation, tile)
            .map(|(id, _)| id)
            .filter(|&id| id != leaving)
            .min()
    })
}

/// The tiles an outpost holds for its nation: its own and those it opened, unless they were someone's
/// already.
pub fn held_by(world: &World, outpost: BuildingId, position: CubeCoords) -> Vec<CubeCoords> {
    world
        .tiles_within(position, OUTPOST_REACH)
        .into_iter()
        .filter_map(|index| world.tile_coords(index))
        .filter(|&coords| {
            world
                .tile(coords)
                .is_some_and(|tile| tile.artificial().held_by() == Some(outpost))
        })
        .collect()
}

/// The buildings that stand next to an outpost and work with it, being built or not.
pub fn hosted_by(world: &World, host: BuildingId) -> impl Iterator<Item = (BuildingId, &Building)> {
    world
        .buildings()
        .iter()
        .filter(move |(_, building)| building.host() == Some(host))
}

/// Whether a building works with this outpost, or stands on land it alone opens: it cannot go before that
/// building does.
pub fn is_depended_on(world: &World, id: BuildingId, outpost: &Building) -> bool {
    !falling_with(world, id, outpost).is_empty()
}

/// The buildings that cannot be without an outpost, in ID order: those that work with it, and those on land it
/// alone opens.
pub fn falling_with(world: &World, id: BuildingId, outpost: &Building) -> BTreeSet<BuildingId> {
    let opened = held_by(world, id, outpost.position())
        .into_iter()
        .filter(|&tile| tile != outpost.position())
        .filter(|&tile| heir(world, outpost.owner(), tile, id).is_none())
        .filter_map(|tile| world.tile(tile))
        .flat_map(|ground| ground.artificial().buildings().iter().copied());
    let beside = hosted_by(world, id).map(|(annex, _)| annex);
    beside.chain(opened).collect()
}

/// Have an outpost hold a tile for its nation, if the tile is nobody's.
fn claim(world: &mut WorldMut<'_>, nation: NationId, outpost: BuildingId, tile: CubeCoords) {
    let free = world
        .world()
        .tile(tile)
        .is_some_and(|ground| ground.artificial().owner().is_none());
    if free && let Some(ground) = world.tile_mut(tile) {
        ground.artificial_mut().set_owner(Some(nation));
        ground.artificial_mut().set_held_by(Some(outpost));
    }
}

/// Have an outpost just ordered, or what goes next to one, hold the tile it goes up on.
pub fn settle_in(world: &mut WorldMut<'_>, id: BuildingId) {
    if let Some((nation, position)) = place_of(world.world(), id) {
        claim(world, nation, id, position);
    }
}

/// Have an outpost whose works just completed open the land next to it, if it does at its level.
pub fn open_land(world: &mut WorldMut<'_>, id: BuildingId) {
    let state = world.world();
    let opens = state
        .buildings()
        .get(id)
        .and_then(|building| level_of(state, building))
        .is_some_and(|level| level.opens);
    let Some((nation, position)) = place_of(state, id).filter(|_| opens) else {
        return;
    };
    let around: Vec<CubeCoords> = state.shape().neighbors(position).collect();
    for tile in around {
        claim(world, nation, id, tile);
    }
}

fn place_of(world: &World, id: BuildingId) -> Option<(NationId, CubeCoords)> {
    let building = world.buildings().get(id)?;
    Some((building.owner(), building.position()))
}

/// Let go of the land a building that was just removed held: another that covers a tile takes it over,
/// and a tile nothing covers is free again.
pub fn release_land(world: &mut WorldMut<'_>, id: BuildingId, removed: &Building) {
    for tile in held_by(world.world(), id, removed.position()) {
        let heir = heir(world.world(), removed.owner(), tile, id);
        if let Some(ground) = world.tile_mut(tile) {
            ground.artificial_mut().set_held_by(heir);
            if heir.is_none() {
                ground.artificial_mut().set_owner(None);
            }
        }
    }
}

/// The tiles where a rival's fort stops `nation`'s units: its own and those next to it.
pub fn strongholds(theatre: &impl Theatre, nation: NationId) -> BTreeSet<TileIndex> {
    theatre
        .posts()
        .filter(|post| post.owner != nation && post.stops_rivals)
        .flat_map(|post| tiles_within(theatre.shape(), post.tile, OUTPOST_REACH))
        .collect()
}

/// Those as things stand: where a rival's fort is at work, for supply.
pub fn strongholds_against(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    strongholds(&Truth(world), nation)
}

/// The tiles where a nation has to expect a rival's fort to stop it: next to those standing on ground
/// it explored. Whether one works is its owner's business, so it is taken to.
pub fn known_strongholds(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    strongholds(&KnownTo { world, nation }, nation)
}

/// How much harder an outpost makes attacking a unit where it stands.
pub fn shelter_of(theatre: &impl Theatre, unit: &Unit) -> u8 {
    let tile = theatre.shape().index_of(unit.position());
    theatre
        .posts()
        .filter(|post| post.owner == unit.owner() && Some(post.tile) == tile)
        .map(|post| post.shelters)
        .max()
        .unwrap_or_default()
}

/// Why a nation cannot place an outpost on a tile; `None` when it can, its price aside.
///
/// Out of sight comes first: a refusal says nothing of what stands on a tile nobody watches.
pub fn site_refusal(world: &World, nation: NationId, tile: CubeCoords) -> Option<&'static str> {
    let Some((index, ground)) = world.tile_index(tile).zip(world.tile(tile)) else {
        return Some("the tile is off the map");
    };
    let in_sight = world
        .fog_of(nation)
        .is_some_and(|fog| fog.visibility(index as usize) == TileVisibility::Visible);
    if !in_sight {
        return Some("the tile is out of sight");
    }
    let (natural, artificial) = (ground.natural(), ground.artificial());
    if natural.terrain().is_water() {
        return Some("the tile is water");
    }
    if artificial.owner().is_some_and(|owner| owner != nation) {
        return Some("the tile is a rival's land");
    }
    if artificial.settlement().is_some() || !artificial.buildings().is_empty() {
        return Some("the tile is already built on");
    }
    let settled = world.settlements().iter().any(|(_, settlement)| {
        world.shape().distance(settlement.position(), tile) <= SETTLEMENT_CLEARANCE
    });
    if settled {
        return Some("a settlement is next to the tile");
    }
    if artificial.district().is_some() {
        return Some("a district is laid out on the tile");
    }
    let holds = natural
        .deposits()
        .iter()
        .filter_map(|&deposit| world.deposits().get(deposit))
        .any(|deposit| deposit.amount() > 0);
    if holds {
        return Some("a deposit lies under the tile");
    }
    let close = world.tiles_within(tile, OUTPOST_REACH);
    let threatened = world.units().iter().any(|(_, unit)| {
        unit.owner() != nation
            && world
                .tile_index(unit.position())
                .is_some_and(|index| close.contains(&index))
    });
    if threatened {
        return Some("a rival's unit is too close");
    }
    if !world.supplies(nation, tile) {
        return Some("the tile is out of supply");
    }
    None
}

/// The tiles where a nation can place a building of `template`, which goes with an outpost, its price aside:
/// none for one that goes with none.
pub fn sites_beside(
    world: &World,
    nation: NationId,
    template: &BuildingTemplate,
) -> BTreeSet<TileIndex> {
    let Some(beside) = template.stands_beside() else {
        return BTreeSet::new();
    };
    world
        .buildings()
        .iter()
        .filter(|(_, host)| host.owner() == nation && host.template() == beside)
        .flat_map(|(_, host)| world.shape().neighbors(host.position()).collect::<Vec<_>>())
        .filter(|&tile| host_for(world, nation, template, beside, tile).is_ok())
        .filter_map(|tile| world.tile_index(tile))
        .collect()
}

/// The outpost a building of `template` would work with on a tile, the one built first if there are several,
/// `beside` being the kind it goes with - or why a nation cannot place it there, its price aside.
///
/// The ground it takes is the ground an outpost takes.
pub fn host_for(
    world: &World,
    nation: NationId,
    template: &BuildingTemplate,
    beside: &SimulationID,
    tile: CubeCoords,
) -> Result<BuildingId, &'static str> {
    if let Some(reason) = site_refusal(world, nation, tile) {
        return Err(reason);
    }
    let around: Vec<CubeCoords> = world.shape().neighbors(tile).collect();
    let mut hosts: Vec<(BuildingId, &Building)> = around
        .into_iter()
        .filter_map(|neighbor| world.tile(neighbor))
        .flat_map(|ground| ground.artificial().buildings().iter().copied())
        .filter_map(|id| Some((id, world.buildings().get(id)?)))
        .filter(|(_, building)| building.owner() == nation && building.template() == beside)
        .collect();
    hosts.sort_unstable_by_key(|&(id, _)| id);
    if hosts.is_empty() {
        return Err("the outpost it goes with is not next to the tile");
    }
    hosts.retain(|(_, host)| host.is_operating());
    if hosts.is_empty() {
        return Err("the outpost next to the tile is still being built");
    }
    hosts
        .into_iter()
        .map(|(id, _)| id)
        .find(|&host| {
            hosted_by(world, host).all(|(_, building)| building.template() != template.id())
        })
        .ok_or("the outpost next to the tile has one already")
}

#[cfg(test)]
mod tests {
    use crate::{
        game::{
            commands::{CommandRejection, GameCommand},
            events::GameEvent,
            session::GameSession,
            state::{World, WorldMut},
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
        },
        simulation::{
            buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
            districts::{self, District},
            economy::{self, ConstructionCosts},
            fog::TileVisibility,
            ids::{BuildingId, EntityRef, NationId, SimulationID, UnitId},
            logistics,
            military::{Unit, UnitTemplate},
            movement::{self, POINT},
            nations::Nation,
            resources::{
                Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit, ResourceQuantity,
            },
            roads,
            settlements::{Settlement, SettlementLevel, SettlementLevels},
            storage::{self, Storage},
            strength::Recovery,
        },
    };

    use super::{OutpostLevel, OutpostRules, cut_off, owned_by};

    const NODE: &str = "node";
    const DEPOT: &str = "depot";
    const FORT: &str = "fort";
    const POST: &str = "post";
    const MINE: &str = "mine";
    const HUT: &str = "hut";
    const SILO: &str = "silo";
    const SHED: &str = "shed";
    const VAT: &str = "vat";
    const WORKS: &str = "works";

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    fn named(id: &str) -> SimulationID {
        SimulationID::new_abstract_id(id)
    }

    fn level(
        outpost: Option<OutpostLevel>,
        power: ResourceQuantity,
        made: ResourceQuantity,
    ) -> BuildingLevel {
        BuildingLevel {
            cost: [(Resource::Credits, 100)].into(),
            turns: 1,
            maintenance: [(Resource::Credits, 1), (Resource::Electricity, power)].into(),
            production: [(Resource::Metals, made)].into(),
            housing: 0,
            stores: Default::default(),
            outpost,
            sprite: String::new(),
        }
    }

    fn template(
        id: &str,
        deposit: Option<Resource>,
        levels: Vec<BuildingLevel>,
    ) -> BuildingTemplate {
        BuildingTemplate::new(named(id), id.to_string(), deposit, levels)
    }

    /// 50 credits more for each one owned.
    #[derive(Debug)]
    struct Rising;

    impl OutpostRules for Rising {
        fn surcharge(&self, owned: u32) -> Result<ConstructionCosts, String> {
            if owned < 5 {
                Ok([(Resource::Credits, 50 * owned)].into())
            } else {
                Err("five are plenty".to_string())
            }
        }
    }

    /// Two nations at either end of a plain of 30 by 9, each on its settlement: the first's on (3, 4),
    /// the second's on (26, 4). A settlement supplies 5 points around it, a depot 4.
    ///
    /// Each has a scout that sees 6 tiles, on its settlement: enough to place an outpost anywhere in
    /// supply.
    struct Field {
        session: GameSession,
        first: NationId,
        second: NationId,
        scout: UnitId,
        rival: UnitId,
    }

    impl Field {
        fn new() -> Self {
            Self::on(|_, _| TerrainKind::Flat, &[])
        }

        fn on(terrain: impl Fn(i16, i16) -> TerrainKind, deposits: &[(i16, i16)]) -> Self {
            Self::storing(Storage::new(), terrain, deposits)
        }

        /// The same, its nations holding no more than `storage`.
        fn storing(
            storage: Storage,
            terrain: impl Fn(i16, i16) -> TerrainKind,
            deposits: &[(i16, i16)],
        ) -> Self {
            let shape = RectangularHexMapShape::new(30, 9);
            let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
            for coords in shape.coords() {
                tiles.insert(coords, HexMapTile::from_properties(120));
            }
            let mut world = World::new(shape, HexMap::from_tiles(tiles));
            let kinds: Vec<TerrainKind> = shape
                .coords()
                .map(|coords| {
                    let offset = OffsetCoords::from(coords);
                    terrain(offset.col(), offset.row())
                })
                .collect();
            world.paint_terrain(&kinds);
            for &(col, row) in deposits {
                let mut stock = ResourceDataStorage::new();
                stock.replenish(Resource::Metals, 1_000);
                world.place_deposit(ResourceDeposit::new(
                    named("deposit"),
                    at(col, row),
                    stock,
                    1_000,
                ));
            }
            let scout =
                UnitTemplate::new(named("scout"), "scout".to_string(), 6, 6, 4, Recovery::All);
            world.register_unit_template(UnitTemplate::new(
                named("scout"),
                "scout".to_string(),
                6,
                6,
                4,
                Recovery::All,
            ));
            let does = OutpostLevel::default();
            for (id, power, levels) in [
                (
                    NODE,
                    1,
                    vec![OutpostLevel {
                        opens: true,
                        ..does
                    }],
                ),
                (
                    DEPOT,
                    1,
                    vec![
                        OutpostLevel {
                            supply: Some(4),
                            ..does
                        },
                        OutpostLevel {
                            supply: Some(7),
                            ..does
                        },
                    ],
                ),
                (
                    FORT,
                    0,
                    vec![OutpostLevel {
                        stops_rivals: true,
                        ..does
                    }],
                ),
                (POST, 0, vec![OutpostLevel { sight: 5, ..does }]),
            ] {
                let levels = levels
                    .into_iter()
                    .map(|outpost| level(Some(outpost), power, 0))
                    .collect();
                world.register_building_template(template(id, None, levels));
            }
            world.register_building_template(template(
                MINE,
                Some(Resource::Metals),
                vec![level(None, 0, 5)],
            ));
            world.register_building_template(template(HUT, None, vec![level(None, 0, 0)]));
            // both go with a depot
            for id in [SILO, SHED] {
                let levels = vec![level(None, 0, 2), level(None, 0, 4)];
                world.register_building_template(template(id, None, levels).beside(named(DEPOT)));
            }
            // and one that makes nothing, but keeps what others do
            let levels = [20, 40].map(|metals| BuildingLevel {
                stores: [(Resource::Metals, metals)].into(),
                ..level(None, 0, 0)
            });
            world.register_building_template(
                template(VAT, None, levels.into()).beside(named(DEPOT)),
            );
            // and one that turns 3 metals into 2 vehicles
            let works = BuildingLevel {
                maintenance: [
                    (Resource::Credits, 1),
                    (Resource::Metals, 3),
                    (Resource::Electricity, 1),
                ]
                .into(),
                production: [(Resource::Vehicles, 2)].into(),
                ..level(None, 0, 0)
            };
            world
                .register_building_template(template(WORKS, None, vec![works]).beside(named(FORT)));
            world.set_storage(storage);
            world.set_outpost_rules(Box::new(Rising));
            world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                supply: Some(5),
                ..SettlementLevel::default()
            }]));

            let mut changes = crate::game::journal::TurnChanges::new();
            let [first, second] = [("first", 3), ("second", 26)].map(|(name, col)| {
                let mut nation = Nation::new(named(name), name.to_string());
                nation.set_power_supply(3);
                nation.resources_mut().replenish(Resource::Credits, 5_000);
                nation.resources_mut().replenish(Resource::Metals, 0);
                let nation = world.register_nation(nation);
                WorldMut::new(&mut world, &mut changes).insert_settlement(Settlement::found(
                    name.to_string(),
                    nation,
                    at(col, 4),
                ));
                nation
            });
            let unit = world.place_unit(Unit::recruit(&scout, first, at(3, 4)));
            let rival = world.place_unit(Unit::recruit(&scout, second, at(26, 4)));
            Self {
                session: GameSession::new(world, 7, first),
                first,
                second,
                scout: unit,
                rival,
            }
        }

        fn world(&self) -> &World {
            self.session.world()
        }

        fn order(&mut self, template: &str, col: i16, row: i16) -> Result<(), CommandRejection> {
            self.session.submit(GameCommand::BuildOutpost {
                template: named(template),
                tile: at(col, row),
            })
        }

        /// An order, and a turn for its works to complete.
        fn build(&mut self, template: &str, col: i16, row: i16) -> BuildingId {
            self.order(template, col, row)
                .unwrap_or_else(|refusal| panic!("a {template} on ({col}, {row}): {refusal}"));
            self.play_turn();
            self.on_tile(col, row)
        }

        /// Order what goes with an outpost.
        fn add(&mut self, template: &str, col: i16, row: i16) -> Result<(), CommandRejection> {
            self.session.submit(GameCommand::ConstructBuilding {
                template: named(template),
                tile: at(col, row),
            })
        }

        fn demolish(&mut self, building: BuildingId) -> Result<(), CommandRejection> {
            self.session
                .submit(GameCommand::DemolishBuilding { building })
        }

        fn on_tile(&self, col: i16, row: i16) -> BuildingId {
            self.world()
                .tile(at(col, row))
                .unwrap()
                .artificial()
                .buildings()[0]
        }

        /// Something of the rival's, or that an order would not do, written into the world as it is.
        fn set_up<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
            self.session.write(write)
        }

        /// A standing outpost of the rival's.
        fn rival_outpost(&mut self, template: &str, col: i16, row: i16) -> BuildingId {
            let owner = self.second;
            self.set_up(|world| {
                let id = world.insert_building(Building::order(
                    named(template),
                    owner,
                    Seat::Alone,
                    at(col, row),
                    1,
                ));
                super::settle_in(world, id);
                world.building_mut(id).unwrap().advance_works();
                super::open_land(world, id);
                id
            })
        }

        fn play_turn(&mut self) -> Vec<GameEvent> {
            self.session
                .begin_turn()
                .expect("nothing holds the turn back");
            while !matches!(
                self.session.step(StepBudget::default()),
                TurnProgress::Done { .. }
            ) {}
            self.session.drain_events()
        }

        fn walk(&mut self, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
            self.session.submit(GameCommand::MoveUnit {
                unit: self.scout,
                path: path.iter().map(|&(col, row)| at(col, row)).collect(),
            })
        }

        fn stands(&self, unit: UnitId) -> (CubeCoords, u8) {
            let unit = self.world().units().get(unit).unwrap();
            (unit.position(), unit.movement_left())
        }

        fn switch(&mut self, building: BuildingId, on: bool) {
            self.session
                .submit(GameCommand::SwitchBuildings {
                    buildings: vec![building],
                    on,
                })
                .expect("its own building");
        }

        fn owner(&self, col: i16, row: i16) -> Option<NationId> {
            self.world()
                .tile(at(col, row))
                .unwrap()
                .artificial()
                .owner()
        }

        fn supplied(&self, col: i16, row: i16) -> bool {
            self.world().supplies(self.first, at(col, row))
        }

        fn is_cut_off(&self, building: BuildingId) -> bool {
            cut_off(self.world(), self.first).contains(&building)
        }

        fn held(&self, resource: Resource) -> ResourceQuantity {
            let nation = self.world().nations().get(self.first).unwrap();
            nation.resources().quantity_of(resource)
        }
    }

    fn refused(reason: &'static str) -> Result<(), CommandRejection> {
        Err(CommandRejection::IllegalPlacement { reason })
    }

    #[test]
    fn test_an_outpost_stands_on_an_empty_tile_in_sight_and_in_supply() {
        let mut field = Field::on(
            |col, row| match (col, row) {
                (5, 3) => TerrainKind::ShallowWater,
                _ => TerrainKind::Flat,
            },
            &[(6, 3)],
        );
        let (first, second) = (field.first, field.second);
        field.set_up(|world| {
            let land = world.tile_mut(at(5, 6)).unwrap().artificial_mut();
            land.set_owner(Some(second));
        });

        assert_eq!(
            field.order(POST, 15, 4),
            refused("the tile is out of sight")
        );
        assert_eq!(field.order(POST, 5, 3), refused("the tile is water"));
        assert_eq!(
            field.order(POST, 5, 6),
            refused("the tile is a rival's land")
        );
        assert_eq!(
            field.order(POST, 3, 4),
            refused("the tile is already built on")
        );
        for (col, row) in [(4, 4), (2, 4), (3, 5)] {
            assert_eq!(
                field.order(POST, col, row),
                refused("a settlement is next to the tile"),
                "({col}, {row}), which is left to its districts"
            );
        }
        assert_eq!(
            field.order(NODE, 6, 3),
            refused("a deposit lies under the tile")
        );
        assert_eq!(
            field.order(POST, 9, 4),
            refused("the tile is out of supply")
        );
        assert_eq!(
            field.order(HUT, 6, 4),
            refused("only an outpost stands away from a settlement")
        );
        assert_eq!(
            field.order("castle", 6, 4),
            Err(CommandRejection::UnknownDefinition(named("castle")))
        );
        assert_eq!(
            field.held(Resource::Credits),
            5_000,
            "a refusal costs nothing"
        );

        assert_eq!(field.order(POST, 6, 4), Ok(()));
        assert_eq!(
            field.order(POST, 6, 4),
            refused("the tile is already built on")
        );
        assert_eq!(field.held(Resource::Credits), 4_900);
        assert_eq!(
            field.owner(6, 4),
            Some(first),
            "the tile it stands on is its nation's"
        );
        assert_eq!(field.owner(7, 4), None, "and no other");
        let post = field.world().buildings().get(field.on_tile(6, 4)).unwrap();
        assert_eq!((post.settlement(), post.level()), (None, 0));

        let rival = field.rival;
        field.set_up(|world| world.unit_mut(rival).unwrap().set_position(at(5, 1)));
        assert_eq!(
            field.order(POST, 5, 2),
            refused("a rival's unit is too close")
        );

        // a rival's settlement keeps the tiles next to it to itself too, whosever land they are
        let scout = field.scout;
        field.set_up(|world| {
            world.unit_mut(scout).unwrap().set_position(at(21, 4));
            let land = world.tile_mut(at(25, 4)).unwrap().artificial_mut();
            land.set_owner(Some(first));
        });
        field.play_turn();
        assert_eq!(
            field.order(POST, 25, 4),
            refused("a settlement is next to the tile")
        );
        assert_eq!(field.owner(24, 4), None);
        assert_eq!(
            field.order(POST, 24, 4),
            refused("the tile is out of supply"),
            "and no more than that"
        );
    }

    #[test]
    fn test_the_second_ring_of_a_settlement_goes_to_an_outpost_or_a_district_whichever_comes_first()
    {
        let mut field = Field::new();
        let first = field.first;
        let home = field.world().settlements().ids().next().unwrap();
        assert_eq!(field.owner(5, 4), None, "two tiles from it, nobody's land");
        assert_eq!(field.order(POST, 5, 4), Ok(()));
        assert_eq!(field.owner(5, 4), Some(first));

        // all that is next to it has a district, and so does one tile further
        let next_to_it: Vec<CubeCoords> = field.world().shape().neighbors(at(3, 4)).collect();
        field.set_up(|world| {
            for tile in next_to_it.into_iter().chain([at(1, 4)]) {
                let ground = world.tile_mut(tile).unwrap().artificial_mut();
                ground.set_owner(Some(first));
                ground.set_district(Some(District::laid_out(home)));
            }
        });
        assert_eq!(
            field.order(POST, 1, 4),
            refused("a district is laid out on the tile")
        );
        assert_eq!(
            districts::site_refusal(field.world(), home, at(5, 4)),
            Some("the tile is already built on")
        );
        let sites = districts::sites_of(field.world(), home);
        assert_eq!(
            sites.len(),
            10,
            "the twelve of its second ring but those two"
        );
        assert!(!sites.contains(&at(5, 4)) && !sites.contains(&at(1, 4)));
    }

    #[test]
    fn test_a_node_two_tiles_from_a_settlement_opens_what_is_not_its_land_yet() {
        let mut field = Field::new();
        let first = field.first;
        field.set_up(|world| {
            let land = world.tile_mut(at(4, 4)).unwrap().artificial_mut();
            land.set_owner(Some(first));
        });
        let node = field.build(NODE, 5, 4);
        let held_by = |field: &Field, col, row| {
            let tile = field.world().tile(at(col, row)).unwrap();
            tile.artificial().held_by()
        };
        for (col, row) in [(5, 4), (6, 4), (5, 3), (5, 5)] {
            assert_eq!(field.owner(col, row), Some(first), "({col}, {row})");
            assert_eq!(held_by(&field, col, row), Some(node), "({col}, {row})");
        }
        assert_eq!(
            held_by(&field, 4, 4),
            None,
            "the settlement's own, next to both"
        );

        field.demolish(node).expect("nothing stands on its land");
        assert_eq!(field.owner(4, 4), Some(first));
        assert_eq!(field.owner(5, 4), None);
        assert_eq!(field.owner(6, 4), None);
    }

    #[test]
    fn test_an_outpost_is_no_building_of_a_settlement() {
        let mut field = Field::new();
        assert_eq!(
            field.session.submit(GameCommand::ConstructBuilding {
                template: named(POST),
                tile: at(3, 4),
            }),
            refused("an outpost belongs to no settlement")
        );
    }

    #[test]
    fn test_each_outpost_makes_the_next_one_dearer_until_the_rules_say_no_more() {
        let mut field = Field::new();
        for (built, col) in (0..5).zip(1..) {
            let before = field.held(Resource::Credits);
            field.order(POST, col, 1).expect("room for five");
            assert_eq!(before - field.held(Resource::Credits), 100 + 50 * built);
        }
        assert_eq!(owned_by(field.world(), field.first), 5);
        assert_eq!(owned_by(field.world(), field.second), 0);
        assert_eq!(
            field.order(POST, 6, 1),
            Err(CommandRejection::OutpostRefused(
                "five are plenty".to_string()
            ))
        );
    }

    #[test]
    fn test_an_extraction_node_opens_the_free_land_next_to_it_to_extractors_alone() {
        let mut field = Field::on(|_, _| TerrainKind::Flat, &[(8, 4)]);
        let (first, second) = (field.first, field.second);
        field.set_up(|world| {
            let land = world.tile_mut(at(6, 4)).unwrap().artificial_mut();
            land.set_owner(Some(second));
        });
        let construct = |field: &mut Field, template, col, row| {
            field.session.submit(GameCommand::ConstructBuilding {
                template: named(template),
                tile: at(col, row),
            })
        };

        field.order(NODE, 7, 4).expect("in supply");
        assert_eq!(
            construct(&mut field, MINE, 8, 4),
            refused("the tile is not the nation's land"),
            "it opens nothing before it stands"
        );
        field.play_turn();
        assert_eq!(field.owner(8, 4), Some(first));
        assert_eq!(
            field.owner(6, 4),
            Some(second),
            "what is a rival's stays so"
        );
        assert_eq!(
            construct(&mut field, HUT, 7, 3),
            Err(CommandRejection::NoDistrict)
        );
        construct(&mut field, MINE, 8, 4).expect("its deposit is on the nation's land now");
        let mine = field.on_tile(8, 4);
        assert_eq!(
            field.world().buildings().get(mine).unwrap().settlement(),
            field.world().settlements().ids().next(),
            "it belongs to the nearest settlement"
        );

        field.play_turn();
        field.play_turn();
        assert_eq!(
            field.held(Resource::Metals),
            5,
            "built, then a turn of work"
        );
    }

    #[test]
    fn test_land_a_mine_stands_on_is_not_given_up_unless_another_node_covers_it() {
        let mut field = Field::on(|_, _| TerrainKind::Flat, &[(7, 4)]);
        let first = field.first;
        let node = field.build(NODE, 6, 4);
        field
            .session
            .submit(GameCommand::ConstructBuilding {
                template: named(MINE),
                tile: at(7, 4),
            })
            .expect("land the node opened");
        let demolish = |field: &mut Field, building| {
            field
                .session
                .submit(GameCommand::DemolishBuilding { building })
        };
        assert_eq!(
            demolish(&mut field, node),
            Err(CommandRejection::DependedOn)
        );

        // a second one the mine is next to as well: the first can go
        let other = field.build(NODE, 8, 4);
        demolish(&mut field, node).expect("nothing depends on it any longer");
        assert_eq!(field.owner(7, 4), Some(first), "the other took it over");
        assert_eq!(field.owner(5, 4), None, "free again");
        assert_eq!(field.owner(6, 4), None, "and so is the tile it stood on");
        assert_eq!(
            demolish(&mut field, other),
            Err(CommandRejection::DependedOn)
        );

        let mine = field.on_tile(7, 4);
        demolish(&mut field, mine).expect("a mine holds nothing");
        demolish(&mut field, other).expect("nor does anything stand on its land");
        assert_eq!(field.owner(7, 4), None);
    }

    #[test]
    fn test_a_settlement_takes_over_the_land_an_outpost_held() {
        let mut field = Field::new();
        let first = field.first;
        let node = field.build(NODE, 6, 4);
        field.walk(&[(4, 4), (5, 4)]).expect("a step from it");
        let founder = field.scout;
        field
            .session
            .submit(GameCommand::FoundSettlement {
                founder,
                name: Some("Next door".to_string()),
            })
            .expect("the nation's own land");
        field
            .session
            .submit(GameCommand::DemolishBuilding { building: node })
            .expect("nothing stands on its land");
        assert_eq!(field.owner(6, 4), Some(first), "the settlement's ring");
        assert_eq!(field.owner(7, 4), None, "not in it");
    }

    #[test]
    fn test_no_settlement_is_founded_on_top_of_an_outpost() {
        let mut field = Field::new();
        field.build(POST, 6, 4);
        field
            .walk(&[(4, 4), (5, 4), (6, 4)])
            .expect("a unit may stand on it");
        let founder = field.scout;
        assert_eq!(
            field.session.submit(GameCommand::FoundSettlement {
                founder,
                name: Some("On top".to_string()),
            }),
            refused("the tile is already built on")
        );
    }

    #[test]
    fn test_nodes_carry_supply_on_and_losing_the_first_cuts_off_the_rest_a_turn_later() {
        let mut field = Field::new();
        assert!(!field.supplied(11, 4));
        let near = field.build(DEPOT, 8, 4);
        assert!(field.supplied(12, 4), "4 points past it");
        assert!(!field.supplied(13, 4));
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4), (8, 4), (9, 4)])
            .unwrap();
        let far = field.build(DEPOT, 12, 4);
        assert!(field.supplied(16, 4), "and on from the next");

        field.switch(near, false);
        assert!(
            !field.is_cut_off(far),
            "this turn is played on what was worked out"
        );
        let told = field.play_turn();
        assert!(!field.supplied(12, 4) && !field.supplied(16, 4));
        assert!(field.is_cut_off(far));
        assert!(!field.is_cut_off(near), "it is off, not out of supply");
        assert!(told.contains(&GameEvent::OutpostCutOff {
            nation: field.first,
            building: far
        }));

        let told = field.play_turn();
        assert!(
            !told.iter().any(|event| matches!(
                event,
                GameEvent::OutpostCutOff { .. } | GameEvent::BuildingHalted { .. }
            )),
            "told once"
        );
        field.switch(near, true);
        let told = field.play_turn();
        assert!(
            field.supplied(16, 4) && !field.is_cut_off(far),
            "all of it at once"
        );
        assert!(told.contains(&GameEvent::OutpostResupplied {
            nation: field.first,
            building: far
        }));
    }

    #[test]
    fn test_a_node_without_electricity_carries_nothing_on() {
        let mut field = Field::new();
        let depot = field.build(DEPOT, 8, 4);
        field.play_turn();
        assert!(field.supplied(12, 4));
        let first = field.first;
        field.set_up(|world| world.nation_mut(first).unwrap().set_power_supply(0));
        assert!(
            field.session.begin_turn().is_err(),
            "the player is asked first"
        );
        // left on by an AI, it halts
        field
            .session
            .set_controller(first, crate::game::ai::stub_ai_for(7, first));
        field.play_turn();
        assert!(!field.supplied(12, 4));
        assert!(!field.is_cut_off(depot), "supply still reaches it");

        field.set_up(|world| world.nation_mut(first).unwrap().set_power_supply(3));
        field.play_turn();
        assert!(field.supplied(12, 4), "back with the light");
    }

    #[test]
    fn test_what_is_cut_off_costs_nothing_makes_nothing_and_its_works_wait() {
        let mut field = Field::on(|_, _| TerrainKind::Flat, &[(12, 4)]);
        let depot = field.build(DEPOT, 8, 4);
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4), (8, 4), (9, 4)])
            .unwrap();
        let node = field.build(NODE, 11, 4);
        field
            .session
            .submit(GameCommand::ConstructBuilding {
                template: named(MINE),
                tile: at(12, 4),
            })
            .unwrap();
        field.play_turn();
        let mine = field.on_tile(12, 4);
        field.play_turn();
        assert_eq!(field.held(Resource::Metals), 5);

        // the turn supply is lost, an outpost further on is still being built
        field.order(POST, 11, 3).expect("in supply");
        field.switch(depot, false);
        field.play_turn();
        let metals = field.held(Resource::Metals);
        field.order(POST, 11, 5).expect_err("out of supply");
        let post = field.on_tile(11, 3);
        assert_eq!(field.world().buildings().get(post).unwrap().level(), 1);
        for building in [node, mine, post] {
            assert!(field.is_cut_off(building), "{building}");
        }

        let credits = field.held(Resource::Credits);
        let expected = economy::forecast(field.world(), field.first);
        assert_eq!(expected.cut_off, [node, mine, post]);
        assert_eq!(expected.stocks[&Resource::Credits].spent, 0);
        assert_eq!(expected.grid.demand, 0);
        field.play_turn();
        assert_eq!(field.held(Resource::Credits), credits);
        assert_eq!(field.held(Resource::Metals), metals);

        field.switch(depot, true);
        field.play_turn();
        assert_eq!(
            field.held(Resource::Metals),
            metals,
            "back from the next turn on"
        );
        field.play_turn();
        assert_eq!(field.held(Resource::Metals), metals + 5);
    }

    #[test]
    fn test_works_out_of_supply_wait_for_it() {
        let mut field = Field::new();
        let depot = field.build(DEPOT, 8, 4);
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4), (8, 4), (9, 4)])
            .unwrap();
        field.switch(depot, false);
        field.play_turn();
        let first = field.first;
        let post = field.set_up(|world| {
            world.insert_building(Building::order(
                named(POST),
                first,
                Seat::Alone,
                at(11, 4),
                2,
            ))
        });
        let left = |field: &Field| {
            let building = field.world().buildings().get(post).unwrap();
            building.works().map(|works| works.turns_left())
        };
        field.play_turn();
        assert_eq!(left(&field), Some(2), "nothing gets there to build it with");
        field.switch(depot, true);
        field.play_turn();
        field.play_turn();
        assert_eq!(left(&field), Some(1));
    }

    #[test]
    fn test_mines_stop_with_the_node_that_opened_their_land_however_it_stopped() {
        let mut field = Field::on(|_, _| TerrainKind::Flat, &[(7, 4)]);
        let node = field.build(NODE, 6, 4);
        field
            .session
            .submit(GameCommand::ConstructBuilding {
                template: named(MINE),
                tile: at(7, 4),
            })
            .unwrap();
        field.play_turn();
        let mine = field.on_tile(7, 4);
        assert!(!field.is_cut_off(mine));
        field.switch(node, false);
        assert!(field.is_cut_off(mine), "switched off");
        assert!(!field.is_cut_off(node), "which is not being cut off");
        field.switch(node, true);
        let other = field.build(NODE, 8, 4);
        field.switch(node, false);
        assert!(
            !field.is_cut_off(mine),
            "the other node still opens its land"
        );
        field.switch(other, false);
        assert!(field.is_cut_off(mine));
    }

    #[test]
    fn test_the_turn_does_as_its_forecast_said_when_a_node_goes_dark_on_the_way() {
        let mut field = Field::on(|_, _| TerrainKind::Flat, &[(7, 4)]);
        field.build(NODE, 6, 4);
        field
            .session
            .submit(GameCommand::ConstructBuilding {
                template: named(MINE),
                tile: at(7, 4),
            })
            .unwrap();
        field.play_turn();
        let first = field.first;
        field
            .session
            .set_controller(first, crate::game::ai::stub_ai_for(7, first));
        field.set_up(|world| world.nation_mut(first).unwrap().set_power_supply(0));
        for turn in 0..3 {
            let forecast = economy::forecast(field.world(), first);
            let expected = [Resource::Credits, Resource::Metals].map(|resource| {
                let change = forecast.stocks[&resource];
                field.held(resource) + change.gained - change.spent
            });
            field.play_turn();
            assert_eq!(
                [Resource::Credits, Resource::Metals].map(|resource| field.held(resource)),
                expected,
                "turn {turn}"
            );
        }
        assert_eq!(
            field.held(Resource::Metals),
            5,
            "the mine stopped a turn after the node"
        );
    }

    #[test]
    fn test_an_observation_post_sees_far_once_built_and_little_when_it_stops() {
        let mut field = Field::new();
        let first = field.first;
        // nobody else watching
        field.build(POST, 7, 4);
        let scout = field.scout;
        field.set_up(|world| world.remove_unit(scout));
        let sees = |field: &Field, col, row| {
            let index = field.world().tile_index(at(col, row)).unwrap();
            let fog = field.world().fog_of(first).unwrap();
            fog.visibility(index as usize) == TileVisibility::Visible
        };
        field.play_turn();
        assert!(sees(&field, 12, 4) && !sees(&field, 13, 4));
        let post = field.on_tile(7, 4);
        field.switch(post, false);
        assert!(sees(&field, 8, 4), "always what is next to it");
        assert!(!sees(&field, 9, 4));
    }

    #[test]
    fn test_a_unit_stops_next_to_a_rivals_fort_and_not_next_to_its_own() {
        let mut field = Field::new();
        field.build(FORT, 6, 4);
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4)])
            .expect("its own fort");
        assert_eq!(field.stands(field.scout), (at(7, 4), 2 * POINT));

        let mut field = Field::new();
        let fort = field.rival_outpost(FORT, 24, 4);
        let scout = field.scout;
        field.set_up(|world| world.unit_mut(scout).unwrap().set_position(at(20, 4)));
        field.play_turn();
        // out of supply for a turn, not slowed down yet
        assert!(
            super::at_work(field.world(), field.world().buildings().get(fort).unwrap()).is_some()
        );

        let preview = movement::reachable(field.world(), field.first, scout).unwrap();
        let index = |field: &Field, col, row| field.world().tile_index(at(col, row)).unwrap();
        let beside = index(&field, 23, 4);
        assert_eq!(
            preview.path_to(beside).unwrap().len(),
            3,
            "the fort is in sight: the preview goes up to it"
        );
        assert_eq!(
            preview.costs[preview.tiles.binary_search(&beside).unwrap()],
            6 * POINT,
            "for all its points"
        );
        assert_eq!(
            preview.path_to(index(&field, 24, 4)),
            None,
            "and no further"
        );

        field.walk(&[(21, 4), (22, 4), (23, 4)]).unwrap();
        assert_eq!(field.stands(scout), (at(23, 4), 0));
        assert_eq!(
            field.walk(&[(24, 4)]),
            Err(CommandRejection::IllegalMove {
                reason: "not enough movement points left"
            })
        );
    }

    #[test]
    fn test_a_road_past_a_rivals_fort_takes_neither_units_nor_supply_by_it() {
        let lay_road = |field: &mut Field| {
            field.set_up(|world| (3..14).for_each(|col| roads::link(world, at(col, 4), 1)));
        };
        let mut field = Field::new();
        lay_road(&mut field);
        field.play_turn();
        assert!(
            field.supplied(13, 4),
            "ten tiles of a road, for five points"
        );
        field.rival_outpost(FORT, 9, 4);
        // its own supply, for it to work
        let owner = field.second;
        for col in [22, 18, 14, 10] {
            field.rival_outpost(DEPOT, col, 4);
        }
        field.set_up(|world| world.nation_mut(owner).unwrap().set_power_supply(9));
        for _ in 0..2 {
            field.play_turn();
        }
        assert!(field.supplied(7, 4));
        assert!(!field.supplied(8, 4) && !field.supplied(10, 4));
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4), (8, 4)])
            .expect("up to it");
        assert_eq!(field.stands(field.scout), (at(8, 4), 0));
    }

    #[test]
    fn test_an_order_past_an_unknown_fort_is_taken_and_ends_next_to_it() {
        let mut field = Field::new();
        let scout = field.scout;
        field.set_up(|world| {
            // a short-sighted unit, that sees only what is next to it
            world.unit_mut(scout).unwrap().set_position(at(20, 4));
        });
        field.rival_outpost(FORT, 24, 4);
        field.play_turn();
        let first = field.first;
        // forget the ground around it: nobody has ever been there
        field.set_up(|world| {
            *world.fog_mut(first).unwrap() = crate::simulation::fog::NationFog::with_len(30 * 9);
        });
        let known = super::known_strongholds(field.world(), first);
        assert!(known.is_empty(), "the preview has nothing to tell it by");

        field.session.drain_events();
        field
            .walk(&[(21, 4), (22, 4), (23, 4), (24, 4), (25, 4)])
            .expect("a refusal would tell of a fort nobody has seen");
        assert_eq!(field.stands(scout), (at(23, 4), 0));
        let told = field.session.drain_events();
        assert!(told.iter().any(|event| matches!(
            event,
            GameEvent::Log { message, .. } if message.contains("fort")
        )));
    }

    #[test]
    fn test_a_fort_that_is_off_stops_nobody_and_its_rival_is_not_told() {
        let mut field = Field::new();
        let scout = field.scout;
        let fort = field.rival_outpost(FORT, 24, 4);
        field.set_up(|world| {
            world.unit_mut(scout).unwrap().set_position(at(20, 4));
            world.building_mut(fort).unwrap().switch(false);
        });
        field.play_turn();
        let preview = movement::reachable(field.world(), field.first, scout).unwrap();
        let past = field.world().tile_index(at(24, 4)).unwrap();
        assert_eq!(
            preview.path_to(past),
            None,
            "for all it knows, the fort works"
        );
        field
            .walk(&[(21, 4), (22, 4), (23, 4), (24, 4)])
            .expect("nothing stops it");
        assert_eq!(field.stands(scout), (at(24, 4), 2 * POINT));
    }

    #[test]
    fn test_a_rivals_fort_stops_supply_next_to_it() {
        // a corridor one tile wide between the two
        let mut field = Field::on(
            |_, row| match row {
                4 => TerrainKind::Flat,
                _ => TerrainKind::ShallowWater,
            },
            &[],
        );
        assert!(field.supplied(8, 4));
        // supplied from its own side by a depot, for want of a road there
        let owner = field.second;
        for col in [22, 18, 14, 10] {
            field.rival_outpost(DEPOT, col, 4);
        }
        field.set_up(|world| world.nation_mut(owner).unwrap().set_power_supply(9));
        field.rival_outpost(FORT, 7, 4);
        for _ in 0..2 {
            field.play_turn();
        }
        assert!(field.supplied(5, 4));
        for col in 6..=8 {
            assert!(!field.supplied(col, 4), "({col}, 4)");
        }
    }

    #[test]
    fn test_what_a_node_would_supply_is_what_it_does_once_built() {
        // hills past it, so that not all of it is as far
        let mut field = Field::on(
            |col, _| match col {
                10..=11 => TerrainKind::Hills,
                _ => TerrainKind::Flat,
            },
            &[],
        );
        let site = field.world().tile_index(at(8, 4)).unwrap();
        let known = |field: &Field, index: u32| {
            let fog = field.world().fog_of(field.first).unwrap();
            fog.visibility(index as usize) != TileVisibility::Unexplored
        };
        let supply = |field: &Field| -> Vec<u32> {
            let area = field.world().supply_of(field.first).unwrap();
            (0..30 * 9)
                .filter(|&index| area.contains(index as usize))
                .collect()
        };
        let before = supply(&field);
        let brought = logistics::supply_brought(field.world(), field.first, site, 4);
        assert!(!brought.is_empty());
        assert!(brought.iter().all(|&index| known(&field, index)));

        let explored: Vec<u32> = (0..30 * 9).filter(|&index| known(&field, index)).collect();
        field.build(DEPOT, 8, 4);
        let gained: Vec<u32> = supply(&field)
            .into_iter()
            .filter(|index| !before.contains(index) && explored.contains(index))
            .collect();
        assert_eq!(brought, gained);
        // now that it stands, one more there would bring nothing
        let again = logistics::supply_brought(field.world(), field.first, site, 4);
        assert!(again.iter().all(|&index| !explored.contains(&index)));
    }

    #[test]
    fn test_the_supply_a_node_would_bring_gives_no_unseen_unit_away() {
        // a corridor one tile wide: whatever stands in it stops supply
        let mut field = Field::on(
            |_, row| match row {
                4 => TerrainKind::Flat,
                _ => TerrainKind::ShallowWater,
            },
            &[],
        );
        let (scout, rival) = (field.scout, field.rival);
        let brought = |field: &Field| {
            let site = field.world().tile_index(at(8, 4)).unwrap();
            logistics::supply_brought(field.world(), field.first, site, 4).len()
        };
        // it explores the corridor, then leaves
        field.set_up(|world| world.unit_mut(scout).unwrap().set_position(at(8, 4)));
        field.play_turn();
        assert_eq!(brought(&field), 4);
        field.set_up(|world| {
            world.unit_mut(scout).unwrap().set_position(at(3, 4));
            world.unit_mut(rival).unwrap().set_position(at(11, 4));
        });
        field.play_turn();
        assert_eq!(brought(&field), 4, "nobody watches it");
        field.set_up(|world| world.unit_mut(scout).unwrap().set_position(at(7, 4)));
        field.play_turn();
        assert_eq!(brought(&field), 2, "in sight, it is in the way");
    }

    #[test]
    fn test_the_turns_a_unit_goes_without_supply_are_told_to_its_owner_alone() {
        let mut field = Field::new();
        let scout = field.scout;
        field.set_up(|world| world.unit_mut(scout).unwrap().set_position(at(15, 4)));
        field.play_turn();
        field.play_turn();
        let turns_shown = |field: &Field, viewer: NationId| {
            let snapshot = field.session.snapshot(viewer);
            let index = snapshot
                .unit_ids
                .iter()
                .position(|&id| id == scout.raw())
                .expect("in sight");
            snapshot.unit_turns_unsupplied[index]
        };
        assert_eq!(turns_shown(&field, field.first), 2);
        // seen whole by a rival standing next to it, but for that
        let rival = field.rival;
        field.set_up(|world| world.unit_mut(rival).unwrap().set_position(at(17, 4)));
        field.play_turn();
        assert_eq!(turns_shown(&field, field.first), 3);
        assert_eq!(turns_shown(&field, field.second), 0);
    }

    #[test]
    fn test_a_nations_outposts_and_what_is_cut_off_are_shown_to_it_alone() {
        let mut field = Field::new();
        let near = field.build(DEPOT, 8, 4);
        field
            .walk(&[(4, 4), (5, 4), (6, 4), (7, 4), (8, 4), (9, 4)])
            .unwrap();
        let far = field.build(POST, 12, 4);
        field.switch(near, false);
        field.play_turn();
        let shown = |field: &Field, viewer: NationId| {
            let meta = field.session.snapshot(viewer).meta;
            let of = |nation: NationId| {
                let nation = meta.nations.iter().find(|meta| meta.id == nation.raw());
                nation.unwrap().outposts.clone()
            };
            (of(field.first), of(field.second))
        };
        let (own, rivals) = shown(&field, field.first);
        let own = own.expect("its own outposts");
        assert_eq!(own.surcharge, Ok([(Resource::Credits, 100)].into()));
        assert_eq!(own.cut_off, [far.raw()]);
        let ids: Vec<u32> = own.buildings.iter().map(|building| building.id).collect();
        assert_eq!(ids, [near.raw(), far.raw()]);
        assert!(
            own.buildings
                .iter()
                .all(|building| building.changes.is_empty()),
            "one is off, the other cut off"
        );
        assert_eq!(rivals, None);
        assert_eq!(shown(&field, field.second).0, None);
    }

    #[test]
    fn test_a_game_with_outposts_replays_the_same() {
        let play = || {
            let mut field = Field::on(|_, _| TerrainKind::Flat, &[(8, 3)]);
            let depot = field.build(DEPOT, 8, 4);
            field.build(NODE, 9, 3);
            field
                .session
                .submit(GameCommand::ConstructBuilding {
                    template: named(MINE),
                    tile: at(8, 3),
                })
                .unwrap();
            field
                .session
                .submit(GameCommand::UpgradeBuilding { building: depot })
                .unwrap();
            for _ in 0..4 {
                field.play_turn();
            }
            (
                format!("{:?}", field.session.snapshot(field.first)),
                field.session.command_log().to_vec(),
            )
        };
        assert_eq!(play(), play());
    }

    #[test]
    fn test_a_rivals_outpost_is_not_taken_down() {
        let mut field = Field::new();
        let theirs = field.rival_outpost(POST, 24, 4);
        assert_eq!(
            field
                .session
                .submit(GameCommand::DemolishBuilding { building: theirs }),
            Err(CommandRejection::NotYours(EntityRef::Building(theirs)))
        );
    }

    #[test]
    fn test_what_goes_with_an_outpost_stands_next_to_one_that_is_built() {
        let mut field = Field::new();
        let first = field.first;
        let away = "the outpost it goes with is not next to the tile";
        assert_eq!(field.add(SILO, 6, 2), refused(away));
        field.build(FORT, 6, 2);
        assert_eq!(field.add(SILO, 7, 2), refused(away), "a fort is no depot");
        assert_eq!(
            field.order(SILO, 7, 2),
            refused("only an outpost stands away from a settlement")
        );

        field.order(DEPOT, 6, 4).expect("free ground");
        assert_eq!(
            field.add(SILO, 7, 4),
            refused("the outpost next to the tile is still being built")
        );
        field.play_turn();
        // the ground is an outpost's: the same rules, in the same words
        assert_eq!(
            field.add(SILO, 6, 4),
            refused("the tile is already built on")
        );
        assert_eq!(
            field.add(SILO, 4, 4),
            refused("a settlement is next to the tile")
        );

        let held = field.held(Resource::Credits);
        let surcharge = field.world().outpost_surcharge(first);
        assert_eq!(field.add(SILO, 7, 4), Ok(()));
        assert_eq!(
            field.held(Resource::Credits),
            held - 100,
            "its price, and nothing for the outposts there are"
        );
        assert_eq!(
            field.world().outpost_surcharge(first),
            surcharge,
            "nor does it make the next one dearer"
        );
        let silo = field.world().buildings().get(field.on_tile(7, 4)).unwrap();
        assert_eq!(
            (silo.settlement(), silo.is_outpost(), silo.host()),
            (None, false, Some(field.on_tile(6, 4)))
        );
        assert_eq!(field.owner(7, 4), Some(first), "it holds its tile");

        assert_eq!(
            field.add(SILO, 6, 5),
            refused("the outpost next to the tile has one already")
        );
        assert_eq!(field.add(SHED, 6, 5), Ok(()), "one of another kind can");
    }

    #[test]
    fn test_the_first_outpost_with_room_takes_what_goes_with_it() {
        let mut field = Field::new();
        let first = field.build(DEPOT, 6, 4);
        let second = field.build(DEPOT, 8, 4);
        let host = |field: &Field, col, row| {
            let building = field.world().buildings().get(field.on_tile(col, row));
            building.unwrap().host()
        };
        field.add(SILO, 7, 4).expect("next to both");
        assert_eq!(host(&field, 7, 4), Some(first));
        field.add(SILO, 9, 4).expect("next to the second");
        assert_eq!(host(&field, 9, 4), Some(second));
    }

    #[test]
    fn test_what_goes_with_an_outpost_works_whenever_it_does() {
        let mut field = Field::new();
        let depot = field.build(DEPOT, 6, 4);
        field.add(SILO, 7, 4).expect("next to the depot");
        let silo = field.on_tile(7, 4);

        // switched off, the depot has the works next to it wait
        field.switch(depot, false);
        field.play_turn();
        assert!(field.is_cut_off(silo));
        assert_eq!(field.world().buildings().get(silo).unwrap().level(), 0);
        field.switch(depot, true);
        assert!(!field.is_cut_off(silo));
        field.play_turn();
        assert_eq!(field.world().buildings().get(silo).unwrap().level(), 1);

        let held = field.held(Resource::Metals);
        field.play_turn();
        assert_eq!(field.held(Resource::Metals), held + 2, "it works");
        field.switch(depot, false);
        let credits = field.held(Resource::Credits);
        field.play_turn();
        assert_eq!(field.held(Resource::Metals), held + 2, "and no longer does");
        assert_eq!(
            field.held(Resource::Credits),
            credits,
            "nor does it cost anything"
        );
    }

    #[test]
    fn test_an_outpost_stays_until_what_goes_with_it_is_gone() {
        let mut field = Field::new();
        let depot = field.build(DEPOT, 6, 4);
        field.add(SILO, 7, 4).expect("next to the depot");
        let silo = field.on_tile(7, 4);
        assert_eq!(field.demolish(depot), Err(CommandRejection::DependedOn));

        field.demolish(silo).expect("nothing depends on it");
        assert_eq!(field.owner(7, 4), None, "its tile is free again");
        field.demolish(depot).expect("nor on the depot any longer");
        assert_eq!(field.owner(6, 4), None);
    }

    #[test]
    fn test_what_goes_with_an_outpost_keeps_its_tile_when_a_node_that_opened_it_goes() {
        let mut field = Field::new();
        let first = field.first;
        let node = field.build(NODE, 6, 4);
        field.build(DEPOT, 8, 4);
        field
            .add(SILO, 7, 4)
            .expect("land the node opened, next to the depot");
        field.demolish(node).expect("the silo stands on its own");
        assert_eq!(field.owner(7, 4), Some(first));
        let silo = field.on_tile(7, 4);
        field.demolish(silo).expect("nothing depends on it");
        assert_eq!(field.owner(7, 4), None);
    }

    /// A mine that digs 5 metals a turn next to the settlement, and room for so many of them.
    fn mining(room: ResourceQuantity) -> Field {
        let limits = [(Resource::Metals, room)].into();
        let mut field = Field::storing(limits, |_, _| TerrainKind::Flat, &[(4, 4)]);
        let first = field.first;
        field.set_up(|world| {
            let land = world.tile_mut(at(4, 4)).unwrap().artificial_mut();
            land.set_owner(Some(first));
        });
        field.add(MINE, 4, 4).expect("a deposit on its land");
        field.play_turn();
        field
    }

    /// Play a turn, the change to the metals being the one its forecast told.
    fn metals_after(field: &mut Field) -> ResourceQuantity {
        let held = field.held(Resource::Metals);
        let told = economy::forecast(field.world(), field.first).stocks[&Resource::Metals];
        field.play_turn();
        let after = field.held(Resource::Metals);
        assert_eq!(after, held + told.gained - told.spent, "as forecast");
        after
    }

    #[test]
    fn test_a_full_stock_leaves_the_rest_in_the_ground() {
        let mut field = mining(12);
        let left = |field: &Field| {
            let (_, deposit) = field.world().deposits().iter().next().unwrap();
            deposit.amount()
        };
        for (held, in_ground) in [(5, 995), (10, 990), (12, 988), (12, 988)] {
            assert_eq!(metals_after(&mut field), held);
            assert_eq!(left(&field), in_ground);
        }
        let mine = field.on_tile(4, 4);
        assert!(!field.world().buildings().get(mine).unwrap().halted());
    }

    #[test]
    fn test_with_no_room_for_what_it_makes_a_factory_leaves_its_metals_alone() {
        let limits = [(Resource::Vehicles, 5)].into();
        let mut field = Field::storing(limits, |_, _| TerrainKind::Flat, &[]);
        let first = field.first;
        field.set_up(|world| {
            let nation = world.nation_mut(first).unwrap().resources_mut();
            nation.replenish(Resource::Metals, 12);
        });
        field.build(FORT, 6, 4);
        field.add(WORKS, 7, 4).expect("next to the fort");
        field.play_turn();
        let works = field.on_tile(7, 4);

        // the last turn it has room for some of what it makes, it works in full
        let turn = |field: &mut Field| {
            let credits = field.held(Resource::Credits);
            let metals = metals_after(field);
            let spent = credits - field.held(Resource::Credits);
            (metals, field.held(Resource::Vehicles), spent)
        };
        let made: Vec<_> = (0..5).map(|_| turn(&mut field)).collect();
        assert_eq!(
            made,
            [(9, 2, 2), (6, 4, 2), (3, 5, 2), (3, 5, 2), (3, 5, 2)]
        );
        let grid = economy::forecast(field.world(), field.first).grid;
        assert_eq!(grid.demand, 1, "it stays open, and lit");

        // nor does it want for what it does not take
        field.set_up(|world| {
            let nation = world.nation_mut(first).unwrap().resources_mut();
            nation.consume(Resource::Metals, 3);
        });
        turn(&mut field);
        let halted = |field: &Field| field.world().buildings().get(works).unwrap().halted();
        assert!(!halted(&field));
        field.set_up(|world| {
            let nation = world.nation_mut(first).unwrap().resources_mut();
            nation.consume(Resource::Vehicles, 1);
        });
        turn(&mut field);
        assert!(halted(&field), "there is room again, and no metals");
    }

    #[test]
    fn test_a_building_that_stores_makes_room_while_it_works() {
        let mut field = mining(5);
        let depot = field.build(DEPOT, 6, 4);
        assert_eq!(field.held(Resource::Metals), 5);
        field.add(VAT, 7, 4).expect("next to the depot");
        let vat = field.on_tile(7, 4);
        let room =
            |field: &Field| storage::limits_of(field.world(), field.first)[&Resource::Metals];
        assert_eq!(room(&field), 5, "none while it is being built");
        assert_eq!(metals_after(&mut field), 5);
        assert_eq!(room(&field), 25);
        assert_eq!(metals_after(&mut field), 10);

        // off, or cut off with its depot, it keeps what it holds and takes no more in
        field.switch(vat, false);
        assert_eq!((room(&field), metals_after(&mut field)), (5, 10));
        field.switch(vat, true);
        field.switch(depot, false);
        assert_eq!((room(&field), metals_after(&mut field)), (5, 10));
        field.switch(depot, true);
        assert_eq!((room(&field), metals_after(&mut field)), (25, 15));

        let upgrade = GameCommand::UpgradeBuilding { building: vat };
        field.session.submit(upgrade).expect("a level above it");
        assert_eq!(room(&field), 25, "at its level until it is raised");
        assert_eq!(metals_after(&mut field), 20);
        assert_eq!(room(&field), 45);
    }

    #[test]
    fn test_what_no_longer_fits_is_lost_with_the_building_that_stored_it() {
        let mut field = mining(5);
        field.build(DEPOT, 6, 4);
        field.build(DEPOT, 8, 4);
        field.add(VAT, 7, 4).expect("next to the first");
        field.add(VAT, 9, 4).expect("next to the second");
        let vats = [field.on_tile(7, 4), field.on_tile(9, 4)];
        for _ in 0..12 {
            field.play_turn();
        }
        assert_eq!(field.held(Resource::Metals), 45, "full");

        // the one left keeps what it holds, switched off or not
        field.switch(vats[1], false);
        field.demolish(vats[0]).expect("nothing depends on it");
        assert_eq!(field.held(Resource::Metals), 25);
        let told = field.session.drain_events();
        assert!(told.iter().any(|event| matches!(
            event,
            GameEvent::Log { message, .. } if message.starts_with("20 metals")
        )));
        // and nothing is lost with a building that stored nothing
        let mine = field.on_tile(4, 4);
        field.demolish(mine).expect("nothing depends on it");
        assert_eq!(field.held(Resource::Metals), 25);
    }
}

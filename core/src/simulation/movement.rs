//! How far a unit gets: the entry cost of the ground, the one-unit-per-tile rule, and the tiles a
//! unit can end its turn on.
//!
//! `commands::move_unit` validates an order with `step_cost` and `reachable` previews it with the
//! same function, so the map can never promise a step the order would refuse.
//!
//! Everything here is counted in half points. A scenario and a player count in whole ones, which are
//! turned into halves where they come in, and back where they are shown.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, HashSet},
};

use crate::{
    game::state::{TileIndex, World},
    hex_map::{
        coordinates::CubeCoords, shape::RectangularHexMapShape, terrain::TerrainKind,
        tile::HexMapTile, vegetation::Vegetation,
    },
    simulation::{
        combat, conquest,
        ids::{NationId, UnitId},
        military::{Unit, UnitTemplate},
        outposts,
        roads::{self, Edge, Exits},
        theatre::{KnownTo, Theatre},
    },
};

/// A movement point, in the halves they are counted in.
pub const POINT: u8 = 2;

/// The entry cost of ground no land unit crosses.
pub const IMPASSABLE: u8 = u8::MAX;

/// Half points a forest adds to the entry cost of its ground.
pub const FOREST_EXTRA_COST: u8 = POINT;

/// Half points from a tile to the next along the road that links them, whatever the ground.
pub const ROAD_COST: u8 = 1;

/// Whether a unit gets onto ground of this kind at all: none does onto water, and only one that `climbs`
/// onto mountains. Supply is another matter: it gets over them, for what they cost.
pub fn is_open_to(climbs: bool, kind: TerrainKind) -> bool {
    match kind {
        TerrainKind::DeepWater | TerrainKind::ShallowWater => false,
        TerrainKind::Mountains => climbs,
        TerrainKind::Flat | TerrainKind::Hills | TerrainKind::Ice | TerrainKind::RoughIce => true,
    }
}

/// Half points it takes to enter a tile of this kind, with this vegetation on it, off any road: for supply,
/// and for the units it `is_open_to`.
///
/// A table for now; script-defined per template later, through `UnitTemplate::attributes`.
pub fn entry_cost(kind: TerrainKind, vegetation: Vegetation) -> u8 {
    let ground = match kind {
        TerrainKind::Flat => POINT,
        TerrainKind::Hills | TerrainKind::Ice => 2 * POINT,
        TerrainKind::Mountains | TerrainKind::RoughIce => 3 * POINT,
        TerrainKind::DeepWater | TerrainKind::ShallowWater => return IMPASSABLE,
    };
    if vegetation.is_forest() {
        ground + FOREST_EXTRA_COST
    } else {
        ground
    }
}

/// Half points from a tile onto the one across an edge: along the road there, or by the ground's own
/// entry cost.
pub fn crossing_cost(from: &HexMapTile, edge: Edge, onto: &HexMapTile) -> u8 {
    let ground = onto.natural();
    cost_across(
        from.artificial().exits(),
        edge,
        ground.terrain(),
        ground.vegetation(),
    )
}

/// `crossing_cost`, for what a nation knows of two tiles: the roads out of the one, the ground of the other.
pub fn cost_across(exits: Exits, edge: Edge, kind: TerrainKind, vegetation: Vegetation) -> u8 {
    if exits & (1 << edge) != 0 {
        ROAD_COST
    } else {
        entry_cost(kind, vegetation)
    }
}

/// Why one step cannot be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepRefusal {
    /// Beyond the poles: the map wraps east-west only.
    OffMap,
    NotAdjacent,
    Impassable,
    /// Mountains, for a unit that does not climb.
    Mountains,
    /// Another unit stands there: one unit per tile.
    Occupied,
    NoMovementLeft,
}

impl StepRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::OffMap => "the path leaves the map",
            Self::NotAdjacent => "the path skips a tile",
            Self::Impassable => "the ground cannot be crossed",
            Self::Mountains => "this unit cannot cross mountains",
            Self::Occupied => "the tile is already occupied",
            Self::NoMovementLeft => "not enough movement points left",
        }
    }
}

/// What stands in a unit's way, besides the cost of the ground.
#[derive(Clone, Debug, Default)]
pub struct Obstacles {
    /// Whether mountains do not: they do for any unit that does not climb.
    climbs: bool,
    /// The tiles some other unit stands on: they are not entered.
    occupied: HashSet<TileIndex>,
    /// The tiles where a rival's fort stops it: they are entered, and it goes no further this turn.
    strongholds: BTreeSet<TileIndex>,
    /// Those where an enemy's zone of control does, likewise.
    zones: BTreeSet<TileIndex>,
    /// Those of a rival's settlements, likewise.
    seats: BTreeSet<TileIndex>,
}

impl Obstacles {
    /// Those of a unit, on the field its move is judged or planned on: as things stand, or as far as someone
    /// can tell.
    pub fn facing(theatre: &impl Theatre, unit: UnitId) -> Self {
        let Some(moved) = theatre.unit(unit) else {
            return Self::default();
        };
        let owner = moved.owner();
        let shape = theatre.shape();
        // its own tile is no obstacle to itself
        let others = theatre.units().filter(|&(id, _)| id != unit);
        Self {
            climbs: theatre
                .unit_template(moved.template())
                .is_some_and(UnitTemplate::climbs),
            occupied: others
                .filter_map(|(_, unit)| shape.index_of(unit.position()))
                .chain(theatre.barred_to(owner))
                .collect(),
            strongholds: outposts::strongholds(theatre, owner),
            zones: combat::zones(theatre, owner),
            seats: conquest::seats(theatre, owner),
        }
    }

    /// What makes a unit entering a tile stop there for the turn, if anything does.
    pub fn stop(&self, tile: TileIndex) -> Option<StoppedBy> {
        if self.seats.contains(&tile) {
            Some(StoppedBy::Settlement)
        } else if self.strongholds.contains(&tile) {
            Some(StoppedBy::Fort)
        } else if self.zones.contains(&tile) {
            Some(StoppedBy::Unit)
        } else {
            None
        }
    }
}

/// What stops a unit on its way without barring it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoppedBy {
    Fort,
    /// The one it entered.
    Settlement,
    /// An enemy whose zone of control it entered.
    Unit,
}

/// The half points one step from `from` onto `to` costs a unit with `left` of them, or why it cannot
/// be taken. The wrapped coordinates of the tile entered come with the cost.
///
/// A step needs something left and costs what the road or the ground takes, capped by what is: a unit
/// can always finish on the hill it reached rather than stand one point short of it. Into a rival's
/// settlement, next to its fort, or to an enemy that holds the ground around it, it costs all of it.
pub fn step_cost(
    theatre: &impl Theatre,
    obstacles: &Obstacles,
    from: CubeCoords,
    to: CubeCoords,
    left: u8,
) -> Result<(u8, CubeCoords), StepRefusal> {
    if left == 0 {
        return Err(StepRefusal::NoMovementLeft);
    }
    let shape = theatre.shape();
    let to = shape.wrap(to).ok_or(StepRefusal::OffMap)?;
    let index = shape.index_of(to).ok_or(StepRefusal::OffMap)?;
    let edge = roads::edge_between(shape, from, to).ok_or(StepRefusal::NotAdjacent)?;
    let (left_behind, entered) = shape
        .index_of(from)
        .and_then(|from| theatre.ground(from))
        .zip(theatre.ground(index))
        .ok_or(StepRefusal::OffMap)?;
    let cost = cost_across(left_behind.exits, edge, entered.terrain, entered.vegetation);
    if cost == IMPASSABLE {
        return Err(StepRefusal::Impassable);
    }
    if !is_open_to(obstacles.climbs, entered.terrain) {
        return Err(StepRefusal::Mountains);
    }
    if obstacles.occupied.contains(&index) {
        return Err(StepRefusal::Occupied);
    }
    if obstacles.stop(index).is_some() {
        return Ok((left, to));
    }
    Ok((cost.min(left), to))
}

/// How far a unit gets along a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walk {
    pub to: CubeCoords,
    /// The half points it takes.
    pub spent: u8,
    /// What stops it before the end, if anything does.
    pub stopped: Option<StoppedBy>,
}

/// Follow a path from a unit's tile, to its end or to the first thing that stops the unit. Refused as a whole if
/// a step before that is.
pub fn walk(
    theatre: &impl Theatre,
    id: UnitId,
    unit: &Unit,
    path: &[CubeCoords],
) -> Result<Walk, StepRefusal> {
    let obstacles = Obstacles::facing(theatre, id);
    let mut left = unit.movement_left();
    let mut walk = Walk {
        to: unit.position(),
        spent: 0,
        stopped: None,
    };
    for (taken, step) in path.iter().enumerate() {
        let (cost, entered) = step_cost(theatre, &obstacles, walk.to, *step, left)?;
        left -= cost;
        walk.spent += cost;
        walk.to = entered;
        let tile = theatre.shape().index_of(entered);
        if let Some(stop) = tile.and_then(|tile| obstacles.stop(tile)) {
            walk.stopped = (taken + 1 < path.len()).then_some(stop);
            break;
        }
    }
    Ok(walk)
}

/// The tiles a unit can end this turn on, with the cheapest way to each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reachable {
    /// Row-major indices, ascending, the unit's own tile included.
    pub tiles: Vec<TileIndex>,
    /// Half points spent to reach each one, parallel to `tiles`.
    pub costs: Vec<u8>,
    /// The tile before each one on its cheapest path, parallel to `tiles`; the origin names itself.
    pub parents: Vec<TileIndex>,
}

impl Reachable {
    /// The path from the unit's tile to `tile`, destination last and the origin left out: what
    /// `GameCommand::MoveUnit` takes. `None` for a tile that is not reachable.
    pub fn path_to(&self, tile: TileIndex) -> Option<Vec<TileIndex>> {
        let position = |tile: TileIndex| self.tiles.binary_search(&tile).ok();
        let mut at = position(tile)?;
        let mut path = Vec::new();
        while self.parents[at] != self.tiles[at] {
            path.push(self.tiles[at]);
            at = position(self.parents[at])?;
        }
        path.reverse();
        Some(path)
    }
}

/// The cheapest way onto each tile within `budget` half points of `origin`, itself included, in tile order:
/// what it costs and the tile before it. `step` says what a step costs and where it leads, if it can be
/// taken with so much left.
pub fn spread(
    shape: RectangularHexMapShape,
    origin: CubeCoords,
    budget: u8,
    step: impl Fn(CubeCoords, CubeCoords, u8) -> Option<(u8, CubeCoords)>,
) -> Vec<(TileIndex, (u8, TileIndex))> {
    let Some(origin) = shape.index_of(origin) else {
        return Vec::new();
    };
    // Dijkstra over a budget this small is a handful of relaxations: no need for a decrease-key
    let mut best: BTreeMap<TileIndex, (u8, TileIndex)> = BTreeMap::from([(origin, (0, origin))]);
    let mut frontier = BinaryHeap::from([Reverse((0u8, origin))]);
    while let Some(Reverse((spent, index))) = frontier.pop() {
        if best.get(&index).is_some_and(|&(cost, _)| cost < spent) {
            continue;
        }
        let Some(coords) = shape.coords_at(index) else {
            continue;
        };
        for neighbor in shape.neighbors(coords) {
            let Some((cost, entered)) = step(coords, neighbor, budget - spent) else {
                continue;
            };
            let Some(entered) = shape.index_of(entered) else {
                continue;
            };
            let total = spent + cost;
            if best.get(&entered).is_none_or(|&(known, _)| total < known) {
                best.insert(entered, (total, index));
                frontier.push(Reverse((total, entered)));
            }
        }
    }
    best.into_iter().collect()
}

/// Where `viewer`'s `unit` can get to this turn, by the rules `move_unit` applies.
///
/// Built **for the viewer**, like a projection: a tile the viewer has never explored counts as
/// impassable, so the answer never says anything about ground the viewer has not seen. An order
/// into the unknown can still be given, and is judged against the truth. `None` for a unit the
/// viewer does not own, which is also the only kind the client asks about.
pub fn reachable(world: &World, viewer: NationId, unit: UnitId) -> Option<Reachable> {
    let theatre = KnownTo {
        world,
        nation: viewer,
    };
    let is_ours = theatre
        .unit(unit)
        .is_some_and(|unit| unit.owner() == viewer);
    is_ours.then(|| reach(&theatre, unit))?
}

/// Where a unit can get to this turn over the explored ground of a field. `None` for one that is not there.
pub fn reach(theatre: &impl Theatre, unit: UnitId) -> Option<Reachable> {
    let moved = theatre.unit(unit)?;
    let shape = theatre.shape();
    let obstacles = Obstacles::facing(theatre, unit);
    let budget = moved.movement_left();
    let spread = spread(shape, moved.position(), budget, |from, onto, left| {
        let (cost, entered) = step_cost(theatre, &obstacles, from, onto, left).ok()?;
        let index = shape.index_of(entered)?;
        theatre.is_explored(index).then_some((cost, entered))
    });

    let mut result = Reachable::default();
    for (index, (cost, parent)) in spread {
        result.tiles.push(index);
        result.costs.push(cost);
        result.parents.push(parent);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{FOREST_EXTRA_COST, IMPASSABLE, POINT, entry_cost, is_open_to};
    use crate::hex_map::{terrain::TerrainKind, vegetation::Vegetation};

    const BARE: Vegetation = Vegetation::None;

    #[test]
    fn test_water_is_the_only_ground_nothing_crosses() {
        for kind in [
            TerrainKind::Flat,
            TerrainKind::Hills,
            TerrainKind::Mountains,
            TerrainKind::Ice,
            TerrainKind::RoughIce,
        ] {
            assert!(entry_cost(kind, BARE) < IMPASSABLE, "{kind:?}");
        }
        assert_eq!(entry_cost(TerrainKind::DeepWater, BARE), IMPASSABLE);
        assert_eq!(entry_cost(TerrainKind::ShallowWater, BARE), IMPASSABLE);
        assert!(entry_cost(TerrainKind::Hills, BARE) > entry_cost(TerrainKind::Flat, BARE));
    }

    #[test]
    fn test_mountains_are_open_to_climbers_alone_and_water_to_nobody() {
        for kind in [
            TerrainKind::Flat,
            TerrainKind::Hills,
            TerrainKind::Ice,
            TerrainKind::RoughIce,
        ] {
            assert!(
                is_open_to(false, kind) && is_open_to(true, kind),
                "{kind:?}"
            );
        }
        assert!(is_open_to(true, TerrainKind::Mountains));
        assert!(!is_open_to(false, TerrainKind::Mountains));
        for kind in [TerrainKind::DeepWater, TerrainKind::ShallowWater] {
            assert!(
                !is_open_to(false, kind) && !is_open_to(true, kind),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn test_a_forest_slows_its_ground_down() {
        let forest = Vegetation::Forest;
        assert_eq!(
            entry_cost(TerrainKind::Flat, forest),
            POINT + FOREST_EXTRA_COST
        );
        assert_eq!(
            entry_cost(TerrainKind::Hills, forest),
            2 * POINT + FOREST_EXTRA_COST
        );
        assert_eq!(entry_cost(TerrainKind::ShallowWater, forest), IMPASSABLE);
    }
}

//! Where a road may go, what laying one costs and takes, and the best way for it.
//!
//! `RoadSurvey` is all a nation knows of it. `commands::lay_road` judges an order by the very `plan` the
//! route finder ends with, so what a player is shown is what an order does - and since a survey holds
//! nothing its nation does not know, neither says anything of ground it has never seen.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

use crate::{
    game::state::{TileIndex, World},
    hex_map::{coordinates::CubeCoords, shape::RectangularHexMapShape, terrain::TerrainKind},
    simulation::{
        economy::ConstructionCosts,
        fog::TileVisibility,
        ids::NationId,
        movement::{self, IMPASSABLE, ROAD_COST},
        resources::ResourceQuantity,
    },
};

use super::{EDGES, Edge, Exits, across, edge_between, opposite, works::RoadWorks};

/// The scenario's figures for laying roads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadRules {
    /// What a tile of road costs on open plains.
    pub cost: ConstructionCosts,
    /// How many times that it costs on hills, on ice or in a forest.
    pub rough: u16,
    /// How many tiles of a road are laid a turn, at least 1.
    pub tiles_per_turn: u8,
}

/// Why no road can be laid on a tile, whatever comes before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundRefusal {
    OffMap,
    Unexplored,
    Mountains,
    Water,
    RivalLand,
}

impl GroundRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::OffMap => "the road leaves the map",
            Self::Unexplored => "a road cannot go over unexplored ground",
            Self::Mountains => "a road cannot cross mountains",
            Self::Water => "a road cannot cross water",
            Self::RivalLand => "a road cannot go over a rival's land",
        }
    }
}

/// Why a nation cannot lay a road on a tile; `None` when it can. The one rule there is about it: orders,
/// routes, what the map shows and the works themselves all go by it.
pub fn ground_refusal(world: &World, nation: NationId, tile: CubeCoords) -> Option<GroundRefusal> {
    let Some((index, ground)) = world.tile_index(tile).zip(world.tile(tile)) else {
        return Some(GroundRefusal::OffMap);
    };
    // first: nothing else is said of ground it has never seen
    let unexplored = world
        .fog_of(nation)
        .is_none_or(|fog| fog.visibility(index as usize) == TileVisibility::Unexplored);
    if unexplored {
        return Some(GroundRefusal::Unexplored);
    }
    let terrain = ground.natural().terrain();
    if terrain == TerrainKind::Mountains {
        return Some(GroundRefusal::Mountains);
    }
    if terrain.is_water() {
        return Some(GroundRefusal::Water);
    }
    match ground.artificial().owner() {
        Some(owner) if owner != nation => Some(GroundRefusal::RivalLand),
        _ => None,
    }
}

/// What a tile is to a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadGround {
    /// A road can go through it.
    Open,
    /// One can start from it as well: a settlement, a building or an outpost of the nation's, or a road.
    Start,
    Refused(GroundRefusal),
}

/// Why a road cannot be laid as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadRefusal {
    Ground {
        tile: TileIndex,
        refusal: GroundRefusal,
    },
    TooShort,
    NoStart,
    /// The path skips a tile.
    Broken,
    /// Every way there is barred.
    NoWay,
    /// There is a road all along already, or there will be.
    NothingToLay,
}

impl RoadRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Ground { refusal, .. } => refusal.reason(),
            Self::TooShort => "a road goes from a tile to another",
            Self::NoStart => "a road starts from a settlement, a building or another road",
            Self::Broken => "the road skips a tile",
            Self::NoWay => "there is no way for a road there",
            Self::NothingToLay => "there is a road there already",
        }
    }
}

/// A road that can be laid, and what comes of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadPlan {
    /// From where it starts to where it ends, both included.
    pub path: Vec<TileIndex>,
    /// How many tiles of it have no road yet: those that are paid for.
    pub tiles: u16,
    /// Paid at once.
    pub cost: ConstructionCosts,
    /// At least 1.
    pub turns: u16,
    /// Half points all along it, as things stand and once it is laid.
    pub walk_before: u32,
    pub walk_after: u32,
}

/// The turn the tiles of a road are laid on, the next one being the first.
#[derive(Debug)]
struct Pace {
    tiles_per_turn: u8,
    turn: u16,
    laid: u8,
}

impl Pace {
    fn new(rules: &RoadRules) -> Self {
        Self {
            tiles_per_turn: rules.tiles_per_turn,
            turn: 1,
            laid: 0,
        }
    }

    /// Lay one more tile, and say on which turn.
    fn lay(&mut self) -> u16 {
        if self.laid >= self.tiles_per_turn {
            self.turn = self.turn.saturating_add(1);
            self.laid = 0;
        }
        self.laid += 1;
        self.turn
    }

    /// Go through a tile another road lays on `turn`, and no further that turn.
    fn wait_for(&mut self, turn: u16) {
        if turn >= self.turn {
            self.turn = turn;
            self.laid = self.tiles_per_turn;
        }
    }
}

/// The roads a nation has under way: where they will go, and when.
#[derive(Clone, Debug, Default)]
struct Coming {
    /// The turn each tile gets its first road on.
    turns: BTreeMap<TileIndex, u16>,
    links: BTreeMap<TileIndex, Exits>,
}

impl Coming {
    /// Follow a road from its start, as the works do. Returns the turn it is finished on.
    fn follow(
        &mut self,
        rules: &RoadRules,
        path: &[TileIndex],
        has_road: impl Fn(TileIndex) -> bool,
    ) -> u16 {
        let mut pace = Pace::new(rules);
        for &tile in path.iter().skip(1) {
            if has_road(tile) || path.first() == Some(&tile) {
                continue;
            }
            match self.turns.get(&tile) {
                Some(&turn) => pace.wait_for(turn),
                None => {
                    self.turns.insert(tile, pace.lay());
                }
            }
        }
        pace.turn
    }
}

/// The turns each road a nation has under way has left, in their order.
pub fn turns_left(world: &World, nation: NationId) -> Vec<u16> {
    follow_works(world, nation).1
}

fn follow_works(world: &World, nation: NationId) -> (Coming, Vec<u16>) {
    let mut coming = Coming::default();
    let Some((rules, nation)) = world.road_rules().zip(world.nations().get(nation)) else {
        return (coming, Vec::new());
    };
    let has_road = |tile: TileIndex| {
        world
            .tile_coords(tile)
            .and_then(|coords| world.tile(coords))
            .is_some_and(|tile| tile.artificial().exits() != 0)
    };
    let turns = nation
        .road_works()
        .iter()
        .map(|works| {
            let path = indices_of(world, works);
            for step in path.windows(2) {
                if let Some(edge) = edge_of(world, step[0], step[1]) {
                    *coming.links.entry(step[0]).or_default() |= 1 << edge;
                    *coming.links.entry(step[1]).or_default() |= 1 << opposite(edge);
                }
            }
            coming.follow(rules, &path, has_road)
        })
        .collect();
    (coming, turns)
}

fn indices_of(world: &World, works: &RoadWorks) -> Vec<TileIndex> {
    let path = works.path().iter();
    path.filter_map(|&tile| world.tile_index(tile)).collect()
}

fn edge_of(world: &World, from: TileIndex, to: TileIndex) -> Option<Edge> {
    edge_between(
        world.shape(),
        world.tile_coords(from)?,
        world.tile_coords(to)?,
    )
}

/// What a nation knows of the ground for laying roads, taken from the world at a given moment.
#[derive(Clone, Debug)]
pub struct RoadSurvey {
    shape: RectangularHexMapShape,
    rules: RoadRules,
    ground: Vec<RoadGround>,
    /// The roads there are, on the tiles it explored.
    exits: Vec<Exits>,
    /// How many times the rules' cost a road costs on each tile: none where there is one, or will be.
    prices: Vec<u16>,
    /// Half points to enter each tile off a road.
    entry_costs: Vec<u8>,
    coming: Coming,
}

impl RoadSurvey {
    /// `None` in a scenario without roads to lay.
    pub fn of(world: &World, nation: NationId) -> Option<Self> {
        let rules = world.road_rules()?.clone();
        let (coming, _) = follow_works(world, nation);
        let tiles = world.tiles_count();
        let mut survey = Self {
            shape: world.shape(),
            ground: Vec::with_capacity(tiles),
            exits: Vec::with_capacity(tiles),
            prices: Vec::with_capacity(tiles),
            entry_costs: Vec::with_capacity(tiles),
            rules,
            coming,
        };
        for (index, coords) in world.shape().coords().enumerate() {
            let refusal = ground_refusal(world, nation, coords);
            let known = world
                .tile(coords)
                .filter(|_| refusal != Some(GroundRefusal::Unexplored));
            let Some(tile) = known else {
                survey
                    .ground
                    .push(RoadGround::Refused(GroundRefusal::Unexplored));
                survey.exits.push(0);
                survey.prices.push(0);
                survey.entry_costs.push(IMPASSABLE);
                continue;
            };
            let (natural, artificial) = (tile.natural(), tile.artificial());
            let exits = artificial.exits();
            // on its own land, so its own
            let stands = artificial.owner() == Some(nation)
                && (artificial.settlement().is_some() || !artificial.buildings().is_empty());
            survey.ground.push(match refusal {
                Some(refusal) => RoadGround::Refused(refusal),
                None if stands || exits != 0 => RoadGround::Start,
                None => RoadGround::Open,
            });
            survey.exits.push(exits);
            let rough = natural.terrain() != TerrainKind::Flat || natural.vegetation().is_forest();
            let free = exits != 0 || survey.coming.turns.contains_key(&(index as TileIndex));
            survey.prices.push(match (free, rough) {
                (true, _) => 0,
                (false, true) => survey.rules.rough,
                (false, false) => 1,
            });
            survey.entry_costs.push(movement::entry_cost(
                natural.terrain(),
                natural.vegetation(),
            ));
        }
        Some(survey)
    }

    /// What each tile of the map is to a road, in tile order.
    pub fn ground(&self) -> &[RoadGround] {
        &self.ground
    }

    /// The best road through some tiles, the first being where it starts: the cheapest one, then the
    /// shortest. A road that is there already costs nothing, so it goes along those it meets.
    pub fn route(&self, stops: &[TileIndex]) -> Result<RoadPlan, RoadRefusal> {
        for &stop in stops {
            self.accept(stop)?;
        }
        let &start = stops.first().ok_or(RoadRefusal::TooShort)?;
        self.accept_start(start)?;
        let mut prices = self.prices.clone();
        prices[start as usize] = 0;
        let mut path = vec![start];
        for legs in stops.windows(2) {
            let leg = self
                .way(&prices, legs[0], legs[1])
                .ok_or(RoadRefusal::NoWay)?;
            for tile in leg {
                // paid once, should the road come back by it
                prices[tile as usize] = 0;
                path.push(tile);
            }
        }
        self.plan(&path)
    }

    /// What laying a road all along a path costs and takes - or why it cannot be.
    pub fn plan(&self, path: &[TileIndex]) -> Result<RoadPlan, RoadRefusal> {
        for &tile in path {
            self.accept(tile)?;
        }
        if path.len() < 2 {
            return Err(RoadRefusal::TooShort);
        }
        self.accept_start(path[0])?;

        let mut plan = RoadPlan {
            path: path.to_vec(),
            tiles: 0,
            cost: ConstructionCosts::new(),
            turns: 1,
            walk_before: 0,
            walk_after: 0,
        };
        let mut lays = false;
        for step in path.windows(2) {
            let (from, to) = (step[0], step[1]);
            let edge = self
                .coords(from)
                .zip(self.coords(to))
                .and_then(|(from, to)| edge_between(self.shape, from, to))
                .ok_or(RoadRefusal::Broken)?;
            let linked = self.exits[from as usize] & (1 << edge) != 0;
            let coming = self.coming.links.get(&from).copied().unwrap_or_default();
            lays |= !linked && coming & (1 << edge) == 0;
            plan.walk_before += u32::from(if linked {
                ROAD_COST
            } else {
                self.entry_costs[to as usize]
            });
            plan.walk_after += u32::from(ROAD_COST);
        }
        if !lays {
            return Err(RoadRefusal::NothingToLay);
        }

        // each tile once, and never the one it starts from
        let mut paid: Vec<TileIndex> = path[1..].to_vec();
        paid.sort_unstable();
        paid.dedup();
        paid.retain(|&tile| tile != path[0] && self.prices[tile as usize] > 0);
        let price: u32 = paid
            .iter()
            .map(|&tile| u32::from(self.prices[tile as usize]))
            .sum();
        plan.tiles = paid.len().min(usize::from(u16::MAX)) as u16;
        if price > 0 {
            plan.cost = self.rules.cost.clone();
            for amount in plan.cost.values_mut() {
                let total = u32::from(*amount).saturating_mul(price);
                *amount = ResourceQuantity::try_from(total).unwrap_or(ResourceQuantity::MAX);
            }
        }
        plan.turns = self
            .coming
            .clone()
            .follow(&self.rules, path, |tile| self.exits[tile as usize] != 0);
        Ok(plan)
    }

    fn accept(&self, tile: TileIndex) -> Result<(), RoadRefusal> {
        let refusal = match self.ground.get(tile as usize) {
            Some(RoadGround::Open | RoadGround::Start) => return Ok(()),
            Some(&RoadGround::Refused(refusal)) => refusal,
            None => GroundRefusal::OffMap,
        };
        Err(RoadRefusal::Ground { tile, refusal })
    }

    fn accept_start(&self, tile: TileIndex) -> Result<(), RoadRefusal> {
        match self.ground.get(tile as usize) {
            Some(RoadGround::Start) => Ok(()),
            _ => Err(RoadRefusal::NoStart),
        }
    }

    fn coords(&self, index: TileIndex) -> Option<CubeCoords> {
        self.shape.coords_at(index)
    }

    /// The tiles from one to another by the best way, the first left out; `None` when there is none.
    fn way(&self, prices: &[u16], from: TileIndex, to: TileIndex) -> Option<Vec<TileIndex>> {
        // what a way costs, then how long it is
        type Toll = (u32, u32);
        let mut best: Vec<Option<(Toll, TileIndex)>> = vec![None; self.ground.len()];
        best[from as usize] = Some(((0, 0), from));
        let mut frontier = BinaryHeap::from([Reverse(((0, 0), from))]);
        while let Some(Reverse((toll, tile))) = frontier.pop() {
            if tile == to {
                break;
            }
            if best[tile as usize].is_some_and(|(known, _)| known < toll) {
                continue;
            }
            let coords = self.coords(tile)?;
            for next in EDGES.filter_map(|edge| across(self.shape, coords, edge)) {
                let next = self.shape.index_of(next)?;
                if matches!(self.ground[next as usize], RoadGround::Refused(_)) {
                    continue;
                }
                let toll = (toll.0 + u32::from(prices[next as usize]), toll.1 + 1);
                if best[next as usize].is_none_or(|(known, _)| toll < known) {
                    best[next as usize] = Some((toll, tile));
                    frontier.push(Reverse((toll, next)));
                }
            }
        }
        let mut path = Vec::new();
        let mut tile = to;
        while tile != from {
            path.push(tile);
            tile = best[tile as usize]?.1;
        }
        path.reverse();
        Some(path)
    }
}

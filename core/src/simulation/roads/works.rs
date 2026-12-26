//! The roads being laid: a tile or so a turn, from where they start.

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
    simulation::ids::NationId,
};

use super::{edge_between, link, planning::ground_refusal};

/// A road a nation ordered and paid for, and that is not finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadWorks {
    /// What is left to lay, from the tile it has reached.
    path: Vec<CubeCoords>,
    turns_total: u16,
}

impl RoadWorks {
    /// A road along `path`, the tile it starts from included, to be laid in `turns`.
    pub fn order(path: Vec<CubeCoords>, turns: u16) -> Self {
        assert!(path.len() >= 2, "a road goes from a tile to another");
        Self {
            path,
            turns_total: turns,
        }
    }

    pub fn path(&self) -> &[CubeCoords] {
        &self.path
    }

    /// The turns it was to take when it was ordered.
    pub fn turns_total(&self) -> u16 {
        self.turns_total
    }

    /// The tile being worked on: the next one without a road.
    pub fn front(&self, world: &World) -> CubeCoords {
        let ahead = &self.path[1..];
        let bare = ahead.iter().find(|&&tile| !has_road(world, tile));
        *bare.unwrap_or(&ahead[ahead.len() - 1])
    }
}

fn has_road(world: &World, tile: CubeCoords) -> bool {
    world
        .tile(tile)
        .is_some_and(|tile| tile.artificial().exits() != 0)
}

/// What became of a road in a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Finished,
    /// The land ahead is a rival's now: it goes no further.
    Barred,
    UnderWay,
}

/// One turn of a nation's roads, in the order they were asked for.
///
/// A road goes no further while a rival's unit stands on its next tile, nor while an earlier one of the
/// nation's is on its way there: that tile was not paid for twice. Nor does it go past a tile laid this
/// very turn, or a road asked for in many short ones would be laid in a turn.
pub fn run_road_works(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let state = world.world();
    let Some(tiles_per_turn) = state.road_rules().map(|rules| rules.tiles_per_turn) else {
        return;
    };
    let Some(under_way) = state
        .nations()
        .get(nation)
        .map(|nation| nation.road_works().to_vec())
        .filter(|works| !works.is_empty())
    else {
        return;
    };
    let mut left: Vec<RoadWorks> = Vec::new();
    let mut fresh = Vec::new();
    for mut works in under_way {
        let message = match advance(world, nation, &mut works, &left, &mut fresh, tiles_per_turn) {
            Progress::UnderWay => {
                left.push(works);
                continue;
            }
            Progress::Finished => "A road is finished.",
            Progress::Barred => "A road stops short: a rival holds the land ahead.",
        };
        events.push(GameEvent::Log {
            nation: Some(nation),
            message: message.to_string(),
        });
    }
    if let Some(nation) = world.nation_mut(nation) {
        nation.set_road_works(left);
    }
}

fn advance(
    world: &mut WorldMut<'_>,
    nation: NationId,
    works: &mut RoadWorks,
    earlier: &[RoadWorks],
    fresh: &mut Vec<CubeCoords>,
    tiles_per_turn: u8,
) -> Progress {
    let mut left = tiles_per_turn;
    // kept apart from the others' until it is done: it goes on past its own
    let mut laid = Vec::new();
    let progress = loop {
        let [reached, next, ..] = works.path[..] else {
            break Progress::Finished;
        };
        let state = world.world();
        if ground_refusal(state, nation, next).is_some() {
            break Progress::Barred;
        }
        // one that meets an older road joins it with its last tile, and goes on past it
        if !has_road(state, next) {
            let waits = earlier.iter().any(|road| road.path[1..].contains(&next))
                || is_held(state, nation, next);
            if left == 0 || waits {
                break Progress::UnderWay;
            }
            left -= 1;
            laid.push(next);
        } else if fresh.contains(&next) {
            left = 0;
        }
        if let Some(edge) = edge_between(state.shape(), reached, next) {
            link(world, reached, edge);
        }
        works.path.remove(0);
    };
    fresh.append(&mut laid);
    progress
}

/// Whether a rival's unit stands on a tile.
fn is_held(world: &World, nation: NationId, tile: CubeCoords) -> bool {
    world
        .units()
        .iter()
        .any(|(_, unit)| unit.owner() != nation && unit.position() == tile)
}

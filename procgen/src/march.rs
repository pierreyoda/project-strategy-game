//! Marching over land, by the costs the game itself has a division pay: how long it takes, how many
//! ways there are, and where two marches meet. Mountains stop them, as they do every division but
//! mountaineers.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
};

use asterra_core::{
    game::state::TileIndex,
    simulation::movement::{IMPASSABLE, POINT, entry_cost},
};

use crate::{
    forests::Forests,
    map::{PlanetSurface, TerrainKind},
};

/// No march gets there.
pub const UNREACHED: u32 = u32::MAX;

/// What it costs to march over a planet.
#[derive(Clone, Debug)]
pub struct Ground<'a> {
    surface: &'a PlanetSurface,
    /// Half points to enter each tile, as `movement::entry_cost` has it.
    entry: Vec<u8>,
    /// The tiles beside each one, listed once: every march goes over them all.
    neighbors: Vec<Vec<TileIndex>>,
}

/// The marches out of one tile.
#[derive(Clone, Debug)]
pub struct Marches {
    /// Half points to each tile, `UNREACHED` where none gets.
    pub costs: Vec<u32>,
    /// The tile each one is entered from.
    from: Vec<TileIndex>,
}

impl Marches {
    /// The tiles of the cheapest march to a tile, both ends included, from that tile back; none
    /// when there is no march.
    pub fn back_from(&self, to: TileIndex) -> Vec<TileIndex> {
        if self.costs[to as usize] == UNREACHED {
            return Vec::new();
        }
        let mut route = vec![to];
        let mut at = to;
        while self.costs[at as usize] > 0 {
            at = self.from[at as usize];
            route.push(at);
        }
        route
    }
}

impl<'a> Ground<'a> {
    pub fn of(surface: &'a PlanetSurface, forests: &Forests) -> Self {
        let entry = surface
            .terrain()
            .iter()
            .zip(forests.vegetation())
            .map(|(&terrain, vegetation)| entry_cost(terrain, vegetation))
            .collect();
        Self::with_entry(surface, entry)
    }

    fn with_entry(surface: &'a PlanetSurface, entry: Vec<u8>) -> Self {
        let neighbors = (0..surface.tiles_count() as TileIndex)
            .map(|index| surface.neighbors(index).collect())
            .collect();
        Self {
            surface,
            entry,
            neighbors,
        }
    }

    /// The cheapest marches from a tile to every other one, off the tiles `closed` picks. One can end on
    /// a mountain, whose deposit is worth getting to, but none goes on from there.
    pub fn marches(&self, start: TileIndex, closed: impl Fn(TileIndex) -> bool) -> Marches {
        let tiles = self.surface.tiles_count();
        let mut marches = Marches {
            costs: vec![UNREACHED; tiles],
            from: vec![start; tiles],
        };
        marches.costs[start as usize] = 0;
        let mut heap = BinaryHeap::from([Reverse((0, start))]);
        while let Some(Reverse((reached_at, tile))) = heap.pop() {
            if reached_at > marches.costs[tile as usize] {
                continue;
            }
            if tile != start && self.surface.terrain_at(tile) == TerrainKind::Mountains {
                continue;
            }
            for &next in &self.neighbors[tile as usize] {
                let step = self.entry[next as usize];
                if step == IMPASSABLE || closed(next) {
                    continue;
                }
                let cost = reached_at + u32::from(step);
                if cost < marches.costs[next as usize] {
                    marches.costs[next as usize] = cost;
                    marches.from[next as usize] = tile;
                    heap.push(Reverse((cost, next)));
                }
            }
        }
        marches
    }

    /// How many tiles wide the narrowest passage between two tiles is, mountains taken for walls:
    /// the fewest tiles to hold so that nothing passes, `clear` tiles around either end aside - fewer
    /// for two ends so close that nothing would be left between them. None for neighbors. By
    /// Menger's theorem, as many as there are marches side by side: each one is found by a
    /// breadth-first search, those before it made way for.
    pub fn narrowest(&self, a: TileIndex, b: TileIndex, clear: u32) -> usize {
        let tiles = self.surface.tiles_count();
        // a side that touched the other would let through marches without end, and without a tile to
        // hold against them
        let near = self.surface.within(a, 2 * clear + 1);
        let apart = near.iter().find(|&&(tile, _)| tile == b);
        let clear = match apart {
            Some(&(_, steps)) if steps < 2 => return 0,
            Some(&(_, steps)) => clear.min((steps - 2) / 2),
            None => clear,
        };
        let mut around = [vec![false; tiles], vec![false; tiles]];
        for (around, end) in around.iter_mut().zip([a, b]) {
            for (tile, _) in self.surface.within(end, clear) {
                around[tile as usize] = self.surface.is_land(tile);
            }
        }
        let [sources, sinks] = around;
        let open = |tile: TileIndex| {
            let index = tile as usize;
            self.surface.is_land(tile)
                && (sources[index]
                    || sinks[index]
                    || self.surface.terrain_at(tile) != TerrainKind::Mountains)
        };
        // each tile is two nodes, in and out, with one march between them at most: `next` and
        // `previous` hold the marches found so far
        let mut next = vec![None::<TileIndex>; tiles];
        let mut previous = vec![None::<TileIndex>; tiles];
        let mut found = 0;
        loop {
            // (tile, whether it is its out node), each with the node it was reached from
            let node = |tile: TileIndex, out: bool| tile as usize * 2 + usize::from(out);
            let mut reached = vec![None::<usize>; tiles * 2];
            let mut queue = VecDeque::new();
            for tile in 0..tiles as TileIndex {
                // a source holds as many marches as its sides let out
                if sources[tile as usize] {
                    reached[node(tile, true)] = Some(node(tile, true));
                    queue.push_back((tile, true));
                }
            }
            let mut end = None;
            while let Some((tile, out)) = queue.pop_front() {
                if sinks[tile as usize] {
                    end = Some(node(tile, out));
                    break;
                }
                let mut visit = |to: (TileIndex, bool)| {
                    let slot = &mut reached[node(to.0, to.1)];
                    if slot.is_none() {
                        *slot = Some(node(tile, out));
                        queue.push_back(to);
                    }
                };
                if out {
                    for &neighbor in &self.neighbors[tile as usize] {
                        if open(neighbor)
                            && !sources[neighbor as usize]
                            && next[tile as usize] != Some(neighbor)
                        {
                            visit((neighbor, false));
                        }
                    }
                    // back over the march through this tile, if there is one
                    if previous[tile as usize].is_some() && !sources[tile as usize] {
                        visit((tile, false));
                    }
                } else if let Some(before) = previous[tile as usize] {
                    visit((before, true));
                } else {
                    visit((tile, true));
                }
            }
            let Some(mut at) = end else {
                return found;
            };
            found += 1;
            // the steps of the new march, then those of an old one it takes back
            let (mut taken, mut undone) = (Vec::new(), Vec::new());
            while let Some(before) = reached[at].filter(|&before| before != at) {
                let (from, to) = ((before / 2) as TileIndex, (at / 2) as TileIndex);
                match (before % 2 == 1, at % 2 == 1) {
                    (true, false) if from != to => taken.push((from, to)),
                    (false, true) if from != to => undone.push((to, from)),
                    _ => {}
                }
                at = before;
            }
            for (from, to) in undone {
                if next[from as usize] == Some(to) {
                    next[from as usize] = None;
                }
                if previous[to as usize] == Some(from) {
                    previous[to as usize] = None;
                }
            }
            for (from, to) in taken {
                if !sources[from as usize] {
                    next[from as usize] = Some(to);
                }
                if !sinks[to as usize] {
                    previous[to as usize] = Some(from);
                }
            }
        }
    }
}

/// Whole movement points, out of the halves they are counted in.
pub fn points(halves: u32) -> f64 {
    f64::from(halves) / f64::from(POINT)
}

#[cfg(test)]
mod tests {
    use super::{Ground, UNREACHED, points};
    use crate::{
        forests::Forests,
        map::{PlanetSurface, surface::tests::surface_from_art},
    };

    /// The ground of a map drawn, with nothing growing on it.
    fn bare(surface: &PlanetSurface) -> Ground<'_> {
        use asterra_core::{hex_map::vegetation::Vegetation, simulation::movement::entry_cost};
        let entry = surface
            .terrain()
            .iter()
            .map(|&terrain| entry_cost(terrain, Vegetation::None))
            .collect();
        Ground::with_entry(surface, entry)
    }

    #[test]
    fn test_marches_cost_what_the_game_has_a_division_pay() {
        let surface = surface_from_art("~~~~~~~|~..:.^~|~~~~~~~|~.~~~~~");
        let ground = bare(&surface);
        let marches = ground.marches(8, |_| false);
        let cost = |tile: usize| points(marches.costs[tile]);
        // a plain, then hills for two, a plain, then a mountain for three
        assert_eq!(
            (cost(9), cost(10), cost(11), cost(12)),
            (1.0, 3.0, 4.0, 7.0)
        );
        assert_eq!(marches.costs[22], UNREACHED, "over the sea");
        assert_eq!(marches.back_from(11), [11, 10, 9, 8]);
        assert!(marches.back_from(22).is_empty());
        // around nothing: the only way is closed
        assert_eq!(ground.marches(8, |tile| tile == 10).costs[11], UNREACHED);
    }

    #[test]
    fn test_marches_go_around_mountains_and_not_over_them() {
        let surface = surface_from_art("~~~~~~~|~..^..~|~..^..~|~.....~|~~~~~~~");
        let ground = bare(&surface);
        let marches = ground.marches(8, |_| false);
        let peak = 10;
        assert_eq!(points(marches.costs[peak]), 4.0, "up to it");
        let around = marches.back_from(11);
        assert!(!around.contains(&(peak as u32)) && !around.contains(&17));
        assert_eq!(marches.costs[11], 2 * (around.len() as u32 - 1));
        // with the gap closed, nothing gets past
        let walled = ground.marches(8, |tile| tile / 7 == 3);
        assert_eq!(walled.costs[11], UNREACHED);
        assert_ne!(walled.costs[peak], UNREACHED);
    }

    #[test]
    fn test_the_narrowest_passage_is_as_wide_as_its_fewest_tiles() {
        // two plains with a wall of mountains between them, but for a gap of two tiles
        let surface = surface_from_art(
            "~~~~~~~~~~~|~....^....~|~....^....~|~.........~|~.........~|~....^....~|~~~~~~~~~~~",
        );
        let (west, east) = (3 * 11 + 2, 3 * 11 + 8);
        assert_eq!(bare(&surface).narrowest(west, east, 1), 2);
        let walled = surface_from_art("~~~~~~~~~|~...^...~|~...^...~|~~~~~~~~~");
        assert_eq!(bare(&walled).narrowest(10, 16, 1), 0);
        let open = surface_from_art("~~~~~~~~~~~|~.........~|~.........~|~.........~|~~~~~~~~~~~");
        assert_eq!(bare(&open).narrowest(2 * 11 + 1, 2 * 11 + 9, 1), 3);
    }

    #[test]
    fn test_a_passage_between_two_ends_close_by_is_still_measured() {
        let surface =
            surface_from_art("~~~~~~~~~~~|~.........~|~.........~|~.........~|~~~~~~~~~~~");
        let ground = bare(&surface);
        let west = 2 * 11 + 2;
        assert_eq!(ground.narrowest(west, west, 3), 0, "one and the same");
        assert_eq!(ground.narrowest(west, west + 1, 3), 0, "side by side");
        for steps in 2..8 {
            let width = ground.narrowest(west, west + steps, 3);
            assert!((1..=3).contains(&width), "{steps} apart: {width}");
        }
    }

    #[test]
    fn test_forests_slow_a_march_down() {
        let surface = surface_from_art(&[".........~"; 21].join("|"));
        let forests = Forests::grow(&surface);
        let ground = Ground::of(&surface, &forests);
        for index in 0..surface.tiles_count() as u32 {
            if surface.is_land(index) {
                let points = f64::from(ground.entry[index as usize]) / 2.0;
                assert_eq!(points, if forests.is_wooded(index) { 2.0 } else { 1.0 });
            }
        }
    }
}

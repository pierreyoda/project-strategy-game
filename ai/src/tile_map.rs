//! A figure for every tile of the map: how strong the enemy is there, how far it is, what it is worth.

use std::{cmp::Reverse, collections::BinaryHeap};

use asterra_core::{
    game::state::TileIndex,
    hex_map::{coordinates::CubeCoords, shape::RectangularHexMapShape},
    simulation::roads::Edge,
};

/// Whole numbers, and `None` where there is nothing to tell: a tile out of the reach of whatever it measures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileMap {
    shape: RectangularHexMapShape,
    figures: Vec<Option<i32>>,
}

/// How a figure fades with the distance from where it was put: whole up to `whole`, then less and less, evenly,
/// down to nothing at `nothing` and further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fading {
    pub whole: i32,
    pub nothing: i32,
}

impl Fading {
    fn of(self, value: i32, distance: i32) -> i32 {
        if distance <= self.whole {
            value
        } else if distance >= self.nothing {
            0
        } else {
            let left = i64::from(self.nothing) - i64::from(distance);
            let span = i64::from(self.nothing) - i64::from(self.whole);
            (i64::from(value) * left / span) as i32
        }
    }
}

impl TileMap {
    /// What there is to tell of each tile.
    pub fn telling(
        shape: RectangularHexMapShape,
        figure: impl FnMut(CubeCoords) -> Option<i32>,
    ) -> Self {
        Self {
            shape,
            figures: shape.coords().map(figure).collect(),
        }
    }

    /// The same figure everywhere.
    pub fn new(shape: RectangularHexMapShape, figure: i32) -> Self {
        Self {
            shape,
            figures: vec![Some(figure); shape.tiles_count()],
        }
    }

    /// How far each tile is from the nearest of some, `most` at the most, by what `step` says it takes from one
    /// tile onto the one across an edge: `None` when it cannot be done. Nothing for a tile further than that.
    pub fn ways_from(
        shape: RectangularHexMapShape,
        origins: impl IntoIterator<Item = CubeCoords>,
        most: i32,
        step: impl Fn(TileIndex, Edge, TileIndex) -> Option<i32>,
    ) -> Self {
        let mut figures: Vec<Option<i32>> = vec![None; shape.tiles_count()];
        let mut frontier = BinaryHeap::new();
        for origin in origins {
            if let Some(tile) = shape.index_of(origin) {
                figures[tile as usize] = Some(0);
                frontier.push(Reverse((0, tile)));
            }
        }
        while let Some(Reverse((spent, tile))) = frontier.pop() {
            if figures[tile as usize].is_some_and(|known| known < spent) {
                continue;
            }
            for (edge, onto) in around(shape, tile) {
                let Some(cost) = step(tile, edge, onto) else {
                    continue;
                };
                let total = spent.saturating_add(cost.max(0));
                let known = &mut figures[onto as usize];
                if total <= most && known.is_none_or(|known| total < known) {
                    *known = Some(total);
                    frontier.push(Reverse((total, onto)));
                }
            }
        }
        Self { shape, figures }
    }

    pub fn shape(&self) -> RectangularHexMapShape {
        self.shape
    }

    /// `None` off the map too.
    pub fn at(&self, tile: CubeCoords) -> Option<i32> {
        let tile = self.shape.index_of(tile)?;
        self.figures[tile as usize]
    }

    pub fn set(&mut self, tile: CubeCoords, figure: Option<i32>) {
        if let Some(tile) = self.shape.index_of(tile) {
            self.figures[tile as usize] = figure;
        }
    }

    /// Add to what there is around a tile, less and less with the distance.
    pub fn stamp(&mut self, center: CubeCoords, value: i32, fading: Fading) {
        let shape = self.shape;
        self.add_each(|tile| {
            let distance = shape.distance(center, shape.coords_at(tile)?);
            Some(fading.of(value, distance as i32))
        });
    }

    /// Likewise, by the distances another map tells: nothing where it has none.
    pub fn stamp_along(&mut self, ways: &Self, value: i32, fading: Fading) {
        self.add_each(|tile| {
            let distance = ways.figures.get(tile as usize).copied().flatten()?;
            Some(fading.of(value, distance))
        });
    }

    /// Add another map to this one, taken so many percent of the time - below zero to take it off.
    pub fn add(&mut self, other: &Self, percent: i32) {
        self.add_each(|tile| {
            let figure = other.figures.get(tile as usize).copied().flatten()?;
            Some((i64::from(figure) * i64::from(percent) / 100) as i32)
        });
    }

    /// What figures come to together within so many tiles of each, itself included: what a unit that sees that far
    /// would see from there, for one. Something to tell everywhere.
    pub fn gathered(&self, radius: u32) -> Self {
        let (columns, rows) = (
            i64::from(self.shape.columns()),
            i64::from(self.shape.rows()),
        );
        // no further than the map goes, for none of its tiles to be counted twice around it
        let far = i64::from(radius).min((columns - 1) / 2);
        // what each row comes to up to each of its tiles, over three laps of the map: what is around a tile is a few
        // stretches of rows, across its seam or not
        let mut sums = Vec::with_capacity((rows * (3 * columns + 1)) as usize);
        for row in self.figures.chunks(columns as usize) {
            let mut sum = 0_i64;
            sums.push(sum);
            for figure in row.iter().cycle().take(3 * row.len()) {
                sum += i64::from(figure.unwrap_or(0));
                sums.push(sum);
            }
        }
        let around = |tile: i64| {
            let (col, row) = (tile % columns, tile / columns);
            let nearby = (row - far).max(0)..=(row + far).min(rows - 1);
            let stretches = nearby.map(|other| {
                let down = other - row;
                // see `OffsetCoords`: a row is half a tile further than the one above it
                let first = col - far + (-down).max(0) + (other >> 1) - (row >> 1);
                let start = other * (3 * columns + 1) + columns + first;
                let length = 2 * far + 1 - down.abs();
                sums[(start + length) as usize] - sums[start as usize]
            });
            let sum: i64 = stretches.sum();
            sum.clamp(i32::MIN.into(), i32::MAX.into()) as i32
        };
        Self {
            shape: self.shape,
            figures: (0..rows * columns).map(|tile| Some(around(tile))).collect(),
        }
    }

    /// Bring every figure within bounds.
    pub fn clamp(&mut self, least: i32, most: i32) {
        for figure in self.figures.iter_mut().flatten() {
            *figure = (*figure).max(least).min(most);
        }
    }

    /// Have a figure wherever there was nothing to tell.
    pub fn fill(&mut self, figure: i32) {
        for missing in self.figures.iter_mut().filter(|figure| figure.is_none()) {
            *missing = Some(figure);
        }
    }

    /// Have nothing left to tell wherever another map has nothing.
    pub fn keep_where(&mut self, other: &Self) {
        for (figure, other) in self.figures.iter_mut().zip(&other.figures) {
            if other.is_none() {
                *figure = None;
            }
        }
    }

    /// Where there is nothing to tell, nothing is added.
    fn add_each(&mut self, more: impl Fn(TileIndex) -> Option<i32>) {
        for (tile, figure) in self.figures.iter_mut().enumerate() {
            if let Some((figure, more)) = figure.as_mut().zip(more(tile as TileIndex)) {
                *figure = figure.saturating_add(more);
            }
        }
    }

    /// The tile with the highest figure of all, or among some: the first of them on a tie, and none when there is
    /// nothing to tell of any.
    pub fn highest(&self) -> Option<(CubeCoords, i32)> {
        let figures = self.figures.iter().enumerate();
        let told = figures.filter_map(|(tile, figure)| Some((tile as TileIndex, (*figure)?)));
        let (tile, figure) = first_highest(told)?;
        Some((self.shape.coords_at(tile)?, figure))
    }

    pub fn highest_among(
        &self,
        tiles: impl IntoIterator<Item = CubeCoords>,
    ) -> Option<(CubeCoords, i32)> {
        let told = tiles.into_iter();
        first_highest(told.filter_map(|tile| Some((tile, self.at(tile)?))))
    }
}

/// The tiles across the edges of one, by their row-major indices: what `roads::across` says, without going through
/// their coordinates each time.
fn around(
    shape: RectangularHexMapShape,
    tile: TileIndex,
) -> impl Iterator<Item = (Edge, TileIndex)> {
    let (columns, rows) = (i64::from(shape.columns()), i64::from(shape.rows()));
    let (col, row) = (i64::from(tile) % columns, i64::from(tile) / columns);
    // see `OffsetCoords`: every other row is half a tile further
    let half = row & 1;
    let [north, south] = [row - 1, row + 1];
    let across = [
        (col + half, north),
        (col + 1, row),
        (col + half, south),
        (col + half - 1, south),
        (col - 1, row),
        (col + half - 1, north),
    ];
    let on_map = across.into_iter().enumerate();
    on_map
        .filter(move |(_, (_, row))| (0..rows).contains(row))
        .map(move |(edge, (col, row))| {
            let col = col.rem_euclid(columns);
            (edge, (row * columns + col) as TileIndex)
        })
}

fn first_highest<T>(figures: impl Iterator<Item = (T, i32)>) -> Option<(T, i32)> {
    figures.reduce(|best, next| if next.1 > best.1 { next } else { best })
}

#[cfg(test)]
mod tests {
    use asterra_core::hex_map::{
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
    };
    use asterra_core::simulation::roads;

    use super::{Fading, TileMap, around};

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    fn shape() -> RectangularHexMapShape {
        RectangularHexMapShape::new(12, 7)
    }

    #[test]
    fn test_a_figure_fades_with_the_distance_across_the_seam_of_the_map() {
        let mut map = TileMap::new(shape(), 0);
        let fading = Fading {
            whole: 1,
            nothing: 3,
        };
        map.stamp(at(0, 3), 10, fading);
        let row: Vec<_> = (0..12).map(|col| map.at(at(col, 3)).unwrap()).collect();
        assert_eq!(row, [10, 10, 5, 0, 0, 0, 0, 0, 0, 0, 5, 10]);
        map.stamp(at(1, 3), -4, fading);
        assert_eq!(map.at(at(1, 3)), Some(6));
        assert_eq!(map.at(at(0, 40)), None, "off the map");
    }

    #[test]
    fn test_ways_go_around_what_is_in_the_way_and_stop_at_the_most() {
        // a wall down the third column, open on one row
        let step = |_, _, onto| {
            let onto = OffsetCoords::from(shape().coords_at(onto).unwrap());
            (onto.col() != 2 || onto.row() == 5).then_some(2)
        };
        let ways = TileMap::ways_from(shape(), [at(1, 3)], 12, step);
        assert_eq!(ways.at(at(1, 3)), Some(0));
        assert_eq!(ways.at(at(0, 3)), Some(2));
        assert_eq!(ways.at(at(2, 3)), None);
        assert!(ways.at(at(3, 3)).unwrap() > 4, "around");
        assert_eq!(ways.at(at(6, 3)), None, "too far either way");

        let mut threat = TileMap::new(shape(), 0);
        let fading = Fading {
            whole: 2,
            nothing: 4,
        };
        threat.stamp_along(&ways, 8, fading);
        assert_eq!(threat.at(at(0, 3)), Some(8));
        assert_eq!(threat.at(at(2, 3)), Some(0));
    }

    #[test]
    fn test_the_tiles_around_one_are_those_the_map_has_there() {
        for shape in [shape(), RectangularHexMapShape::new(7, 4)] {
            for (index, tile) in shape.coords().enumerate() {
                let known = roads::EDGES.filter_map(|edge| {
                    let next = roads::across(shape, tile, edge)?;
                    Some((edge, shape.index_of(next)?))
                });
                let known: Vec<_> = known.collect();
                let found: Vec<_> = around(shape, index as u32).collect();
                assert_eq!(found, known, "{tile:?}");
            }
        }
    }

    #[test]
    fn test_what_is_gathered_around_a_tile_is_what_is_within_that_distance() {
        for shape in [shape(), RectangularHexMapShape::new(9, 12)] {
            let mut map = TileMap::new(shape, 0);
            for (index, tile) in shape.coords().enumerate() {
                // nothing alike, and nothing to tell of some
                let figure = (index as i32 * 37) % 101 - 30;
                map.set(tile, (index % 7 != 3).then_some(figure));
            }
            for radius in 0..=4 {
                let gathered = map.gathered(radius);
                for center in shape.coords() {
                    let near = shape
                        .coords()
                        .filter(|&tile| shape.distance(center, tile) <= radius);
                    let sum: i32 = near.filter_map(|tile| map.at(tile)).sum();
                    assert_eq!(gathered.at(center), Some(sum), "{radius} around {center:?}");
                }
            }
        }
    }

    #[test]
    fn test_a_map_tells_what_there_is_to_see_from_every_tile() {
        let mut map = TileMap::new(shape(), 1);
        map.set(at(4, 3), Some(50));
        map.set(at(5, 3), None);
        let seen = map.gathered(1);
        assert_eq!(seen.at(at(4, 3)), Some(55), "five of its neighbours");
        assert_eq!(seen.at(at(5, 3)), Some(55), "whatever it has itself");
        assert_eq!(seen.at(at(0, 0)), Some(5), "at the edge of the map");
        assert_eq!(map.gathered(0).at(at(5, 3)), Some(0));

        map.clamp(2, 40);
        assert_eq!((map.at(at(4, 3)), map.at(at(0, 0))), (Some(40), Some(2)));
        assert_eq!(map.at(at(5, 3)), None);
        let mut kept = TileMap::new(shape(), 9);
        kept.keep_where(&map);
        assert_eq!((kept.at(at(5, 3)), kept.at(at(4, 3))), (None, Some(9)));
        map.fill(7);
        assert_eq!((map.at(at(5, 3)), map.at(at(4, 3))), (Some(7), Some(40)));
    }

    #[test]
    fn test_the_highest_is_the_first_of_those_that_tie() {
        let mut map = TileMap::new(shape(), 0);
        map.set(at(4, 2), Some(7));
        map.set(at(5, 2), Some(7));
        map.set(at(6, 2), None);
        assert_eq!(map.highest(), Some((at(4, 2), 7)));
        assert_eq!(
            map.highest_among([at(6, 2), at(5, 2), at(4, 2)]),
            Some((at(5, 2), 7))
        );
        assert_eq!(map.highest_among([at(6, 2)]), None);
        let mut twice = map.clone();
        twice.add(&map, -50);
        assert_eq!(twice.at(at(4, 2)), Some(4));
        assert_eq!(twice.at(at(6, 2)), None);
    }
}

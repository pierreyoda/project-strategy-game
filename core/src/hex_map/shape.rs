//! Shape of an `HexMap`.

use super::coordinates::{
    CUBE_COORDS_CACHED_DIRECTIONS, CubeCoords, CubeCoordsScalar, OffsetCoords,
};

/// Rectangular map of pointy-top hexes, laid out with `OffsetCoords`, like in Civilization games:
/// - row 0 is the northernmost row (north pole), the last row the southernmost one (south pole);
/// - it wraps around east-west (the last column is adjacent to the first one), but not north-south.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RectangularHexMapShape {
    columns: CubeCoordsScalar,
    rows: CubeCoordsScalar,
}

impl RectangularHexMapShape {
    pub fn new(columns: CubeCoordsScalar, rows: CubeCoordsScalar) -> Self {
        assert!(columns > 0 && rows > 0, "columns > 0 && rows > 0");
        Self { columns, rows }
    }

    pub fn columns(&self) -> CubeCoordsScalar {
        self.columns
    }

    pub fn rows(&self) -> CubeCoordsScalar {
        self.rows
    }

    pub fn tiles_count(&self) -> usize {
        self.columns as usize * self.rows as usize
    }

    /// Iterate over all the tiles, row by row from north to south, each row from west to east.
    pub fn coords(&self) -> impl Iterator<Item = CubeCoords> {
        let (columns, rows) = (self.columns, self.rows);
        (0..rows).flat_map(move |row| {
            (0..columns).map(move |col| CubeCoords::from(OffsetCoords::new(col, row)))
        })
    }

    /// Row-major index of a tile, in the order of `coords`; `None` beyond the poles.
    pub fn index_of(&self, coords: CubeCoords) -> Option<u32> {
        let offset = OffsetCoords::from(self.wrap(coords)?);
        Some(offset.row() as u32 * self.columns as u32 + offset.col() as u32)
    }

    /// Coordinates of a tile from its row-major index.
    pub fn coords_at(&self, index: u32) -> Option<CubeCoords> {
        let columns = self.columns as u32;
        ((index as usize) < self.tiles_count())
            .then(|| OffsetCoords::new((index % columns) as i16, (index / columns) as i16).into())
    }

    /// Bring the given coordinates back within the map by wrapping them around east-west.
    ///
    /// Returns `None` beyond the poles, since the map does not wrap around north-south.
    pub fn wrap(&self, coords: CubeCoords) -> Option<CubeCoords> {
        let offset = OffsetCoords::from(coords);
        if !(0..self.rows).contains(&offset.row()) {
            return None;
        }
        let col = offset.col().rem_euclid(self.columns);
        Some(OffsetCoords::new(col, offset.row()).into())
    }

    /// Hex distance between two tiles, the shortest way round: one lap east or west is a shift of
    /// the axial `q` by the column count, at the same row.
    ///
    /// Computed in `i32`, so that no pair of coordinates can overflow it.
    pub fn distance(&self, from: CubeCoords, to: CubeCoords) -> u32 {
        let lap = i32::from(self.columns);
        let (dq, dr) = (
            i32::from(from.q()) - i32::from(to.q()),
            i32::from(from.r()) - i32::from(to.r()),
        );
        [dq - lap, dq, dq + lap]
            .into_iter()
            .map(|dq| (dq.unsigned_abs() + dr.unsigned_abs() + (dq + dr).unsigned_abs()) / 2)
            .min()
            .unwrap_or_default()
    }

    /// Iterate over the immediate neighbors of the given tile, wrapping around east-west.
    ///
    /// Tiles on the polar rows only have 4 neighbors. On maps narrower than 3 columns,
    /// wrapping around makes some neighbors coincide.
    pub fn neighbors(&self, coords: CubeCoords) -> impl Iterator<Item = CubeCoords> {
        let shape = *self;
        CUBE_COORDS_CACHED_DIRECTIONS
            .into_iter()
            .filter_map(move |direction| shape.wrap(coords + direction))
    }

    /// The same by their row-major indices, each with the edge it is across: north-east first, then clockwise, as
    /// `roads::Edge` has it. For what goes over the whole map many times: it never leaves the indices.
    pub fn indices_around(&self, index: u32) -> impl Iterator<Item = (usize, u32)> {
        let (columns, rows) = (i32::from(self.columns), i32::from(self.rows));
        let (col, row) = (index as i32 % columns, index as i32 / columns);
        // see `OffsetCoords`: every other row is half a tile further
        let half = row & 1;
        let across = [
            (col + half, row - 1),
            (col + 1, row),
            (col + half, row + 1),
            (col + half - 1, row + 1),
            (col - 1, row),
            (col + half - 1, row - 1),
        ];
        across
            .into_iter()
            .enumerate()
            .filter(move |&(_, (_, row))| (0..rows).contains(&row))
            .map(move |(edge, (col, row))| (edge, (row * columns + col.rem_euclid(columns)) as u32))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::{
        hex_map::coordinates::{CubeCoords, OffsetCoords},
        simulation::roads,
    };

    use super::RectangularHexMapShape;

    fn offset_neighbors(
        shape: &RectangularHexMapShape,
        col: i16,
        row: i16,
    ) -> HashSet<OffsetCoords> {
        shape
            .neighbors(OffsetCoords::new(col, row).into())
            .map(OffsetCoords::from)
            .collect()
    }

    #[test]
    fn test_rectangular_shape_coords() {
        let shape = RectangularHexMapShape::new(5, 4);
        let coords: Vec<OffsetCoords> = shape.coords().map(OffsetCoords::from).collect();
        assert_eq!(coords.len(), shape.tiles_count());
        assert_eq!(coords.iter().collect::<HashSet<_>>().len(), coords.len());
        assert_eq!(coords[0], OffsetCoords::new(0, 0));
        assert_eq!(coords[1], OffsetCoords::new(1, 0));
        assert_eq!(coords[5], OffsetCoords::new(0, 1));
        assert_eq!(coords[19], OffsetCoords::new(4, 3));
    }

    #[test]
    fn test_rectangular_shape_wrap() {
        let shape = RectangularHexMapShape::new(5, 4);
        let wrap = |col, row| {
            shape
                .wrap(OffsetCoords::new(col, row).into())
                .map(OffsetCoords::from)
        };
        assert_eq!(wrap(2, 1), Some(OffsetCoords::new(2, 1)));
        assert_eq!(wrap(5, 1), Some(OffsetCoords::new(0, 1)));
        assert_eq!(wrap(-1, 2), Some(OffsetCoords::new(4, 2)));
        assert_eq!(wrap(12, 3), Some(OffsetCoords::new(2, 3)));
        assert_eq!(wrap(2, -1), None);
        assert_eq!(wrap(2, 4), None);
    }

    #[test]
    fn test_rectangular_shape_neighbors_wrap_around_east_west() {
        // odd column count on purpose: pointy-top maps can wrap around with any
        let shape = RectangularHexMapShape::new(5, 4);
        let expected = |coords: &[(i16, i16)]| -> HashSet<OffsetCoords> {
            coords
                .iter()
                .map(|&(col, row)| OffsetCoords::new(col, row))
                .collect()
        };

        // interior, even row
        assert_eq!(
            offset_neighbors(&shape, 2, 2),
            expected(&[(3, 2), (2, 1), (1, 1), (1, 2), (1, 3), (2, 3)])
        );
        // eastern edge, odd row
        assert_eq!(
            offset_neighbors(&shape, 4, 1),
            expected(&[(0, 1), (0, 0), (4, 0), (3, 1), (4, 2), (0, 2)])
        );
        // western edge, even row
        assert_eq!(
            offset_neighbors(&shape, 0, 2),
            expected(&[(1, 2), (0, 1), (4, 1), (4, 2), (4, 3), (0, 3)])
        );
        // north pole
        assert_eq!(
            offset_neighbors(&shape, 0, 0),
            expected(&[(1, 0), (4, 0), (4, 1), (0, 1)])
        );
        // south pole
        assert_eq!(
            offset_neighbors(&shape, 4, 3),
            expected(&[(0, 3), (3, 3), (4, 2), (0, 2)])
        );
    }

    #[test]
    fn test_rectangular_shape_distance_wraps_around_east_west() {
        let shape = RectangularHexMapShape::new(10, 4);
        let distance = |from: (i16, i16), to: (i16, i16)| {
            shape.distance(
                OffsetCoords::new(from.0, from.1).into(),
                OffsetCoords::new(to.0, to.1).into(),
            )
        };
        assert_eq!(distance((3, 1), (3, 1)), 0);
        assert_eq!(distance((0, 0), (3, 0)), 3);
        // across the seam rather than across the map
        assert_eq!(distance((0, 1), (9, 1)), 1);
        assert_eq!(distance((1, 2), (8, 2)), 3);
        assert_eq!(distance((0, 0), (0, 3)), 3);
        assert_eq!(distance((2, 0), (7, 3)), distance((7, 3), (2, 0)));

        // and every neighbor is one step away, the wrapped ones included
        for coords in shape.coords() {
            for neighbor in shape.neighbors(coords) {
                assert_eq!(
                    shape.distance(coords, neighbor),
                    1,
                    "{coords:?} {neighbor:?}"
                );
            }
        }
    }

    #[test]
    fn test_the_tiles_around_one_are_those_the_map_has_there() {
        for shape in
            [(12, 7), (7, 4), (3, 3)].map(|(cols, rows)| RectangularHexMapShape::new(cols, rows))
        {
            for (index, tile) in shape.coords().enumerate() {
                let known = roads::EDGES.filter_map(|edge| {
                    let next = roads::across(shape, tile, edge)?;
                    Some((edge, shape.index_of(next)?))
                });
                let known: Vec<_> = known.collect();
                let found: Vec<_> = shape.indices_around(index as u32).collect();
                assert_eq!(found, known, "{tile:?}");
            }
        }
    }

    #[test]
    fn test_rectangular_shape_neighbors_are_symmetric() {
        let shape = RectangularHexMapShape::new(5, 4);
        for coords in shape.coords() {
            let row = OffsetCoords::from(coords).row();
            let neighbors: Vec<CubeCoords> = shape.neighbors(coords).collect();
            let polar = row == 0 || row == shape.rows() - 1;
            assert_eq!(neighbors.len(), if polar { 4 } else { 6 }, "{coords:?}");
            for neighbor in neighbors {
                assert!(shape.wrap(neighbor) == Some(neighbor));
                assert!(shape.neighbors(neighbor).any(|n| n == coords));
            }
        }
    }
}

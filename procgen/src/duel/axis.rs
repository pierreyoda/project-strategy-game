//! Which way a continent lies: its axis, from the one end to the other.

use asterra_core::game::state::TileIndex;

use crate::map::PlanetSurface;

/// The long axis of a group of tiles, on the map unrolled from the widest band of columns they
/// leave empty, distances in tiles.
#[derive(Clone, Debug)]
pub struct Axis {
    columns: usize,
    /// The column the unrolled map starts at.
    origin: usize,
    center: (f64, f64),
    /// Unit vector towards the second end: the eastern one, or the southern one of an axis that
    /// stands upright.
    direction: (f64, f64),
    /// How far the tiles reach from the center towards each end.
    reach: [f64; 2],
    /// How many times further the tiles spread along the axis than across it.
    pub elongation: f64,
}

impl Axis {
    /// `None` without two tiles to draw a line through, or for tiles that go all the way around
    /// the world: those have no ends.
    pub fn of(surface: &PlanetSurface, tiles: &[TileIndex]) -> Option<Self> {
        let columns = surface.shape().columns() as usize;
        let mut used = vec![false; columns];
        for &index in tiles {
            used[index as usize % columns] = true;
        }
        let (mut widest, mut gap_end, mut run) = (0, None, 0);
        for step in 0..2 * columns {
            run = if used[step % columns] { 0 } else { run + 1 };
            if run > widest {
                (widest, gap_end) = (run, Some(step % columns));
            }
        }
        let origin = (gap_end? + 1) % columns;
        let points: Vec<(f64, f64)> = tiles
            .iter()
            .map(|&index| position(columns, origin, index))
            .collect();
        if points.len() < 2 {
            return None;
        }
        let count = points.len() as f64;
        let center = (
            points.iter().map(|point| point.0).sum::<f64>() / count,
            points.iter().map(|point| point.1).sum::<f64>() / count,
        );
        let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
        for (x, y) in &points {
            let (x, y) = (x - center.0, y - center.1);
            xx += x * x;
            yy += y * y;
            xy += x * y;
        }
        // the principal axes of the tiles: the eigenvectors of their covariance
        let angle = 0.5 * (2.0 * xy).atan2(xx - yy);
        let (sin, cos) = angle.sin_cos();
        let spread = |sin: f64, cos: f64| xx * cos * cos + 2.0 * xy * sin * cos + yy * sin * sin;
        let (along, across) = (spread(sin, cos), spread(cos, -sin));
        let mut axis = Self {
            columns,
            origin,
            center,
            direction: (cos, sin),
            reach: [0.0; 2],
            elongation: (along / across.max(f64::MIN_POSITIVE)).sqrt(),
        };
        for &index in tiles {
            let along = axis.steps_along(index);
            axis.reach[0] = axis.reach[0].max(-along);
            axis.reach[1] = axis.reach[1].max(along);
        }
        Some(axis)
    }

    /// How far a tile lies towards an end, from -1.0 at the first end to 1.0 at the second one.
    pub fn along(&self, index: TileIndex) -> f64 {
        let along = self.steps_along(index);
        let reach = self.reach[usize::from(along > 0.0)];
        if reach > 0.0 { along / reach } else { 0.0 }
    }

    /// Which way a tile lies from the center, in radians: 0.0 towards the second end.
    pub fn bearing(&self, index: TileIndex) -> f64 {
        let (x, y) = self.off_center(index);
        let (cos, sin) = self.direction;
        // across counts for more than along by as much as the tiles are longer than wide, so that a
        // turn goes along the coast evenly
        ((y * cos - x * sin) * self.elongation).atan2(x * cos + y * sin)
    }

    fn steps_along(&self, index: TileIndex) -> f64 {
        let (x, y) = self.off_center(index);
        x * self.direction.0 + y * self.direction.1
    }

    fn off_center(&self, index: TileIndex) -> (f64, f64) {
        let (mut x, y) = position(self.columns, self.origin, index);
        // a tile of the ocean between the ends: from whichever side is nearer
        let around = self.columns as f64;
        if x - self.center.0 > around / 2.0 {
            x -= around;
        } else if self.center.0 - x > around / 2.0 {
            x += around;
        }
        (x - self.center.0, y - self.center.1)
    }
}

/// The center of a tile on the map unrolled from `origin`, in tiles: odd rows half a tile east,
/// rows `√3 / 2` apart.
fn position(columns: usize, origin: usize, index: TileIndex) -> (f64, f64) {
    let (row, col) = (index as usize / columns, index as usize % columns);
    let unrolled = (col + columns - origin) % columns;
    (
        unrolled as f64 + 0.5 * (row & 1) as f64,
        row as f64 * 0.75f64.sqrt(),
    )
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::Axis;
    use crate::map::{Landmasses, PlanetSurface, surface::tests::surface_from_art};

    fn axis(surface: &PlanetSurface) -> Option<Axis> {
        let landmasses = Landmasses::find(surface);
        Axis::of(surface, landmasses.tiles(landmasses.ids().next()?))
    }

    #[test]
    fn test_an_axis_runs_from_one_end_of_a_continent_to_the_other() {
        let surface = surface_from_art("~~~~~~~~~~~~|~.........~~|~.........~~|~~~~~~~~~~~~");
        let axis = axis(&surface).unwrap();
        assert!(axis.elongation > 3.0, "{}", axis.elongation);
        let west = axis.along(12 + 1);
        let east = axis.along(2 * 12 + 9);
        assert!(west < -0.8 && east > 0.8, "{west} and {east}");
        assert!(axis.along(12 + 5).abs() < 0.2);
        // the ocean past the east end, then past the west end
        assert!(axis.bearing(12 + 10).abs() < PI / 2.0);
        assert!(axis.bearing(12).abs() > PI / 2.0);
    }

    #[test]
    fn test_an_axis_is_the_same_across_the_seam() {
        let surface = surface_from_art("~~~~~~~~~~~~|....~~~.....|....~~~.....|~~~~~~~~~~~~");
        let axis = axis(&surface).unwrap();
        assert!(axis.along(12 + 7) < -0.8);
        assert!(axis.along(2 * 12 + 3) > 0.8);
    }

    #[test]
    fn test_land_around_the_world_has_no_ends() {
        assert!(axis(&surface_from_art("~~~~|....|~~~~")).is_none());
        assert!(axis(&surface_from_art("~~~~|~.~~|~~~~")).is_none());
    }
}

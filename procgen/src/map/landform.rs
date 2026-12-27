//! How the land of a planet is laid out: as the noise has it, or as one continent on purpose.
//!
//! The noise graph draws a few continents wherever they fall. A `LoneContinent` steers it instead:
//! its `Outline` lifts the continents' own noise inside the shape of one long continent and sinks
//! it outside, at the very source of the graph, so that everything the graph derives from the lie
//! of the land - the ranges, the hills, the shelves - follows that continent as it would any other.
//! The `Coastline` then keeps that one continent and lays the `Islands` around it.

use std::f64::consts::PI;

use asterra_core::{
    game::rng::{GameRng, RngPurpose},
    hex_map::shape::RectangularHexMapShape,
};
use noise::NoiseFn;
use rand::RngExt;

use super::{projection::CylinderProjection, settings::MapGeneratorSettings};

/// How the land is laid out.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Landform {
    /// A few continents, where the noise has them.
    #[default]
    Continents,
    /// One continent, longer than it is wide, and small islands around it.
    LoneContinent(LoneContinent),
}

/// One continent lying across the map, along its longer side.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LoneContinent {
    /// How many times longer it is than wide, from 1.0.
    pub elongation: f64,
    /// How far it leans off the map's longer side at most, in degrees, either way.
    pub lean: f64,
    /// How far its middle bows out at most, as a share of its half width, either way.
    pub bend: f64,
    /// How much narrower its middle is than an ellipse's, from 0.0 up: what draws the front in.
    pub waist: f64,
    /// What the outline adds to the continents' noise in the heart of the continent...
    pub inland: f64,
    /// ...and takes from it out at sea.
    pub offshore: f64,
    /// The level the hollows of that noise are raised towards in the heart of the continent, and by
    /// how much of the way, from 0.0 to 1.0. Raised hollows are plains, where a higher `inland`
    /// takes the ranges above the height they form at: they are then left along the coast only.
    pub lowlands: f64,
    pub raised: f64,
    /// How gradually it goes from the one to the other, on either side of the coast, as a share of
    /// the way from the middle.
    pub shore: f64,
    /// Weight of the continents' noise itself: 0.0 is a bare oval.
    pub noise: f64,
    pub islands: Islands,
}

/// The islands around a `LoneContinent`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Islands {
    /// How many, on a map of `REFERENCE_TILES`; a bigger one has more, as its coast is longer.
    pub count: u32,
    /// Tiles in one, at least and at most.
    pub smallest: u32,
    pub biggest: u32,
    /// Sea tiles between one and the continent, at least and at most.
    pub nearest: u32,
    pub farthest: u32,
    /// The highest an island gets, in planetary elevation units.
    pub peak: f64,
}

/// Tuned against the `DuelSurvey`: see `DuelSettings`. Two things there is no guessing: `inland` stays
/// near nothing, for the continent to keep the noise's own ranges rather than to wear them around its
/// rim, and what makes dry land of its heart is its hollows, `raised` almost all of the way.
impl Default for LoneContinent {
    fn default() -> Self {
        Self {
            elongation: 1.7,
            lean: 25.0,
            bend: 0.23,
            waist: 0.18,
            inland: 0.04,
            offshore: 0.16,
            lowlands: 0.045,
            raised: 0.97,
            shore: 0.085,
            noise: 1.4,
            islands: Islands::default(),
        }
    }
}

impl Default for Islands {
    fn default() -> Self {
        Self {
            count: 12,
            smallest: 2,
            biggest: 11,
            nearest: 2,
            farthest: 4,
            peak: 0.3,
        }
    }
}

/// The size of map `Islands::count` is given for: 60 x 40.
const REFERENCE_TILES: f64 = 2400.0;

/// How much of the way to the edge of the map the continent reaches at most, the poles' ice and
/// the sea between its two ends across the seam kept clear.
const REACH: f64 = 0.86;

/// One island to lay.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct IslandPlan {
    /// Which way it lies from the middle of the continent, in radians, the continent taken for a
    /// circle: so that the islands spread along the coast and not around a point.
    pub bearing: f64,
    pub tiles: usize,
    /// Sea tiles between it and the continent.
    pub offset: u32,
    /// How high it gets, in planetary elevation units.
    pub peak: f64,
}

/// A `LoneContinent` as one seed has it: how it leans and bends, and its islands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outline {
    shape: LoneContinent,
    /// On the cylinder the noise is sampled on.
    half_length: f64,
    half_width: f64,
    /// The angle of its axis off the parallels.
    angle: f64,
    bend: f64,
    pub(crate) islands: Vec<IslandPlan>,
}

impl Outline {
    /// The outline of the planet these settings generate, if they lay one continent out.
    pub(crate) fn of(settings: &MapGeneratorSettings) -> Option<Self> {
        let Landform::LoneContinent(shape) = settings.get_landform() else {
            return None;
        };
        // the one draw of the planet's own that such a planet makes: its poles are closed
        let mut rng = GameRng::new(u64::from(settings.get_seed()), RngPurpose::PlanetGeneration);
        let mut either_way = |most: f64| (rng.random::<f64>() * 2.0 - 1.0) * most;
        let lean = either_way(shape.lean).to_radians();
        let bend = either_way(shape.bend);

        let map = RectangularHexMapShape::new(settings.get_columns(), settings.get_rows());
        let (_, height) = CylinderProjection::new(&map).height_bounds();
        let land = 4.0 * PI * height * (1.0 - settings.get_ocean_coverage());
        let mut elongation = shape.elongation.max(1.0);
        let upright = if height > PI { PI / 2.0 } else { 0.0 };
        let mut lean = lean;
        let (half_length, half_width) = loop {
            let half_width = (land / (PI * elongation)).sqrt();
            let half_length = half_width * elongation;
            let (sin, cos) = (upright + lean).sin_cos();
            let around = (half_length * cos).hypot(half_width * sin);
            let up = (half_length * sin).hypot(half_width * cos);
            if around <= PI * REACH && up <= height * REACH {
                break (half_length, half_width);
            }
            // straightened first, then made rounder; as round as can be, the map is mostly land
            if lean.abs() > 0.01 {
                lean *= 0.8;
            } else if elongation > 1.01 {
                elongation = 1.0 + (elongation - 1.0) * 0.9;
            } else {
                break (half_length, half_width);
            }
        };

        let islands = draw_islands(&shape.islands, map.tiles_count(), &mut rng);
        Some(Self {
            shape,
            half_length,
            half_width,
            angle: upright + lean,
            bend,
            islands,
        })
    }

    /// Where a point of the cylinder lies on the continent: along it, then across it, each from
    /// -1.0 to 1.0 from one side of its outline to the other.
    pub(crate) fn place(&self, [x, height, z]: [f64; 3]) -> (f64, f64) {
        let around = z.atan2(x);
        let (sin, cos) = self.angle.sin_cos();
        let along = (around * cos + height * sin) / self.half_length;
        let across = (height * cos - around * sin) / self.half_width;
        // bowed around its middle, which leaves the ends level with one another
        let bowed = across - self.bend * (1.0 - along * along).max(-1.0);
        let narrowing = 1.0 - self.shape.waist * (1.0 - along * along).max(0.0);
        (along, bowed / narrowing)
    }

    /// The continents' noise at a point, steered into the outline.
    fn steer(&self, point: [f64; 3], noise: f64) -> f64 {
        let (along, across) = self.place(point);
        let shape = &self.shape;
        let out = (along.hypot(across) - (1.0 - shape.shore)) / (2.0 * shape.shore);
        let out = out.clamp(0.0, 1.0);
        let out = out * out * (3.0 - 2.0 * out);
        let value = shape.noise * noise + shape.inland - (shape.inland + shape.offshore) * out;
        let hollow = (shape.lowlands - value).max(0.0);
        value + hollow * shape.raised * (1.0 - out)
    }
}

/// The islands of one planet, in turn around the continent, evenly but for a little: as many off
/// each half of it.
fn draw_islands(islands: &Islands, tiles: usize, rng: &mut GameRng) -> Vec<IslandPlan> {
    let count = f64::from(islands.count) * (tiles as f64 / REFERENCE_TILES).sqrt();
    let count = (count / 2.0).round() as usize * 2;
    let step = 2.0 * PI / count.max(1) as f64;
    let start = rng.random::<f64>() * step;
    (0..count)
        .map(|index| {
            let jitter = (rng.random::<f64>() - 0.5) * 0.5 * step;
            // squared: more of the small ones
            let size = rng.random::<f64>().powi(2);
            let span = f64::from(islands.biggest.saturating_sub(islands.smallest));
            let height = 0.25 + 0.75 * rng.random::<f64>();
            IslandPlan {
                bearing: start + step * index as f64 + jitter,
                tiles: islands.smallest as usize + (span * size).round() as usize,
                offset: rng.random_range(islands.nearest..=islands.farthest.max(islands.nearest)),
                // a speck stands low, whatever it drew
                peak: islands.peak * height * (0.4 + 0.6 * size),
            }
        })
        .collect()
}

/// The continents' noise, steered into an outline.
pub(crate) struct Steered<S> {
    pub source: S,
    pub outline: Option<Outline>,
}

impl<S: NoiseFn<f64, 3>> NoiseFn<f64, 3> for Steered<S> {
    fn get(&self, point: [f64; 3]) -> f64 {
        let noise = self.source.get(point);
        match &self.outline {
            Some(outline) => outline.steer(point, noise),
            None => noise,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Landform, Outline};
    use crate::{duel::DuelSettings, map::MapGeneratorSettings};

    fn outline(seed: u32, columns: i16, rows: i16) -> Outline {
        Outline::of(&DuelSettings::new(seed, columns, rows).map).expect("one continent")
    }

    #[test]
    fn test_a_planet_of_several_continents_has_no_outline() {
        let settings = MapGeneratorSettings::new(3, 60, 40);
        assert_eq!(settings.get_landform(), Landform::Continents);
        assert_eq!(Outline::of(&settings), None);
    }

    #[test]
    fn test_an_outline_is_high_in_its_heart_and_low_at_sea() {
        let outline = outline(3, 60, 40);
        // the middle of the map, then its seam
        let (heart, seam) = ([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        assert!(outline.steer(heart, 0.0) > 0.0);
        assert!(outline.steer(seam, 0.0) < 0.0);
        assert!(outline.steer(heart, 0.5) > outline.steer(heart, 0.0));
    }

    #[test]
    fn test_an_outline_lies_along_the_longer_side_of_the_map() {
        for seed in 0..20 {
            let wide = outline(seed, 60, 40).angle.to_degrees();
            assert!(wide.abs() <= 45.0, "seed {seed}: {wide}");
            let tall = outline(seed, 40, 80).angle.to_degrees();
            assert!((45.0..=135.0).contains(&tall), "seed {seed}: {tall}");
        }
    }

    #[test]
    fn test_outlines_differ_from_seed_to_seed_and_not_from_draw_to_draw() {
        assert_eq!(outline(7, 60, 40), outline(7, 60, 40));
        assert_ne!(outline(7, 60, 40), outline(8, 60, 40));
    }

    #[test]
    fn test_a_bigger_map_has_more_islands() {
        let few = outline(3, 60, 40).islands.len();
        let many = outline(3, 120, 80).islands.len();
        assert_eq!(few % 2, 0, "as many off each half");
        assert_eq!(many, few * 2);
    }
}

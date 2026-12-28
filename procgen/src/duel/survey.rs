//! How good a map is to fight a duel on: criteria of its own, apart from those a planet of many
//! nations is judged by (`WorldSurvey`), and a score out of them.
//!
//! Where the world's survey asks whether a planet looks like Earth and whether eight nations each
//! find something to live on, this one asks what a map for two is for, theme by theme:
//! - **K, the continent**: one, big, longer than wide, whole but no oval, the sea all around it;
//! - **I, the islands**: small, a few, all the way around it, as many off either half;
//! - **G, the ground**: mostly open, with hills, ranges and forests to fight over;
//! - **S, the starts**: both nations on the continent, one towards each end, with room around them;
//! - **P, parity**: neither has more land, better land or more in the ground;
//! - **M, the middle**: a front neither a gate nor the whole coast, more than one way through, cover
//!   along it, and oil and uranium in reach of both.
//!
//! The score is graded: a criterion missed by a little costs a little. It is what picks a map among
//! its drafts, and what the defaults of `DuelSettings` were tuned for. A few criteria are
//! **mandatory** all the same, whatever the score: without them it is no duel.

use std::fmt;

use asterra_core::{game::state::TileIndex, simulation::ids::EntityIndex};

use super::{
    axis::Axis,
    march::{Ground, Marches, UNREACHED, points},
};
use crate::{
    deposits::{
        Assessor, DepositKind, DepositsGeneratorSettings, Endowment, GUARANTEED_KINDS,
        GeneratedDeposits, Geology, Zone, distance_field, overall, territory_owners,
    },
    forests::Forests,
    map::{
        Criterion, LandmassId, Landmasses, MIN_STRAIT, PlanetSurface, Target, TerrainKind, Unit,
        hull::hull_tiles,
        landmasses::CONTINENT_SHARE,
        shores::{Straightness, Stretch},
        survey::components,
    },
    nations::{GeneratedNations, Habitability, NationsGeneratorSettings},
};

/// A capital's surroundings: the two rings its settlement lays its districts out on.
pub(crate) const HOME_REACH: u32 = 2;
/// Tiles around a capital that no enemy closes: what the narrowest passage is measured beyond.
const CLEAR_OF_CAPITALS: u32 = 3;
/// A second way keeps this far from the first one, in tiles...
const APART: u32 = 3;
/// ...but this close to a capital, where every way starts.
const WAYS_PART: u32 = 6;
/// From this many tiles off the sea, the ground is inland.
const INLAND: u32 = 4;
/// Cover this close, in tiles, is a turn's march away for the slowest of divisions.
const COVER_REACH: u32 = 2;
/// This close to where the realms meet is the front.
const FRONT_REACH: u32 = 2;
/// Contested: the nation farther from it marches no more than this many times as long as the other.
const CONTESTED: f64 = 1.75;

/// What a criterion is about. Each theme weighs in the score as a whole, however many criteria it
/// takes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Theme {
    Continent,
    Islands,
    Ground,
    Starts,
    Parity,
    Middle,
}

impl Theme {
    pub const ALL: [Self; 6] = [
        Self::Continent,
        Self::Islands,
        Self::Ground,
        Self::Starts,
        Self::Parity,
        Self::Middle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Continent => "continent",
            Self::Islands => "islands",
            Self::Ground => "ground",
            Self::Starts => "starts",
            Self::Parity => "parity",
            Self::Middle => "middle",
        }
    }

    /// Share of the score. Parity weighs the most: a duel is won by playing better, not by starting
    /// better.
    pub fn weight(self) -> f64 {
        match self {
            Self::Continent => 0.15,
            Self::Islands => 0.10,
            Self::Ground => 0.15,
            Self::Starts => 0.15,
            Self::Parity => 0.25,
            Self::Middle => 0.20,
        }
    }
}

/// A criterion, graded.
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    pub theme: Theme,
    pub criterion: Criterion,
    /// How far off its target the value is worth nothing at all.
    pub slack: f64,
}

impl Judged {
    /// 1.0 on target, then less the further off it is, down to 0.0 at `slack`. With nothing to
    /// measure, 0.0: a duel with no island has not got its islands right.
    pub fn grade(&self) -> f64 {
        let value = self.criterion.value;
        if value.is_nan() {
            return 0.0;
        }
        let off = match self.criterion.target {
            Target::Within(min, max) => (min - value).max(value - max),
            Target::AtLeast(min) => min - value,
            Target::AtMost(max) => value - max,
            Target::Info => 0.0,
        };
        (1.0 - off.max(0.0) / self.slack).max(0.0)
    }
}

/// Everything the survey measured. A share or a ratio is `NaN` when there was nothing to measure.
#[derive(Clone, Debug, PartialEq)]
pub struct DuelSurvey {
    // K: the continent
    pub continents: usize,
    /// The biggest one, of the land.
    pub continent_share: f64,
    pub land_share: f64,
    /// How many times longer it is than wide.
    pub elongation: f64,
    /// Its land over the tiles of its convex hull: low for a star, high for an oval.
    pub fill: f64,
    /// Its narrowest stretch away from its ends, over its mean width.
    pub waist: f64,
    /// Columns of open sea between its two ends, around the world.
    pub sea_between_ends: f64,
    /// Water inside its coasts, over its own area.
    pub lakes_share: f64,
    /// Its coast in stretches drawn with a ruler.
    pub ruler_coast_share: f64,
    // I: the islands
    pub islands: usize,
    pub islands_per_hundred_coast: f64,
    /// The biggest one, of the land.
    pub biggest_island_share: f64,
    /// The one farthest from the continent, in sea tiles.
    pub farthest_island: f64,
    /// Islands with less sea than `MIN_STRAIT` before other land.
    pub joined_islands: usize,
    /// The widest arc around the continent with no island in it, of a full turn.
    pub widest_gap: f64,
    /// Islands off the half of the continent that has fewer, over those off the other one.
    pub islands_evenness: f64,
    // G: the ground of the continent
    pub plains_share: f64,
    pub hills_share: f64,
    pub mountains_share: f64,
    pub forest_share: f64,
    /// The share of hills and mountains far from the sea, over that along it: under 1.0 for a bowl
    /// of plains with its relief around the rim.
    pub inland_relief: f64,
    /// Open plains with cover within `COVER_REACH`, of them all.
    pub plains_near_cover: f64,
    /// Mountains with another one beside them, of them all: ranges to go around, rather than lone
    /// peaks.
    pub ranged_mountains: f64,
    // S: the starts
    /// Capitals on the continent.
    pub starts_on_continent: usize,
    /// The capital nearest to the middle of the continent: 1.0 at the very end.
    pub towards_the_end: f64,
    /// The capital nearest to the tip of its end.
    pub off_the_tip: f64,
    /// The capital with the least land around it, of the tiles within `HOME_REACH`.
    pub home_land_min: f64,
    /// The capital on the worst site: its habitability.
    pub site_min: f64,
    /// Nations with their guarantees, their capital clear of every deposit.
    pub provided: f64,
    /// Movement points of the cheapest march from one capital to the other, over the tiles between
    /// them as the crow flies.
    pub march_over_distance: f64,
    // P: parity - the lesser nation's over the greater one's
    pub realm_evenness: f64,
    pub habitable_evenness: f64,
    pub site_evenness: f64,
    pub rough_ground_gap: f64,
    pub deposits_evenness: f64,
    pub water_evenness: f64,
    pub metals_evenness: f64,
    pub scarce_evenness: f64,
    /// The gap between what the two march to their first deposit of a kind, the worst of water and
    /// metals, in movement points.
    pub first_deposit_gap: f64,
    // M: the middle
    /// Tiles of the front, over the side of a square as big as the continent.
    pub front_width: f64,
    /// Tiles of the narrowest passage between the capitals.
    pub narrowest_passage: usize,
    /// The best march that keeps away from the cheapest one, over it.
    pub second_way: f64,
    /// Hills, forests and mountains, of the front.
    pub front_cover: f64,
    pub front_mountains: f64,
    /// Oil and uranium both nations can march to, of those on the continent.
    pub contested_scarce: f64,
}

/// The ground a duel is fought on, looked over once: whatever is settled on it, its shape, its
/// forests and the cost of its marches stay what they are.
#[derive(Clone, Debug)]
pub struct Theatre<'a> {
    pub(crate) surface: &'a PlanetSurface,
    pub(crate) forests: Forests,
    pub(crate) habitability: Habitability,
    pub(crate) geology: Geology,
    pub(crate) ground: Ground<'a>,
    pub(crate) landmasses: Landmasses,
    /// The biggest landmass, if there is any land.
    pub(crate) continent: Option<LandmassId>,
    /// From one end of it to the other.
    pub(crate) axis: Option<Axis>,
    /// Hills, forests and mountains: ground that shelters who holds it.
    pub(crate) cover: Vec<bool>,
    /// What there is to say of it before anyone settles.
    bare: DuelSurvey,
}

impl<'a> Theatre<'a> {
    pub fn of(surface: &'a PlanetSurface, nations_settings: &NationsGeneratorSettings) -> Self {
        let forests = Forests::grow(surface);
        let landmasses = Landmasses::find(surface);
        let continent = landmasses
            .ids()
            .max_by_key(|&id| (landmasses.area(id), std::cmp::Reverse(id)));
        let mut bare = DuelSurvey::nowhere();
        let mut axis = None;
        if let Some(continent) = continent {
            let tiles = landmasses.tiles(continent);
            axis = Axis::of(surface, tiles);
            bare.measure_continent(surface, &landmasses, tiles, axis.as_ref());
            bare.measure_ground(surface, &forests, tiles);
            if let Some(axis) = &axis {
                bare.measure_islands(surface, &landmasses, tiles, axis);
            }
        }
        let cover = (0..surface.tiles_count() as TileIndex)
            .map(|index| forests.is_wooded(index) || is_relief(surface, index))
            .collect();
        Self {
            surface,
            cover,
            habitability: Habitability::compute(surface, nations_settings),
            geology: Geology::survey(surface),
            ground: Ground::of(surface, &forests),
            forests,
            landmasses,
            continent,
            axis,
            bare,
        }
    }
}

impl DuelSurvey {
    /// The duel two nations and these deposits make of a theatre.
    pub fn of(
        theatre: &Theatre<'_>,
        nations: &GeneratedNations,
        deposits: &GeneratedDeposits,
        deposits_settings: &DepositsGeneratorSettings,
    ) -> Self {
        let surface = theatre.surface;
        let mut survey = theatre.bare.clone();
        let Some(continent) = theatre.continent else {
            return survey;
        };
        let capitals: Vec<TileIndex> = nations
            .nations()
            .iter()
            .filter_map(|nation| surface.index(nation.capital()))
            .collect();
        survey.starts_on_continent = capitals
            .iter()
            .filter(|&&capital| theatre.landmasses.of(capital) == Some(continent))
            .count();
        if let (Some(axis), &[first, second]) = (&theatre.axis, capitals.as_slice())
            && survey.starts_on_continent == 2
        {
            let capitals = [first, second];
            survey.measure_starts(theatre, nations, deposits, axis, capitals);
            let assessor = Assessor::new(surface, nations, deposits_settings);
            survey.measure_endowments(&assessor.endowments(deposits.deposits()));
            let marches = capitals.map(|capital| theatre.ground.marches(capital, |_| false));
            survey.measure_parity(theatre, nations, deposits, &marches);
            survey.measure_middle(theatre, continent, nations, deposits, capitals, &marches);
        }
        survey
    }

    /// A planet with nothing on it.
    fn nowhere() -> Self {
        Self {
            continents: 0,
            continent_share: f64::NAN,
            land_share: 0.0,
            elongation: f64::NAN,
            fill: f64::NAN,
            waist: f64::NAN,
            sea_between_ends: f64::NAN,
            lakes_share: f64::NAN,
            ruler_coast_share: f64::NAN,
            islands: 0,
            islands_per_hundred_coast: f64::NAN,
            biggest_island_share: f64::NAN,
            farthest_island: f64::NAN,
            joined_islands: 0,
            widest_gap: f64::NAN,
            islands_evenness: f64::NAN,
            plains_share: f64::NAN,
            hills_share: f64::NAN,
            mountains_share: f64::NAN,
            forest_share: f64::NAN,
            inland_relief: f64::NAN,
            plains_near_cover: f64::NAN,
            ranged_mountains: f64::NAN,
            starts_on_continent: 0,
            towards_the_end: f64::NAN,
            off_the_tip: f64::NAN,
            home_land_min: f64::NAN,
            site_min: f64::NAN,
            provided: f64::NAN,
            march_over_distance: f64::NAN,
            realm_evenness: f64::NAN,
            habitable_evenness: f64::NAN,
            site_evenness: f64::NAN,
            rough_ground_gap: f64::NAN,
            deposits_evenness: f64::NAN,
            water_evenness: f64::NAN,
            metals_evenness: f64::NAN,
            scarce_evenness: f64::NAN,
            first_deposit_gap: f64::NAN,
            front_width: f64::NAN,
            narrowest_passage: 0,
            second_way: f64::NAN,
            front_cover: f64::NAN,
            front_mountains: f64::NAN,
            contested_scarce: f64::NAN,
        }
    }

    fn measure_continent(
        &mut self,
        surface: &PlanetSurface,
        landmasses: &Landmasses,
        tiles: &[TileIndex],
        axis: Option<&Axis>,
    ) {
        let land = landmasses.land_tiles() as f64;
        let columns = surface.shape().columns() as usize;
        self.land_share = land / surface.tiles_count() as f64;
        self.continents = landmasses
            .ids()
            .filter(|&id| landmasses.area(id) as f64 / land >= CONTINENT_SHARE)
            .count();
        self.continent_share = tiles.len() as f64 / land;

        let mut on = vec![false; surface.tiles_count()];
        let mut used = vec![false; columns];
        for &index in tiles {
            on[index as usize] = true;
            used[index as usize % columns] = true;
        }
        let as_usize: Vec<usize> = tiles.iter().map(|&index| index as usize).collect();
        self.fill = hull_tiles(columns, &as_usize)
            .map_or(f64::NAN, |hull| tiles.len() as f64 / hull.len() as f64);
        // the widest band of columns it leaves empty
        let (mut widest, mut run) = (0, 0);
        for step in 0..2 * columns {
            run = if used[step % columns] { 0 } else { run + 1 };
            widest = widest.max(run);
        }
        self.sea_between_ends = widest.min(columns) as f64;
        self.ruler_coast_share = Straightness::of(surface.shape(), &on, Stretch::RULER).share();

        let mut waters = components(surface, |index| !surface.is_land(index));
        waters.sort_unstable_by_key(|body| std::cmp::Reverse(body.len()));
        let lakes: usize = waters.iter().skip(1).map(Vec::len).sum();
        self.lakes_share = lakes as f64 / tiles.len() as f64;

        if let Some(axis) = axis {
            self.elongation = axis.elongation;
            // slices of equal length between the two starts' places, each as wide as it has tiles
            const SLICES: usize = 8;
            const ENDS: f64 = 0.6;
            let mut slices = [0usize; SLICES];
            for &index in tiles {
                let along = (axis.along(index) / ENDS + 1.0) / 2.0;
                if (0.0..1.0).contains(&along) {
                    slices[(along * SLICES as f64) as usize] += 1;
                }
            }
            let mean = slices.iter().sum::<usize>() as f64 / SLICES as f64;
            let least = slices.iter().copied().min().unwrap_or(0) as f64;
            self.waist = if mean > 0.0 { least / mean } else { f64::NAN };
        }
    }

    fn measure_ground(&mut self, surface: &PlanetSurface, forests: &Forests, tiles: &[TileIndex]) {
        let share = |picks: &dyn Fn(TileIndex) -> bool| share_of(tiles, picks);
        self.plains_share = share(&|index| surface.terrain_at(index) == TerrainKind::Flat);
        self.hills_share = share(&|index| surface.terrain_at(index) == TerrainKind::Hills);
        self.mountains_share = share(&|index| surface.terrain_at(index) == TerrainKind::Mountains);
        self.forest_share = share(&|index| forests.is_wooded(index));

        let is_relief = |index: TileIndex| is_relief(surface, index);
        let from_sea = distance_field(surface, |index| !surface.is_land(index));
        let (inland, shores): (Vec<TileIndex>, Vec<TileIndex>) = tiles
            .iter()
            .partition(|&&index| from_sea[index as usize] >= INLAND);
        self.inland_relief = share_of(&inland, &is_relief) / share_of(&shores, &is_relief);

        let from_cover = distance_field(surface, |index| {
            surface.is_land(index) && (is_relief(index) || forests.is_wooded(index))
        });
        let open: Vec<TileIndex> = tiles
            .iter()
            .copied()
            .filter(|&index| from_cover[index as usize] > 0)
            .collect();
        self.plains_near_cover =
            share_of(&open, &|index| from_cover[index as usize] <= COVER_REACH);

        let is_mountain = |index: TileIndex| surface.terrain_at(index) == TerrainKind::Mountains;
        let mountains: Vec<TileIndex> = tiles.iter().copied().filter(|&i| is_mountain(i)).collect();
        self.ranged_mountains = share_of(&mountains, &|index| {
            surface.neighbors(index).any(is_mountain)
        });
    }

    fn measure_islands(
        &mut self,
        surface: &PlanetSurface,
        landmasses: &Landmasses,
        continent: &[TileIndex],
        axis: &Axis,
    ) {
        let coast = continent
            .iter()
            .filter(|&&index| surface.is_coastal(index))
            .count();
        let home = landmasses.of(continent[0]);
        let islands: Vec<&[TileIndex]> = landmasses
            .ids()
            .filter(|&id| Some(id) != home)
            .map(|id| landmasses.tiles(id))
            .collect();
        self.islands = islands.len();
        self.islands_per_hundred_coast = islands.len() as f64 * 100.0 / coast as f64;
        if islands.is_empty() {
            return;
        }
        let land = landmasses.land_tiles() as f64;
        let biggest = islands.iter().map(|tiles| tiles.len()).max().unwrap_or(0);
        self.biggest_island_share = biggest as f64 / land;

        let from_continent = distance_field(surface, |index| {
            home.is_some() && landmasses.of(index) == home
        });
        self.farthest_island = islands
            .iter()
            .filter_map(|tiles| tiles.iter().map(|&i| from_continent[i as usize]).min())
            .map(|steps| f64::from(steps) - 1.0)
            .fold(f64::NAN, f64::max);
        self.joined_islands = islands
            .iter()
            .filter(|tiles| {
                tiles.iter().any(|&index| {
                    let own = landmasses.of(index);
                    surface
                        .within(index, MIN_STRAIT)
                        .iter()
                        .any(|&(near, _)| surface.is_land(near) && landmasses.of(near) != own)
                })
            })
            .count();

        // each island where its middle tile lies
        let middles: Vec<TileIndex> = islands.iter().map(|tiles| tiles[tiles.len() / 2]).collect();
        let mut bearings: Vec<f64> = middles.iter().map(|&index| axis.bearing(index)).collect();
        bearings.sort_by(f64::total_cmp);
        let full = 2.0 * std::f64::consts::PI;
        let gaps = (0..bearings.len()).map(|position| {
            let next = bearings[(position + 1) % bearings.len()];
            let gap = (next - bearings[position]).rem_euclid(full);
            if bearings.len() == 1 { full } else { gap }
        });
        self.widest_gap = gaps.fold(0.0, f64::max) / full;
        let first = middles
            .iter()
            .filter(|&&index| axis.bearing(index).abs() > full / 4.0)
            .count();
        self.islands_evenness = evenness(first as f64, (islands.len() - first) as f64);
    }

    fn measure_starts(
        &mut self,
        theatre: &Theatre<'_>,
        nations: &GeneratedNations,
        deposits: &GeneratedDeposits,
        axis: &Axis,
        capitals: [TileIndex; 2],
    ) {
        let (surface, habitability) = (theatre.surface, &theatre.habitability);
        let [first, second] = capitals.map(|capital| axis.along(capital));
        // on either side of the middle, or towards no end at all
        self.towards_the_end = if first * second < 0.0 {
            first.abs().min(second.abs())
        } else {
            0.0
        };
        self.off_the_tip = first.abs().max(second.abs());
        self.home_land_min = capitals
            .map(|capital| home_land(surface, capital))
            .into_iter()
            .fold(f64::NAN, f64::min);
        self.site_min = capitals
            .map(|capital| habitability.score(capital))
            .into_iter()
            .fold(f64::NAN, f64::min);
        let owners = territory_owners(surface, nations);
        let provided = nations
            .nations()
            .iter()
            .zip(capitals)
            .filter(|(nation, capital)| {
                let zone = Zone::of(surface, nations, &owners, nation);
                deposits.on(*capital).next().is_none()
                    && GUARANTEED_KINDS.iter().all(|&(kind, count)| {
                        let found = deposits.of_kind(kind);
                        found.filter(|d| zone.contains(d.tile())).count() >= count
                    })
            })
            .count();
        self.provided = provided as f64 / 2.0;
    }

    fn measure_parity(
        &mut self,
        theatre: &Theatre<'_>,
        nations: &GeneratedNations,
        deposits: &GeneratedDeposits,
        marches: &[Marches; 2],
    ) {
        let habitability = &theatre.habitability;
        let both = nations.nations();
        let of_both = |measure: &dyn Fn(&[TileIndex]) -> f64| {
            [measure(both[0].sphere()), measure(both[1].sphere())]
        };
        let [first, second] = of_both(&|sphere| sphere.len() as f64);
        self.realm_evenness = evenness(first, second);
        let [first, second] =
            of_both(&|sphere| sphere.iter().map(|&index| habitability.score(index)).sum());
        self.habitable_evenness = evenness(first, second);
        self.site_evenness = evenness(both[0].site_score(), both[1].site_score());
        let [first, second] =
            of_both(&|sphere| share_of(sphere, &|index| theatre.cover[index as usize]));
        self.rough_ground_gap = (first - second).abs();

        self.first_deposit_gap = [DepositKind::Water, DepositKind::Metals]
            .into_iter()
            .map(|kind| {
                let first = |marches: &Marches| {
                    let found = deposits.of_kind(kind);
                    found.map(|d| marches.costs[d.tile() as usize]).min()
                };
                match (first(&marches[0]), first(&marches[1])) {
                    (Some(a), Some(b)) if a != UNREACHED && b != UNREACHED => points(a.abs_diff(b)),
                    _ => f64::NAN,
                }
            })
            .fold(
                0.0,
                |worst: f64, gap| if gap.is_nan() { gap } else { worst.max(gap) },
            );
    }

    fn measure_endowments(&mut self, endowments: &[Endowment]) {
        let of = |measure: &dyn Fn(&Endowment) -> f64| {
            evenness(measure(&endowments[0]), measure(&endowments[1]))
        };
        self.deposits_evenness = of(&overall);
        self.water_evenness = of(&|endowment| endowment.water);
        self.metals_evenness = of(&|endowment| endowment.metals);
        self.scarce_evenness = of(&|endowment| endowment.oil + endowment.uranium);
    }

    fn measure_middle(
        &mut self,
        theatre: &Theatre<'_>,
        continent: LandmassId,
        nations: &GeneratedNations,
        deposits: &GeneratedDeposits,
        [first, second]: [TileIndex; 2],
        marches: &[Marches; 2],
    ) {
        let (surface, ground) = (theatre.surface, &theatre.ground);
        let continent = theatre.landmasses.tiles(continent);
        // where the realms meet: the tiles of the one with a tile of the other beside them
        let owner = |index: TileIndex| nations.spheres().owner(index).map(|id| id.index());
        let meets = |side: usize| -> Vec<TileIndex> {
            continent
                .iter()
                .copied()
                .filter(|&index| owner(index) == Some(side))
                .filter(|&index| surface.neighbors(index).any(|n| owner(n) == Some(1 - side)))
                .collect()
        };
        let sides = [meets(0), meets(1)];
        let front = sides[0].len().min(sides[1].len());
        self.front_width = front as f64 / (continent.len() as f64).sqrt();
        let mut at_front = vec![false; surface.tiles_count()];
        for &tile in sides.iter().flatten() {
            for (near, _) in surface.within(tile, FRONT_REACH) {
                at_front[near as usize] = surface.is_land(near);
            }
        }
        let zone: Vec<TileIndex> = continent
            .iter()
            .copied()
            .filter(|&index| at_front[index as usize])
            .collect();
        self.front_cover = share_of(&zone, &|index| theatre.cover[index as usize]);
        self.front_mountains = share_of(&zone, &|index| {
            surface.terrain_at(index) == TerrainKind::Mountains
        });

        self.narrowest_passage = ground.narrowest(first, second, CLEAR_OF_CAPITALS);
        let whole = &marches[0];
        let cheapest = whole.costs[second as usize];
        let straight = surface
            .within(first, u32::MAX)
            .iter()
            .find(|&&(index, _)| index == second)
            .map_or(f64::NAN, |&(_, steps)| f64::from(steps));
        if cheapest != UNREACHED && cheapest > 0 {
            self.march_over_distance = points(cheapest) / straight;
            let mut closed = vec![false; surface.tiles_count()];
            for tile in whole.back_from(second) {
                for (near, _) in surface.within(tile, APART) {
                    closed[near as usize] = true;
                }
            }
            for capital in [first, second] {
                for (near, _) in surface.within(capital, WAYS_PART) {
                    closed[near as usize] = false;
                }
            }
            let around = ground.marches(first, |tile| closed[tile as usize]);
            let second_best = around.costs[second as usize];
            if second_best != UNREACHED {
                self.second_way = f64::from(second_best) / f64::from(cheapest);
            }
        }

        let scarce: Vec<TileIndex> = deposits
            .deposits()
            .iter()
            .filter(|deposit| matches!(deposit.kind(), DepositKind::Oil | DepositKind::Uranium))
            .map(|deposit| deposit.tile())
            .filter(|&index| owner(index).is_some())
            .collect();
        self.contested_scarce = share_of(&scarce, &|index| {
            let costs = [0, 1].map(|side| marches[side].costs[index as usize]);
            let [a, b] = costs.map(f64::from);
            !costs.contains(&UNREACHED) && a.max(b) <= CONTESTED * a.min(b)
        });
    }

    /// The criteria, theme by theme, each with how far off it is worth nothing.
    pub fn judged(&self) -> Vec<Judged> {
        use Target::{AtLeast, AtMost, Within};
        use Theme::{Continent, Ground, Islands, Middle, Parity, Starts};
        use Unit::{Count, Ratio, Share, Tiles};
        let judged = |theme, id, name, value, unit, target, slack| Judged {
            theme,
            criterion: Criterion {
                id,
                name,
                value,
                unit,
                target,
                mandatory: false,
            },
            slack,
        };
        let mandatory = |judged: Judged| Judged {
            criterion: judged.criterion.mandatory(),
            ..judged
        };
        vec![
            mandatory(judged(
                Continent,
                "K1",
                "continents",
                self.continents as f64,
                Count,
                Within(1.0, 1.0),
                1.0,
            )),
            judged(
                Continent,
                "K2",
                "continent, of the land",
                self.continent_share,
                Share,
                Within(0.90, 0.97),
                0.10,
            ),
            judged(
                Continent,
                "K3",
                "land",
                self.land_share,
                Share,
                Within(0.38, 0.48),
                0.10,
            ),
            judged(
                Continent,
                "K4",
                "length over width",
                self.elongation,
                Ratio,
                Within(1.9, 2.6),
                0.6,
            ),
            // whole, but no oval
            judged(
                Continent,
                "K5",
                "land over its hull",
                self.fill,
                Share,
                Within(0.70, 0.86),
                0.15,
            ),
            judged(
                Continent,
                "K6",
                "narrowest stretch over the mean one",
                self.waist,
                Share,
                AtLeast(0.65),
                0.4,
            ),
            mandatory(judged(
                Continent,
                "K7",
                "sea between its ends",
                self.sea_between_ends,
                Tiles,
                AtLeast(6.0),
                6.0,
            )),
            judged(
                Continent,
                "K8",
                "lakes, of its area",
                self.lakes_share,
                Share,
                AtMost(0.02),
                0.05,
            ),
            judged(
                Continent,
                "K9",
                "coast in straight runs of 8 tiles or more",
                self.ruler_coast_share,
                Share,
                AtMost(0.10),
                0.20,
            ),
            judged(
                Islands,
                "I1",
                "islands per 100 tiles of coast",
                self.islands_per_hundred_coast,
                Ratio,
                Within(5.0, 10.0),
                4.0,
            ),
            judged(
                Islands,
                "I2",
                "biggest island, of the land",
                self.biggest_island_share,
                Share,
                AtMost(0.02),
                0.03,
            ),
            judged(
                Islands,
                "I3",
                "farthest island, sea to the continent",
                self.farthest_island,
                Tiles,
                Within(2.0, 6.0),
                4.0,
            ),
            judged(
                Islands,
                "I4",
                "islands under 2 sea tiles from other land",
                self.joined_islands as f64,
                Count,
                AtMost(0.0),
                2.0,
            ),
            judged(
                Islands,
                "I5",
                "widest arc with no island, of the turn",
                self.widest_gap,
                Share,
                AtMost(0.28),
                0.25,
            ),
            judged(
                Islands,
                "I6",
                "islands off either half",
                self.islands_evenness,
                Ratio,
                AtLeast(0.6),
                0.5,
            ),
            judged(
                Ground,
                "G1",
                "plains",
                self.plains_share,
                Share,
                Within(0.58, 0.74),
                0.20,
            ),
            judged(
                Ground,
                "G2",
                "hills",
                self.hills_share,
                Share,
                Within(0.18, 0.32),
                0.15,
            ),
            judged(
                Ground,
                "G3",
                "mountains",
                self.mountains_share,
                Share,
                Within(0.04, 0.12),
                0.08,
            ),
            judged(
                Ground,
                "G4",
                "forests",
                self.forest_share,
                Share,
                Within(0.18, 0.32),
                0.15,
            ),
            judged(
                Ground,
                "G5",
                "hills and mountains inland, over along the sea",
                self.inland_relief,
                Ratio,
                Within(0.80, 2.00),
                0.60,
            ),
            judged(
                Ground,
                "G6",
                "open plains with cover within 2 tiles",
                self.plains_near_cover,
                Share,
                AtLeast(0.80),
                0.40,
            ),
            judged(
                Ground,
                "G7",
                "mountains beside another",
                self.ranged_mountains,
                Share,
                AtLeast(0.70),
                0.60,
            ),
            mandatory(judged(
                Starts,
                "S1",
                "nations on the continent",
                self.starts_on_continent as f64,
                Count,
                Within(2.0, 2.0),
                1.0,
            )),
            mandatory(judged(
                Starts,
                "S2",
                "capital nearest to the middle, towards its end",
                self.towards_the_end,
                Share,
                AtLeast(0.66),
                0.40,
            )),
            judged(
                Starts,
                "S3",
                "capital nearest to its tip, towards its end",
                self.off_the_tip,
                Share,
                AtMost(0.88),
                0.12,
            ),
            judged(
                Starts,
                "S4",
                "land within 2 tiles, the least of the two",
                self.home_land_min,
                Share,
                AtLeast(0.85),
                0.35,
            ),
            judged(
                Starts,
                "S5",
                "habitability of the worst site",
                self.site_min,
                Ratio,
                AtLeast(0.80),
                0.40,
            ),
            mandatory(judged(
                Starts,
                "S6",
                "nations with water and metals at home",
                self.provided,
                Share,
                AtLeast(1.0),
                0.5,
            )),
            judged(
                Starts,
                "S7",
                "march between the capitals, points per tile",
                self.march_over_distance,
                Ratio,
                AtMost(1.5),
                0.7,
            ),
            judged(
                Parity,
                "P1",
                "land nearer to each",
                self.realm_evenness,
                Ratio,
                AtLeast(0.90),
                0.30,
            ),
            judged(
                Parity,
                "P2",
                "habitable land nearer to each",
                self.habitable_evenness,
                Ratio,
                AtLeast(0.90),
                0.30,
            ),
            judged(
                Parity,
                "P3",
                "habitability of the sites",
                self.site_evenness,
                Ratio,
                AtLeast(0.90),
                0.30,
            ),
            judged(
                Parity,
                "P4",
                "gap in rough ground",
                self.rough_ground_gap,
                Share,
                AtMost(0.10),
                0.20,
            ),
            judged(
                Parity,
                "P5",
                "deposits, by worth",
                self.deposits_evenness,
                Ratio,
                AtLeast(0.90),
                0.40,
            ),
            judged(
                Parity,
                "P6",
                "water, by worth",
                self.water_evenness,
                Ratio,
                AtLeast(0.75),
                0.50,
            ),
            judged(
                Parity,
                "P7",
                "metals, by worth",
                self.metals_evenness,
                Ratio,
                AtLeast(0.75),
                0.50,
            ),
            judged(
                Parity,
                "P8",
                "oil and uranium, by worth",
                self.scarce_evenness,
                Ratio,
                AtLeast(0.70),
                0.60,
            ),
            judged(
                Parity,
                "P9",
                "gap to the first water or metals, in points",
                self.first_deposit_gap,
                Ratio,
                AtMost(2.0),
                4.0,
            ),
            judged(
                Middle,
                "M1",
                "front, over the side of the continent",
                self.front_width,
                Ratio,
                Within(0.45, 0.95),
                0.35,
            ),
            judged(
                Middle,
                "M2",
                "narrowest passage",
                self.narrowest_passage as f64,
                Tiles,
                AtLeast(7.0),
                6.0,
            ),
            judged(
                Middle,
                "M3",
                "second way over the first",
                self.second_way,
                Ratio,
                AtMost(1.30),
                0.60,
            ),
            judged(
                Middle,
                "M4",
                "hills, forests and mountains along the front",
                self.front_cover,
                Share,
                Within(0.35, 0.65),
                0.30,
            ),
            judged(
                Middle,
                "M5",
                "mountains along the front",
                self.front_mountains,
                Share,
                AtMost(0.20),
                0.20,
            ),
            judged(
                Middle,
                "M6",
                "oil and uranium in reach of both",
                self.contested_scarce,
                Share,
                AtLeast(0.35),
                0.35,
            ),
        ]
    }

    pub fn criteria(&self) -> Vec<Criterion> {
        self.judged()
            .into_iter()
            .map(|judged| judged.criterion)
            .collect()
    }

    /// How good a theme's criteria are, from 0.0 to 1.0: halfway between their mean grade and the
    /// worst of them. A map is fought over at its weakest point, which a mean alone would hide
    /// behind the criteria that are easily met.
    pub fn theme_score(&self, theme: Theme) -> f64 {
        let grades: Vec<f64> = self
            .judged()
            .iter()
            .filter(|judged| judged.theme == theme)
            .map(Judged::grade)
            .collect();
        let mean = grades.iter().sum::<f64>() / grades.len() as f64;
        let worst = grades.iter().copied().fold(1.0, f64::min);
        (mean + worst) / 2.0
    }

    /// From 0.0 to 1.0: the themes' scores by their weights. Judges nothing mandatory: see
    /// `is_a_duel`.
    pub fn score(&self) -> f64 {
        Theme::ALL
            .iter()
            .map(|&theme| theme.weight() * self.theme_score(theme))
            .sum()
    }

    /// The mandatory criteria the map misses: one with nothing to measure misses too.
    pub fn mandatory_misses(&self) -> Vec<Criterion> {
        self.criteria()
            .into_iter()
            .filter(|criterion| criterion.mandatory && criterion.met() != Some(true))
            .collect()
    }

    pub fn is_a_duel(&self) -> bool {
        self.mandatory_misses().is_empty()
    }

    /// What one draft is preferred to another by: no mandatory criterion missed first, whatever the
    /// score, then the score.
    pub(crate) fn rank(&self) -> (std::cmp::Reverse<usize>, f64) {
        (
            std::cmp::Reverse(self.mandatory_misses().len()),
            self.score(),
        )
    }
}

impl fmt::Display for DuelSurvey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for theme in Theme::ALL {
            writeln!(
                f,
                "{}: {:.0}%",
                theme.name(),
                self.theme_score(theme) * 100.0
            )?;
            for judged in self.judged().iter().filter(|judged| judged.theme == theme) {
                writeln!(f, "{}", judged.criterion)?;
            }
        }
        write!(f, "duel score {:.1}%", self.score() * 100.0)?;
        let misses = self.mandatory_misses();
        if !misses.is_empty() {
            let ids: Vec<&str> = misses.iter().map(|criterion| criterion.id).collect();
            write!(f, ", mandatory criteria missed: {}", ids.join(", "))?;
        }
        Ok(())
    }
}

/// The lesser of two amounts over the greater: 1.0 when they are even, `NaN` with none of either.
pub(crate) fn evenness(a: f64, b: f64) -> f64 {
    let most = a.max(b);
    if most > 0.0 {
        a.min(b) / most
    } else {
        f64::NAN
    }
}

/// The share of the tiles within `HOME_REACH` of a capital that is land it can build on.
pub(crate) fn home_land(surface: &PlanetSurface, capital: TileIndex) -> f64 {
    let around = surface.within(capital, HOME_REACH);
    let land = around.iter().filter(|&&(index, _)| {
        matches!(
            surface.terrain_at(index),
            TerrainKind::Flat | TerrainKind::Hills
        )
    });
    land.count() as f64 / around.len() as f64
}

fn is_relief(surface: &PlanetSurface, index: TileIndex) -> bool {
    matches!(
        surface.terrain_at(index),
        TerrainKind::Hills | TerrainKind::Mountains
    )
}

/// The share of the tiles picked, `NaN` without any tile.
fn share_of(tiles: &[TileIndex], picks: &dyn Fn(TileIndex) -> bool) -> f64 {
    if tiles.is_empty() {
        return f64::NAN;
    }
    tiles.iter().filter(|&&index| picks(index)).count() as f64 / tiles.len() as f64
}

#[cfg(test)]
mod tests {
    use asterra_core::game::state::TileIndex;

    use super::{DuelSurvey, Judged, Theatre, Theme, evenness};
    use crate::{
        deposits::{DepositsGenerator, DepositsGeneratorSettings},
        map::{Criterion, PlanetSurface, Target, Unit, surface::tests::surface_from_art},
        nations::{NationsGenerator, NationsGeneratorSettings},
    };

    fn judged(value: f64, target: Target, slack: f64) -> Judged {
        Judged {
            theme: Theme::Middle,
            criterion: Criterion {
                id: "T1",
                name: "test",
                value,
                unit: Unit::Ratio,
                target,
                mandatory: false,
            },
            slack,
        }
    }

    /// The duel fought between two capitals on a map drawn by hand.
    fn duel(surface: &PlanetSurface, capitals: [TileIndex; 2]) -> DuelSurvey {
        let nations_settings = NationsGeneratorSettings::new(1, 2);
        let deposits_settings = DepositsGeneratorSettings::new(1);
        let theatre = Theatre::of(surface, &nations_settings);
        let nations = NationsGenerator::from_settings(nations_settings).generate_on(
            surface,
            &theatre.forests,
            &theatre.habitability,
            &capitals,
        );
        let generator = DepositsGenerator::from_settings(deposits_settings.clone());
        let natural = generator.generate_natural(surface);
        let deposits = generator.settle(surface, natural, &nations);
        DuelSurvey::of(&theatre, &nations, &deposits, &deposits_settings)
    }

    #[test]
    fn test_a_grade_falls_the_further_off_its_target_a_value_is() {
        let within = |value| judged(value, Target::Within(2.0, 4.0), 2.0).grade();
        assert_eq!((within(2.0), within(3.0), within(4.0)), (1.0, 1.0, 1.0));
        assert_eq!((within(1.0), within(5.0)), (0.5, 0.5));
        assert_eq!((within(0.0), within(-9.0), within(99.0)), (0.0, 0.0, 0.0));
        assert_eq!(judged(0.5, Target::AtLeast(1.0), 2.0).grade(), 0.75);
        assert_eq!(judged(9.0, Target::AtLeast(1.0), 2.0).grade(), 1.0);
        assert_eq!(judged(2.0, Target::AtMost(1.0), 4.0).grade(), 0.75);
        // nothing to measure is nothing to be proud of
        assert_eq!(judged(f64::NAN, Target::AtMost(1.0), 4.0).grade(), 0.0);
    }

    #[test]
    fn test_the_themes_weigh_a_whole_score_and_each_has_its_criteria() {
        let weights: f64 = Theme::ALL.iter().map(|theme| theme.weight()).sum();
        assert!((weights - 1.0).abs() < 1e-9, "{weights}");
        let judged = DuelSurvey::nowhere().judged();
        for theme in Theme::ALL {
            assert!(judged.iter().any(|judged| judged.theme == theme));
        }
        let mut ids: Vec<&str> = judged.iter().map(|judged| judged.criterion.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), judged.len(), "no two criteria under one id");
    }

    #[test]
    fn test_evenness_is_the_lesser_over_the_greater() {
        assert_eq!((evenness(2.0, 4.0), evenness(4.0, 2.0)), (0.5, 0.5));
        assert_eq!(evenness(3.0, 3.0), 1.0);
        assert!(evenness(0.0, 0.0).is_nan());
    }

    /// A long plain in the sea, eleven rows of twenty tiles, and an islet north of it.
    fn long_plain() -> PlanetSurface {
        let sea = "~".repeat(30);
        let mut rows = vec![
            sea.clone(),
            format!("{}..{}", "~".repeat(14), "~".repeat(14)),
        ];
        rows.extend([sea.clone(), sea.clone()]);
        rows.extend(vec![format!("~~~~~{}~~~~~", ".".repeat(20)); 11]);
        rows.extend([sea.clone(), sea]);
        surface_from_art(&rows.join("|"))
    }

    #[test]
    fn test_capitals_at_either_end_of_a_plain_make_an_even_duel() {
        let row = 9 * 30;
        let survey = duel(&long_plain(), [row + 7, row + 22]);
        assert_eq!((survey.continents, survey.islands), (1, 1), "{survey}");
        assert_eq!(survey.starts_on_continent, 2);
        assert!(survey.towards_the_end > 0.6, "{survey}");
        // forests grow on it, and slow the one down more than the other
        assert!(survey.realm_evenness > 0.8, "{survey}");
        // nothing but plains in the way: the whole width is a passage, and any way is as good
        assert_eq!(survey.narrowest_passage, 11);
        assert_eq!(survey.front_mountains, 0.0);
        assert!(survey.march_over_distance >= 1.0);
    }

    #[test]
    fn test_capitals_side_by_side_are_no_duel() {
        let row = 9 * 30;
        let survey = duel(&long_plain(), [row + 7, row + 10]);
        assert_eq!(
            survey.towards_the_end, 0.0,
            "both on one side of the middle"
        );
        assert!(survey.realm_evenness < 0.5, "{survey}");
        assert!(!survey.is_a_duel());
        let even = duel(&long_plain(), [row + 7, row + 22]);
        assert!(survey.score() < even.score());
    }

    #[test]
    fn test_a_nation_off_the_continent_is_no_duel() {
        let row = 9 * 30;
        let survey = duel(&long_plain(), [30 + 14, row + 22]);
        assert_eq!(survey.starts_on_continent, 1);
        assert!(!survey.is_a_duel());
        assert_eq!(survey.theme_score(Theme::Parity), 0.0);
    }

    #[test]
    fn test_an_ocean_is_surveyed_without_a_word() {
        let surface = surface_from_art("~~~~|~~~~");
        let survey = duel(&surface, [0, 2]);
        assert_eq!(survey.continents, 0);
        assert!(!survey.is_a_duel());
        assert!(survey.score() < 0.1, "{survey}");
    }
}

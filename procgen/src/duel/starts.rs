//! Where the two nations of a duel start: one towards each end of the continent, on the pair of
//! sites that gives neither the better half.

use std::{cmp::Reverse, collections::BTreeMap};

use asterra_core::game::state::TileIndex;

use super::{
    march::{Marches, UNREACHED, points},
    survey::{Theatre, evenness, home_land},
};
use crate::deposits::{
    DepositKind, DepositsGeneratorSettings, GeneratedDeposit, HALF_WORTH_DISTANCE,
};

/// Where a start may be, and how many are weighed.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StartsSettings {
    /// How far towards its end of the continent a capital is, at least and at most: 0.0 in the
    /// middle, 1.0 at the very tip.
    pub nearest: f64,
    pub farthest: f64,
    /// Share of the tiles within two of it that is land to build on, at least, where the end has such
    /// a site.
    pub home_land: f64,
    /// Sites weighed at either end: every one of an end's with every one of the other's.
    pub sites: usize,
}

/// The sites weighed at one end keep this far from one another, in tiles: two neighbors make the
/// same start.
const SITES_APART: u32 = 2;

/// Looks for the starts of a duel on one theatre, for one draw of its deposits after another. The
/// marches from a site are kept from one draw to the next: most sites come back.
pub(crate) struct Scout<'a> {
    theatre: &'a Theatre<'a>,
    settings: StartsSettings,
    marches: BTreeMap<TileIndex, Marches>,
}

impl<'a> Scout<'a> {
    pub fn new(theatre: &'a Theatre<'a>, settings: StartsSettings) -> Self {
        Self {
            theatre,
            settings,
            marches: BTreeMap::new(),
        }
    }

    /// The best pairs of starts given what lies in the ground, the best first, `most` of them at
    /// most: the one towards the first end of the continent, then the one towards the second. None
    /// sits on a deposit.
    pub fn weigh(
        &mut self,
        deposits: &[GeneratedDeposit],
        deposits_settings: &DepositsGeneratorSettings,
        most: usize,
    ) -> Vec<[TileIndex; 2]> {
        let theatre = self.theatre;
        let mut barred = vec![false; theatre.surface.tiles_count()];
        for deposit in deposits {
            barred[deposit.tile() as usize] = true;
        }
        let ends = [-1.0, 1.0].map(|end| sites_towards(theatre, &self.settings, &barred, end));
        for &site in ends.iter().flatten() {
            self.marches
                .entry(site)
                .or_insert_with(|| theatre.ground.marches(site, |_| false));
        }
        let mut pairs = Vec::with_capacity(ends[0].len() * ends[1].len());
        for &a in &ends[0] {
            for &b in &ends[1] {
                let marches = [&self.marches[&a], &self.marches[&b]];
                let merit = merit(theatre, [a, b], marches, deposits, deposits_settings);
                pairs.push((merit, [a, b]));
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        pairs.truncate(most);
        pairs.into_iter().map(|(_, pair)| pair).collect()
    }
}

/// The best sites towards one end of the continent, apart from one another.
fn sites_towards(
    theatre: &Theatre<'_>,
    settings: &StartsSettings,
    barred: &[bool],
    end: f64,
) -> Vec<TileIndex> {
    let (Some(continent), Some(axis)) = (theatre.continent, &theatre.axis) else {
        return Vec::new();
    };
    let surface = theatre.surface;
    let mut sites: Vec<(bool, f64, TileIndex)> = theatre
        .landmasses
        .tiles(continent)
        .iter()
        .copied()
        .filter(|&index| {
            (settings.nearest..=settings.farthest).contains(&(axis.along(index) * end))
        })
        .filter(|&index| !barred.get(index as usize).copied().unwrap_or(false))
        .filter(|&index| theatre.habitability.score(index) > 0.0)
        .map(|index| {
            let roomy = home_land(surface, index) >= settings.home_land;
            (roomy, theatre.habitability.score(index), index)
        })
        .collect();
    // those with room around them first, then the best ones, the north-westernmost on ties
    sites.sort_by(|a, b| {
        Reverse(a.0)
            .cmp(&Reverse(b.0))
            .then(b.1.total_cmp(&a.1))
            .then(a.2.cmp(&b.2))
    });
    let mut crowded = vec![false; surface.tiles_count()];
    let mut kept = Vec::with_capacity(settings.sites);
    for (_, _, site) in sites {
        if kept.len() == settings.sites {
            break;
        }
        if crowded[site as usize] {
            continue;
        }
        for (near, _) in surface.within(site, SITES_APART) {
            crowded[near as usize] = true;
        }
        kept.push(site);
    }
    kept
}

/// How fair and how good a pair of starts is: the higher, the better. On the parities of the
/// `DuelSurvey`, but with no target to stop at, so that of two fair pairs the fairer one wins; and
/// like its themes, on their sum and on the worst of them.
///
/// Oil and uranium count as they lie, since nothing evens them out later. Water and metals do not:
/// each nation gets some at home, and the poorer one more.
fn merit(
    theatre: &Theatre<'_>,
    sites: [TileIndex; 2],
    marches: [&Marches; 2],
    deposits: &[GeneratedDeposit],
    deposits_settings: &DepositsGeneratorSettings,
) -> f64 {
    let Some(continent) = theatre.continent else {
        return 0.0;
    };
    // whose a tile is: the nation that gets there first, if one does
    let side = |index: TileIndex| {
        let [a, b] = marches.map(|marches| marches.costs[index as usize]);
        (a != b && a.min(b) != UNREACHED).then_some(usize::from(b < a))
    };
    let (mut tiles, mut habitable, mut cover) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    for &index in theatre.landmasses.tiles(continent) {
        if let Some(side) = side(index) {
            tiles[side] += 1.0;
            habitable[side] += theatre.habitability.score(index);
            cover[side] += f64::from(u8::from(theatre.cover[index as usize]));
        }
    }
    let mut scarce = [0.0; 2];
    for deposit in deposits {
        if matches!(deposit.kind(), DepositKind::Oil | DepositKind::Uranium)
            && let Some(side) = side(deposit.tile())
        {
            let most = f64::from(deposits_settings.kind(deposit.kind()).richness_max.max(1));
            let away = points(marches[side].costs[deposit.tile() as usize]);
            scarce[side] +=
                f64::from(deposit.richness()) / most / (1.0 + away / HALF_WORTH_DISTANCE);
        }
    }

    let of_both = |[a, b]: [f64; 2]| {
        let evenness = evenness(a, b);
        if evenness.is_nan() { 0.0 } else { evenness }
    };
    let sites_worth = sites.map(|site| theatre.habitability.score(site));
    let room = sites.map(|site| home_land(theatre.surface, site));
    let rough = [0, 1].map(|side| cover[side] / f64::max(tiles[side], 1.0));
    let merits = [
        of_both(tiles),
        of_both(habitable),
        of_both(sites_worth),
        of_both(scarce),
        1.0 - (rough[0] - rough[1]).abs(),
        sites_worth[0].min(sites_worth[1]).min(1.0),
        room[0].min(room[1]),
    ];
    let worst = merits.iter().copied().fold(1.0, f64::min);
    merits.iter().sum::<f64>() / merits.len() as f64 + worst
}

#[cfg(test)]
mod tests {
    use super::{Scout, StartsSettings};
    use crate::{
        deposits::{DepositsGenerator, DepositsGeneratorSettings},
        duel::{DuelSettings, survey::Theatre},
        map::surface::tests::surface_from_art,
        nations::NationsGeneratorSettings,
    };

    fn settings() -> StartsSettings {
        DuelSettings::new(0, 60, 40).starts
    }

    const PLAIN: &str = "~~~~~~~~~~~~~~~~~~~~~~~~|~~..................~~~~|~~..................~~~~|\
                         ~~..................~~~~|~~..................~~~~|~~..................~~~~|\
                         ~~..................~~~~|~~~~~~~~~~~~~~~~~~~~~~~~";

    #[test]
    fn test_starts_are_towards_either_end_and_the_first_end_first() {
        let surface = surface_from_art(PLAIN);
        let theatre = Theatre::of(&surface, &NationsGeneratorSettings::new(0, 2));
        let deposits = DepositsGeneratorSettings::new(0);
        let pairs = Scout::new(&theatre, settings()).weigh(&[], &deposits, 5);
        assert!((1..=5).contains(&pairs.len()));
        let axis = theatre.axis.as_ref().unwrap();
        for [west, east] in pairs {
            let range = settings().nearest..=settings().farthest;
            assert!(range.contains(&-axis.along(west)), "{}", axis.along(west));
            assert!(range.contains(&axis.along(east)), "{}", axis.along(east));
        }
    }

    #[test]
    fn test_starts_keep_off_the_deposits() {
        let surface = surface_from_art(PLAIN);
        let theatre = Theatre::of(&surface, &NationsGeneratorSettings::new(0, 2));
        let mut scout = Scout::new(&theatre, settings());
        for seed in 0..8 {
            let deposits_settings = DepositsGeneratorSettings::new(seed);
            let natural = DepositsGenerator::from_settings(deposits_settings.clone())
                .generate_natural(&surface);
            for pair in scout.weigh(natural.deposits(), &deposits_settings, usize::MAX) {
                assert!(pair.iter().all(|&site| natural.on(site).next().is_none()));
            }
        }
    }

    #[test]
    fn test_land_without_ends_has_no_starts() {
        let around = surface_from_art("~~~~~~|......|......|~~~~~~");
        let theatre = Theatre::of(&around, &NationsGeneratorSettings::new(0, 2));
        let deposits = DepositsGeneratorSettings::new(0);
        assert!(
            Scout::new(&theatre, settings())
                .weigh(&[], &deposits, 1)
                .is_empty()
        );
    }
}

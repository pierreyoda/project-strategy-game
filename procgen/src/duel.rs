//! A map for a duel: one large continent, a nation towards either end of it, and small islands
//! around.
//!
//! Not another planet that happens to suit two nations, but a mode of its own, from the noise to the
//! deposits:
//! 1. the **land** is laid out as one continent (`Landform::LoneContinent`), with its islands;
//! 2. the **starts** are chosen as a pair, one towards each end, for what they are worth to each
//!    other rather than for how good each one is;
//! 3. the **deposits** are drawn as on any planet, a few times over;
//! 4. all of it is **surveyed** as a duel (`DuelSurvey`), and the best of a few drafts is the map.
//!
//! The drafts are what makes a duel fair on every seed and not only on most: a planet nobody has to
//! share evenly is taken as it comes, a duel is not. They all come from the one seed, so that a seed
//! still makes the same map every time.

use asterra_core::{
    game::rng::{GameRng, RngPurpose},
    hex_map::HexMap,
};
use rand::RngExt;

use self::starts::Scout;
pub use self::{
    axis::Axis,
    starts::StartsSettings,
    survey::{DuelSurvey, Judged, Theatre, Theme},
};
use crate::{
    deposits::{
        self, DepositKind, DepositsGenerator, DepositsGeneratorSettings, GeneratedDeposits,
        KindSettings,
    },
    map::{
        Landform, LoneContinent, MAX_SEED, MapGenerator, MapGeneratorEvent, MapGeneratorSeedScalar,
        MapGeneratorSettings, PlanetSurface,
    },
    nations::{GeneratedNations, NationsGenerator, NationsGeneratorSettings},
};

mod axis;
mod march;
mod starts;
mod survey;

/// How many nations fight a duel.
pub const DUELISTS: u16 = 2;

/// How many drafts a duel is the best of.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DraftsSettings {
    /// Planets drawn at most: nearly all of the time a map takes.
    pub planets: u32,
    /// Draws of the deposits on each...
    pub deposits: u32,
    /// ...and pairs of starts tried with each of those.
    pub starts: usize,
    /// A draft that scores this much ends the search.
    pub good_enough: f64,
}

/// Everything it takes to generate a duel, one seed for all of it.
#[derive(Clone, Debug)]
pub struct DuelSettings {
    pub map: MapGeneratorSettings,
    pub nations: NationsGeneratorSettings,
    pub deposits: DepositsGeneratorSettings,
    pub starts: StartsSettings,
    pub drafts: DraftsSettings,
}

impl Default for StartsSettings {
    fn default() -> Self {
        Self {
            nearest: 0.66,
            // short of the very tip, where the sea is on three sides
            farthest: 0.86,
            home_land: 0.9,
            sites: 10,
        }
    }
}

impl Default for DraftsSettings {
    /// What is left to gain past this is little for the time it takes: over 48 seeds, one planet
    /// scores 94% on average, two 95%, four 96%, and six 97%, the worst of them 93%.
    fn default() -> Self {
        Self {
            planets: 6,
            deposits: 6,
            starts: 4,
            good_enough: 0.975,
        }
    }
}

impl DuelSettings {
    /// The map's, the starts' and the deposits' settings were tuned together against the
    /// `DuelSurvey`, on one planet a seed at 60 x 40: an evolution strategy (a separable CMA-ES) over 28
    /// of them, checked on seeds it never saw. There a planet of the default settings scores 20%, and
    /// is a duel on no seed at all; a single draft of these scores 88%, against 79% before the
    /// tuning; and the best of the drafts 97%, no seed under 92% of 400, every one a duel. The
    /// settings hold at 40 x 26 (92%) and at 80 x 52 (98%), which they were not tuned for.
    pub fn new(seed: MapGeneratorSeedScalar, columns: i16, rows: i16) -> Self {
        let deposits = DepositsGeneratorSettings::new(u64::from(seed));
        // more fields, each a smaller one: a big one falls to whoever it is nearer to
        let oil = KindSettings {
            cluster_max: 3,
            seed_spacing: 11,
            ..*deposits.kind(DepositKind::Oil)
        };
        Self {
            map: MapGeneratorSettings::new(seed, columns, rows)
                .with_landform(Landform::LoneContinent(LoneContinent::default()))
                // smaller features than a planet's: the ranges and the bays of one continent, where
                // the planet's draws the continents themselves
                .with_continent_frequency(2.33)
                .with_mountains_amount(0.85)
                .with_terrain_offset(0.52)
                .with_lowland_flattening(0.15)
                // a coast that wanders more than a planet's: there is but the one
                .with_coast_smoothing(0.77, 4)
                .with_isthmus_cut(3)
                .with_continent_fill(0.65)
                .with_bay_depth_lift(0.72)
                .with_coast_roughness(0.33),
            nations: NationsGeneratorSettings::new(u64::from(seed), DUELISTS),
            deposits: deposits.with_kind(DepositKind::Oil, oil),
            starts: StartsSettings::default(),
            drafts: DraftsSettings::default(),
        }
    }

    /// Share of the map that the seas should cover, from 0.0 to 1.0: see `MapGeneratorSettings`.
    pub fn with_ocean_coverage(self, ocean_coverage: f64) -> Self {
        Self {
            map: self.map.with_ocean_coverage(ocean_coverage),
            ..self
        }
    }

    /// The same settings, for another seed.
    pub fn with_seed(self, seed: MapGeneratorSeedScalar) -> Self {
        Self {
            map: self.map.with_seed(seed),
            nations: self.nations.with_seed(u64::from(seed)),
            deposits: self.deposits.with_seed(u64::from(seed)),
            ..self
        }
    }
}

/// Two nations on a planet, and what it is worth as a duel.
#[derive(Clone, Debug)]
pub struct Settlement {
    pub nations: GeneratedNations,
    pub deposits: GeneratedDeposits,
    pub survey: DuelSurvey,
}

/// A map for a duel.
pub struct Duel {
    pub map: HexMap,
    pub surface: PlanetSurface,
    /// The settings of the draft it is, its seed included: those to classify its terrain with.
    pub settings: MapGeneratorSettings,
    pub settlement: Settlement,
    /// Planets drawn before it was settled for.
    pub drafts: u32,
}

/// Generate a duel, reporting its progress to `on_event` along the way: from 0% to 100% over every
/// planet it may draw, so that a search cut short jumps to its end.
pub fn generate(settings: &DuelSettings, mut on_event: impl FnMut(MapGeneratorEvent)) -> Duel {
    let planets = settings.drafts.planets.max(1);
    let mut best: Option<Duel> = None;
    let mut progress = None;
    let mut report = |percentage: u8| {
        if progress.is_none_or(|last| percentage > last) {
            progress = Some(percentage);
            on_event(MapGeneratorEvent::Progress(percentage));
        }
    };
    for draft in 0..planets {
        let map_settings = settings
            .map
            .clone()
            .with_seed(draft_seed(settings.map.get_seed(), draft));
        let map = MapGenerator::from_settings(map_settings.clone()).generate(|event| {
            let MapGeneratorEvent::Progress(percentage) = event;
            report(((draft * 100 + u32::from(percentage)) / planets) as u8);
        });
        let surface = PlanetSurface::classify(&map, &map_settings);
        let settlement = settle(&surface, settings);
        let better = best
            .as_ref()
            .is_none_or(|best| settlement.survey.rank() > best.settlement.survey.rank());
        if better {
            best = Some(Duel {
                map,
                surface,
                settings: map_settings,
                settlement,
                drafts: 0,
            });
        }
        if let Some(best) = &mut best {
            best.drafts = draft + 1;
            let survey = &best.settlement.survey;
            if survey.is_a_duel() && survey.score() >= settings.drafts.good_enough {
                break;
            }
        }
    }
    report(100);
    best.expect("one planet drawn at least")
}

/// Settle a planet as a duel: the best of the draws its settings ask for. Meant for a planet laid
/// out as one continent; any other gets its two nations all the same, and the survey it deserves.
pub fn settle(surface: &PlanetSurface, settings: &DuelSettings) -> Settlement {
    let theatre = Theatre::of(surface, &settings.nations);
    // which nation gets which end: the player is no more often in the west than in the east
    let swapped = GameRng::new(settings.nations.get_seed(), RngPurpose::WorldGeneration).random();
    let mut scout = Scout::new(&theatre, settings.starts);
    let mut best: Option<Settlement> = None;
    for draft in 0..settings.drafts.deposits.max(1) {
        let seed = settings.deposits.get_seed();
        let deposits_settings = settings
            .deposits
            .clone()
            .with_seed(seed.wrapping_add(u64::from(draft) * DRAFT_STEP));
        let generator = DepositsGenerator::from_settings(deposits_settings.clone());
        let natural = generator.lay_naturally(surface, &theatre.geology);
        let starts = settings.drafts.starts.max(1);
        for mut pair in scout.weigh(natural.deposits(), &deposits_settings, starts) {
            if swapped {
                pair.reverse();
            }
            let nations = NationsGenerator::from_settings(settings.nations.clone()).generate_on(
                surface,
                &theatre.forests,
                &theatre.habitability,
                &pair,
            );
            let deposits =
                generator.settle_on(surface, &theatre.geology, natural.clone(), &nations);
            let survey = DuelSurvey::of(&theatre, &nations, &deposits, &deposits_settings);
            if best
                .as_ref()
                .is_none_or(|best| survey.rank() > best.survey.rank())
            {
                best = Some(Settlement {
                    nations,
                    deposits,
                    survey,
                });
            }
        }
    }
    best.unwrap_or_else(|| {
        // no two ends to start from: wherever there is room
        let (nations, deposits) = deposits::settle(surface, &settings.nations, &settings.deposits);
        let survey = DuelSurvey::of(&theatre, &nations, &deposits, &settings.deposits);
        Settlement {
            nations,
            deposits,
            survey,
        }
    })
}

/// What a draft's seed is off the one before it: odd and far from zero, so that the drafts of two
/// seeds side by side are not each other's.
const DRAFT_STEP: u64 = 0x9E37_79B1;

/// The seed of one of a duel's drafts, the first being the duel's own.
fn draft_seed(seed: MapGeneratorSeedScalar, draft: u32) -> MapGeneratorSeedScalar {
    let seeds = u64::from(MAX_SEED) + 1;
    ((u64::from(seed) + u64::from(draft) * DRAFT_STEP) % seeds) as MapGeneratorSeedScalar
}

#[cfg(test)]
mod tests {
    use super::{DUELISTS, Duel, DuelSettings, draft_seed, generate};
    use crate::{
        map::{Landmasses, MAX_SEED, MapGeneratorEvent, renderers::text::TextRenderer},
        survey::tests::{survey_seeds, tabulate},
    };

    fn duel(seed: u32, columns: i16, rows: i16) -> Duel {
        generate(&DuelSettings::new(seed, columns, rows), |_| {})
    }

    #[test]
    fn test_a_duel_is_one_continent_with_a_nation_towards_either_end() {
        let duel = duel(3, 60, 40);
        println!(
            "{}\n{}",
            TextRenderer::from_env().render_nations(&duel.settlement.nations, &duel.surface),
            duel.settlement.survey
        );
        let nations = duel.settlement.nations.nations();
        assert_eq!(nations.len(), usize::from(DUELISTS));
        assert_eq!(nations[0].landmass(), nations[1].landmass());
        let landmasses = Landmasses::find(&duel.surface);
        let home = nations[0].landmass();
        for id in landmasses.ids().filter(|&id| id != home) {
            let share = landmasses.area(id) as f64 / landmasses.area(home) as f64;
            assert!(share < 0.05, "an island of {share} of the continent");
        }
        assert!(landmasses.len() > 4, "islands around it");
    }

    /// The promise of the mode: whatever the seed, one continent, a nation at either end of it, and
    /// both with what they need at home.
    #[test]
    fn test_every_seed_makes_a_duel() {
        let seeds = &survey_seeds()[..12];
        std::thread::scope(|scope| {
            for seeds in seeds.chunks(3) {
                scope.spawn(move || {
                    for &seed in seeds {
                        // the promise holds from the first drafts: the others are there to make it
                        // a better one
                        let mut settings = DuelSettings::new(seed, 60, 40);
                        settings.drafts.planets = 2;
                        let survey = generate(&settings, |_| {}).settlement.survey;
                        assert!(survey.is_a_duel(), "seed {seed}\n{survey}");
                        assert!(survey.score() > 0.8, "seed {seed}\n{survey}");
                    }
                });
            }
        });
    }

    #[test]
    fn test_a_seed_makes_the_same_duel_every_time() {
        let [first, again] = [duel(42, 40, 26), duel(42, 40, 26)];
        assert_eq!(first.surface.terrain(), again.surface.terrain());
        assert_eq!(
            first.settlement.nations.nations(),
            again.settlement.nations.nations()
        );
        assert_eq!(
            first.settlement.deposits.deposits(),
            again.settlement.deposits.deposits()
        );
    }

    #[test]
    fn test_the_first_nation_is_not_always_at_the_same_end() {
        let west = |seed: u32| {
            let mut settings = DuelSettings::new(seed, 40, 26);
            settings.drafts.planets = 1;
            let duel = generate(&settings, |_| {});
            let [first, second] = [0, 1].map(|index| {
                let capital = duel.settlement.nations.nations()[index].capital();
                duel.surface.index(capital).unwrap() % 40
            });
            first < second
        };
        let wests = (0..8).filter(|&seed| west(seed)).count();
        assert!((1..8).contains(&wests), "{wests} of 8");
    }

    #[test]
    fn test_progress_only_goes_up_and_ends_at_the_end() {
        let mut progress = Vec::new();
        generate(&DuelSettings::new(7, 24, 16), |event| {
            let MapGeneratorEvent::Progress(percentage) = event;
            progress.push(percentage);
        });
        assert_eq!((progress[0], progress.last()), (0, Some(&100)));
        assert!(progress.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn test_a_map_too_small_for_a_duel_is_still_a_map() {
        for (columns, rows) in [(1, 1), (2, 3), (6, 4), (9, 14), (16, 10)] {
            let duel = duel(5, columns, rows);
            assert_eq!(duel.surface.tiles_count(), columns as usize * rows as usize);
            assert!(duel.settlement.nations.nations().len() <= usize::from(DUELISTS));
        }
    }

    #[test]
    fn test_a_draft_seed_is_always_a_seed() {
        assert_eq!(draft_seed(7, 0), 7);
        assert_eq!(draft_seed(MAX_SEED, 0), MAX_SEED);
        for draft in 1..9 {
            assert!(draft_seed(MAX_SEED, draft) <= MAX_SEED);
            assert_ne!(draft_seed(7, draft), draft_seed(7, draft - 1));
        }
    }

    /// The duel's criteria over the survey's seeds: `cargo test -p asterra_procgen view_duels
    /// --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints the survey of many duels"]
    fn view_duels() {
        for (columns, rows) in [(60, 40), (80, 52)] {
            let surveys: Vec<_> = survey_seeds()
                .into_iter()
                .map(|seed| duel(seed, columns, rows).settlement.survey)
                .collect();
            println!("{columns} x {rows}");
            let criteria: Vec<_> = surveys.iter().map(|survey| survey.criteria()).collect();
            println!("{}", tabulate(&criteria));
            let scores = surveys.iter().map(|survey| survey.score());
            println!(
                "duel score {:.1}%",
                scores.sum::<f64>() * 100.0 / surveys.len() as f64
            );
        }
    }
}

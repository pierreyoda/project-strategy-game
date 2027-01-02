//! A clock that rings once, after so many turns on average.
//!
//! Every turn moves it on by the share of the wait that turn is worth: a twentieth when it is to take about 20, a
//! tenth when about 10, and nothing while it is paused. What is to come may so come sooner or later as things
//! change, and nothing of the wait so far is lost.
//!
//! It rings at a point drawn as it is set, which comes to 1 on average: **the longer it has not rung, the likelier
//! it is to**. Kept at 20 turns, it takes from 7 to 34 of them 8 times out of 10, where the same odds every turn
//! would make that 3 to 47, and ring on the first turn one time in 20.
//!
//! It knows nothing of events: whatever is to happen in a while can go by one.

use rand::RngExt;

use crate::{
    game::{GameTurnScalar, rng::GameRng},
    simulation::effects::Figure,
};

/// What a whole wait comes to, on a clock.
const WHOLE: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    /// How far it is, `WHOLE` being the average.
    progress: u32,
    rings_at: u32,
    rang: Option<GameTurnScalar>,
}

impl Clock {
    /// One that starts now, and rings at a point drawn from `rng`.
    pub fn set(rng: &mut GameRng) -> Self {
        Self {
            progress: 0,
            rings_at: RINGING_POINTS[rng.random_range(0..RINGING_POINTS.len() as u32) as usize],
            rang: None,
        }
    }

    /// Have `turn` go by, when it is to take about `mean` turns in all: none at all, and it rings at once.
    ///
    /// It rings on the turn nearest to its point, and not on the one after it, for the average to be `mean`.
    pub fn advance(&mut self, mean: Figure, turn: GameTurnScalar) {
        if self.rang.is_some() {
            return;
        }
        let whole = 100 * u64::from(WHOLE);
        let step = whole.checked_div(mean.hundredths()).unwrap_or(u64::MAX);
        let step = u32::try_from(step).unwrap_or(u32::MAX);
        self.progress = self.progress.saturating_add(step);
        if self.progress.saturating_add(step / 2) >= self.rings_at {
            self.rang = Some(turn);
        }
    }

    /// The turn it rang on, if it has.
    pub fn rang(&self) -> Option<GameTurnScalar> {
        self.rang
    }
}

/// Where clocks ring: the points a 256th of them each get to, in `WHOLE`s, for chances that grow as the wait does.
/// The share of clocks still to ring after a wait of `x` is exp(-pi x^2 / 4).
///
/// Written down rather than worked out, for every build to read the same: what a logarithm comes to is not the same
/// everywhere. **They must never change**, or the games played before would not replay.
#[rustfmt::skip]
const RINGING_POINTS: [u32; 256] = [
    49_905, 86_523, 111_810, 132_426, 150_306, 166_335, 181_005, 194_625,
    207_402, 219_484, 230_979, 241_973, 252_531, 262_706, 272_541, 282_072,
    291_328, 300_337, 309_120, 317_695, 326_080, 334_288, 342_334, 350_229,
    357_982, 365_603, 373_101, 380_483, 387_756, 394_926, 401_999, 408_981,
    415_875, 422_688, 429_422, 436_082, 442_671, 449_193, 455_651, 462_048,
    468_387, 474_670, 480_900, 487_078, 493_208, 499_291, 505_329, 511_325,
    517_279, 523_194, 529_070, 534_911, 540_717, 546_489, 552_228, 557_937,
    563_616, 569_267, 574_890, 580_487, 586_059, 591_606, 597_130, 602_631,
    608_112, 613_571, 619_010, 624_431, 629_834, 635_219, 640_587, 645_939,
    651_276, 656_599, 661_908, 667_203, 672_486, 677_756, 683_016, 688_264,
    693_502, 698_731, 703_951, 709_161, 714_364, 719_560, 724_748, 729_930,
    735_106, 740_276, 745_441, 750_602, 755_759, 760_911, 766_061, 771_208,
    776_353, 781_496, 786_638, 791_778, 796_918, 802_058, 807_199, 812_340,
    817_482, 822_626, 827_772, 832_920, 838_071, 843_225, 848_383, 853_546,
    858_712, 863_884, 869_061, 874_243, 879_432, 884_627, 889_829, 895_039,
    900_257, 905_482, 910_717, 915_960, 921_213, 926_476, 931_750, 937_034,
    942_330, 947_637, 952_957, 958_289, 963_634, 968_993, 974_366, 979_754,
    985_157, 990_575, 996_009, 1_001_460, 1_006_928, 1_012_414, 1_017_918, 1_023_440,
    1_028_982, 1_034_544, 1_040_126, 1_045_729, 1_051_354, 1_057_001, 1_062_670, 1_068_364,
    1_074_081, 1_079_823, 1_085_591, 1_091_385, 1_097_205, 1_103_054, 1_108_930, 1_114_836,
    1_120_772, 1_126_738, 1_132_736, 1_138_767, 1_144_830, 1_150_928, 1_157_061, 1_163_230,
    1_169_436, 1_175_679, 1_181_962, 1_188_285, 1_194_650, 1_201_056, 1_207_506, 1_214_001,
    1_220_542, 1_227_130, 1_233_767, 1_240_454, 1_247_192, 1_253_983, 1_260_828, 1_267_730,
    1_274_689, 1_281_708, 1_288_788, 1_295_931, 1_303_139, 1_310_414, 1_317_758, 1_325_174,
    1_332_663, 1_340_228, 1_347_872, 1_355_597, 1_363_405, 1_371_301, 1_379_286, 1_387_365,
    1_395_539, 1_403_813, 1_412_191, 1_420_676, 1_429_272, 1_437_984, 1_446_816, 1_455_773,
    1_464_860, 1_474_083, 1_483_447, 1_492_959, 1_502_624, 1_512_450, 1_522_445, 1_532_616,
    1_542_971, 1_553_520, 1_564_273, 1_575_241, 1_586_434, 1_597_865, 1_609_547, 1_621_495,
    1_633_726, 1_646_255, 1_659_103, 1_672_291, 1_685_840, 1_699_778, 1_714_131, 1_728_933,
    1_744_218, 1_760_026, 1_776_402, 1_793_399, 1_811_074, 1_829_495, 1_848_740, 1_868_903,
    1_890_090, 1_912_433, 1_936_087, 1_961_242, 1_988_138, 2_017_072, 2_048_433, 2_082_731,
    2_120_663, 2_163_217, 2_211_859, 2_268_910, 2_338_397, 2_428_319, 2_558_803, 2_819_041,
];

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use crate::{
        game::rng::{GameRng, RngPurpose},
        simulation::effects::Figure,
    };

    use super::{Clock, RINGING_POINTS, WHOLE};

    fn rng(seed: u64) -> GameRng {
        GameRng::new(seed, RngPurpose::Economy)
    }

    /// How many turns each of 100,000 clocks takes, at a pace told turn by turn: `None` while it is paused. The
    /// shortest wait first.
    fn waits(pace: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
        let mut rng = rng(7);
        let mut waits: Vec<u32> = (0..100_000)
            .map(|_| {
                let mut clock = Clock::set(&mut rng);
                (1..)
                    .find(|&turn| {
                        if let Some(mean) = pace(turn) {
                            clock.advance(Figure::whole(mean), turn);
                        }
                        clock.rang().is_some()
                    })
                    .unwrap()
            })
            .collect();
        waits.sort_unstable();
        waits
    }

    fn average(waits: &[u32]) -> f64 {
        f64::from(waits.iter().sum::<u32>()) / waits.len() as f64
    }

    #[test]
    fn test_the_points_are_those_of_a_chance_that_grows() {
        let count = RINGING_POINTS.len() as f64;
        let exact = |place: usize| (-4.0 * (1.0 - (place as f64 + 0.5) / count).ln() / PI).sqrt();
        let mean: f64 = (0..RINGING_POINTS.len()).map(exact).sum::<f64>() / count;
        for (place, &point) in RINGING_POINTS.iter().enumerate() {
            let expected = exact(place) / mean * f64::from(WHOLE);
            assert!((f64::from(point) - expected).abs() < 1.0, "point {place}");
        }
        let total: u64 = RINGING_POINTS.iter().copied().map(u64::from).sum();
        assert!(total.abs_diff(256 * u64::from(WHOLE)) < 256, "1 on average");
    }

    #[test]
    fn test_a_clock_takes_its_time_on_average_and_seldom_far_from_it() {
        for mean in [5, 20, 60] {
            let waits = waits(|_| Some(mean));
            let average = average(&waits);
            assert!(
                (average - f64::from(mean)).abs() < f64::from(mean) / 50.0,
                "{average} turns and not {mean}"
            );
        }
        let waits = waits(|_| Some(20));
        assert_eq!([waits[10_000], waits[90_000]], [7, 34], "8 times out of 10");
        let soon = waits.iter().filter(|&&turns| turns <= 3).count();
        assert!(soon < 3_000, "{soon} within 3 turns");
    }

    #[test]
    fn test_a_clock_speeds_up_slows_down_and_waits_while_it_is_paused() {
        let steady = average(&waits(|_| Some(20)));
        let sooner = average(&waits(|turn| Some(if turn <= 5 { 20 } else { 5 })));
        let later = average(&waits(|turn| Some(if turn <= 5 { 20 } else { 60 })));
        assert!(sooner < steady && steady < later);
        // stopped from turn 4 to 13: whoever was not done by then takes 10 turns more, and none rings meanwhile
        let paused = waits(|turn| (!(4..=13).contains(&turn)).then_some(20));
        assert!(!paused.iter().any(|turns| (4..=13).contains(turns)));
        let unpaused = waits(|_| Some(20));
        let moved: Vec<u32> = unpaused
            .iter()
            .map(|&turns| if turns > 3 { turns + 10 } else { turns })
            .collect();
        assert_eq!(paused, moved);
    }

    #[test]
    fn test_a_clock_that_rang_stays_so_from_that_turn() {
        let mut clock = Clock::set(&mut rng(1));
        clock.advance(Figure::default(), 4);
        assert_eq!(clock.rang(), Some(4), "no time at all");
        clock.advance(Figure::whole(1), 5);
        assert_eq!(clock.rang(), Some(4));
    }

    #[test]
    fn test_a_seed_sets_the_same_clocks() {
        let set = |seed| {
            let mut rng = rng(seed);
            (0..8).map(|_| Clock::set(&mut rng)).collect::<Vec<Clock>>()
        };
        assert_eq!(set(3), set(3));
        assert_ne!(set(3), set(4));
    }
}

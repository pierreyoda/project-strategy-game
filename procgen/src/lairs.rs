//! Where the lairs of raiders stand as a game starts: one of each side by every nation's capital, and one halfway
//! between two nations.
//!
//! They are as far from every capital, to march there rather than as the crow flies: a duel has to stay one. They are
//! drawn apart from everything else, once it is all in place, so that a seed makes the same map with and without them.

use asterra_core::{
    game::{
        rng::{GameRng, RngPurpose},
        state::TileIndex,
    },
    simulation::{
        ids::{NationId, SimulationID},
        movement::POINT,
        raiders::{RaiderRules, Reach},
    },
};
use rand::seq::{IndexedRandom, SliceRandom};

use crate::{
    deposits::GeneratedDeposits,
    forests::Forests,
    map::{PlanetSurface, TerrainKind},
    march::{Ground, Marches, UNREACHED},
    nations::GeneratedNations,
};

/// A lair, as generated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedLair {
    /// The definition of its side.
    pub side: SimulationID,
    pub level: u8,
    pub tile: TileIndex,
    /// The nation it is by, or the two it is between.
    pub by: Vec<NationId>,
}

/// How much farther than the others' one nation's lair may be, either way, in half movement points: as little as the
/// roughness of the ground lets it be.
const LEEWAY: u32 = POINT as u32 / 2;

/// The lairs a game starts with, those between nations first. A nation goes without one where there is no place for
/// it: on an island too small, or in a crowd.
pub fn place(
    surface: &PlanetSurface,
    forests: &Forests,
    nations: &GeneratedNations,
    deposits: &GeneratedDeposits,
    rules: &RaiderRules,
    seed: u64,
) -> Vec<GeneratedLair> {
    let mut surveyor = Surveyor::of(surface, forests, nations, deposits, rules, seed);
    for (side, level) in &rules.sides {
        if let Some(midway) = level.midway {
            surveyor.place_midway(side, midway);
        }
    }
    let near = rules.sides.iter();
    let mut near: Vec<(&SimulationID, Reach)> = near
        .filter_map(|(side, rules)| Some((side, rules.near?)))
        .collect();
    // those that are the nearest have the least room
    near.sort_by_key(|&(_, reach)| reach.farthest);
    for (side, reach) in near {
        surveyor.place_near(side, reach);
    }
    surveyor.lairs
}

/// A tile a lair could stand on, by a nation.
#[derive(Clone, Copy)]
struct Site {
    tile: TileIndex,
    /// What marching there from the capital costs, in half points.
    cost: u32,
    /// Whether there is a deposit next to it, for who clears it.
    is_rich: bool,
}

struct Surveyor<'a> {
    surface: &'a PlanetSurface,
    nations: &'a GeneratedNations,
    rules: &'a RaiderRules,
    /// The capitals, and the marches out of each, in the order of the nations.
    capitals: Vec<TileIndex>,
    marches: Vec<Marches>,
    /// The tiles a lair can stand on, those before it aside.
    open: Vec<bool>,
    rich: Vec<bool>,
    rng: GameRng,
    lairs: Vec<GeneratedLair>,
}

impl<'a> Surveyor<'a> {
    fn of(
        surface: &'a PlanetSurface,
        forests: &Forests,
        nations: &'a GeneratedNations,
        deposits: &GeneratedDeposits,
        rules: &'a RaiderRules,
        seed: u64,
    ) -> Self {
        let ground = Ground::of(surface, forests);
        let starts = nations.nations().iter();
        let capitals: Vec<TileIndex> = starts
            .filter_map(|nation| surface.index(nation.capital()))
            .collect();
        let marches = capitals
            .iter()
            .map(|&capital| ground.marches(capital, |_| false))
            .collect();
        let tiles = surface.tiles_count();
        let mut open: Vec<bool> = (0..tiles as TileIndex)
            .map(|tile| surface.is_land(tile) && surface.terrain_at(tile) != TerrainKind::Mountains)
            .collect();
        let mut rich = vec![false; tiles];
        for deposit in deposits.deposits() {
            open[deposit.tile() as usize] = false;
            for tile in surface.neighbors(deposit.tile()) {
                rich[tile as usize] = true;
            }
        }
        for nation in nations.nations() {
            for &tile in nation.territory() {
                open[tile as usize] = false;
            }
        }
        for &capital in &capitals {
            // as many tiles as they keep away from it, that one left out
            for (tile, _) in surface.within(capital, rules.clear_of.saturating_sub(1)) {
                open[tile as usize] = false;
            }
        }
        Self {
            surface,
            nations,
            rules,
            capitals,
            marches,
            open,
            rich,
            rng: GameRng::new(seed, RngPurpose::LairPlacement),
            lairs: Vec::new(),
        }
    }

    /// Put a lair of a side's by every nation, as far from its capital for all of them.
    fn place_near(&mut self, side: &SimulationID, reach: Reach) {
        let sites: Vec<Vec<Site>> = (0..self.capitals.len())
            .map(|nation| self.sites_by(nation, reach))
            .collect();
        let point = u32::from(POINT);
        let mut aims: Vec<u32> = (reach.nearest * point..=reach.farthest * point).collect();
        aims.shuffle(&mut self.rng);
        // the distance most nations have a site at, and then a rich one
        let served = |aim: u32, rich: bool| {
            let served = sites.iter().filter(|sites| {
                let mut sites = sites.iter();
                sites.any(|site| site.cost.abs_diff(aim) <= LEEWAY && (site.is_rich || !rich))
            });
            served.count()
        };
        let Some(aim) = aims
            .into_iter()
            .max_by_key(|&aim| (served(aim, false), served(aim, true)))
        else {
            return;
        };
        for nation in 0..sites.len() {
            // those of the nations before may have taken its place
            let sites = self.sites_by(nation, reach);
            let Some(nearest) = sites.iter().map(|site| site.cost.abs_diff(aim)).min() else {
                continue;
            };
            let sites = sites.into_iter();
            let sites = sites.filter(|site| site.cost.abs_diff(aim) <= nearest.max(LEEWAY));
            self.put(side, 1, sites.collect(), &[nation]);
        }
    }

    /// The sites there are by a nation, and by no other: the way there from its capital is the shortest by a third.
    fn sites_by(&self, nation: usize, reach: Reach) -> Vec<Site> {
        let point = u32::from(POINT);
        let within = reach.nearest * point..=reach.farthest * point;
        let sites = (0..self.open.len() as TileIndex).filter(|&tile| self.open[tile as usize]);
        sites
            .filter_map(|tile| {
                let cost = self.marches[nation].costs[tile as usize];
                if !within.contains(&cost) {
                    return None;
                }
                let mut others = (0..self.capitals.len()).filter(|&other| other != nation);
                let is_its_own = others.all(|other| {
                    let farther = self.marches[other].costs[tile as usize];
                    (farther == UNREACHED || farther >= cost + cost / 2)
                        && self.steps(other, tile) > self.steps(nation, tile)
                });
                is_its_own.then(|| self.site(tile, cost))
            })
            .collect()
    }

    /// Put a lair of a side's halfway between two nations, for every two that are neighbors: the nearest two to each
    /// other first, each nation being between two but once.
    fn place_midway(&mut self, side: &SimulationID, level: u8) {
        let count = self.capitals.len();
        let way = |a: usize, b: usize| self.marches[a].costs[self.capitals[b] as usize];
        let pairs = (0..count).flat_map(|a| (a + 1..count).map(move |b| (a, b)));
        let mut pairs: Vec<(u32, usize, usize)> = pairs
            .map(|(a, b)| (way(a, b), a, b))
            .filter(|&(way, ..)| way != UNREACHED)
            .collect();
        pairs.sort_unstable();
        let mut taken = vec![false; count];
        for (way, a, b) in pairs {
            if taken[a] || taken[b] {
                continue;
            }
            let sites = self.sites_between(a, b, way);
            if self.put(side, level, sites, &[a, b]) {
                taken[a] = true;
                taken[b] = true;
            }
        }
    }

    /// The sites there are halfway between two nations, whose capitals are `way` apart: no farther from one than from
    /// the other, no detour by more than a quarter, and no nearer to anyone else.
    fn sites_between(&self, a: usize, b: usize, way: u32) -> Vec<Site> {
        let sites = (0..self.open.len() as TileIndex).filter(|&tile| self.open[tile as usize]);
        sites
            .filter_map(|tile| {
                let cost = |nation: usize| self.marches[nation].costs[tile as usize];
                let (from_a, from_b) = (cost(a), cost(b));
                let is_between = from_a != UNREACHED
                    && from_b != UNREACHED
                    && from_a.abs_diff(from_b) <= u32::from(POINT)
                    && from_a + from_b <= way + way / 4;
                let mut others = (0..self.capitals.len()).filter(|&it| it != a && it != b);
                let is_theirs = is_between && others.all(|other| cost(other) >= from_a.min(from_b));
                is_theirs.then(|| self.site(tile, from_a))
            })
            .collect()
    }

    fn site(&self, tile: TileIndex, cost: u32) -> Site {
        Site {
            tile,
            cost,
            is_rich: self.rich[tile as usize],
        }
    }

    /// How many tiles there are between a nation's capital and a tile.
    fn steps(&self, nation: usize, tile: TileIndex) -> u32 {
        self.distance(self.capitals[nation], tile)
    }

    fn distance(&self, a: TileIndex, b: TileIndex) -> u32 {
        let (a, b) = (self.surface.coords(a), self.surface.coords(b));
        self.surface.shape().distance(a, b)
    }

    /// Put a lair on one of these sites, a rich one if there is. Whether there was any.
    fn put(&mut self, side: &SimulationID, level: u8, mut sites: Vec<Site>, by: &[usize]) -> bool {
        if sites.iter().any(|site| site.is_rich) {
            sites.retain(|site| site.is_rich);
        }
        let Some(&site) = sites.choose(&mut self.rng) else {
            return false;
        };
        for tile in 0..self.open.len() as TileIndex {
            if self.distance(site.tile, tile) < self.rules.apart {
                self.open[tile as usize] = false;
            }
        }
        let nations = self.nations.nations();
        self.lairs.push(GeneratedLair {
            side: side.clone(),
            level,
            tile: site.tile,
            by: by.iter().map(|&nation| nations[nation].id()).collect(),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, thread};

    use asterra_core::simulation::{
        ids::SimulationID,
        raiders::{RaiderRules, Reach, Side},
    };

    use super::{GeneratedLair, place};
    use crate::{
        deposits::{DepositsGeneratorSettings, GeneratedDeposits, settle},
        duel::{self, DuelSettings},
        forests::Forests,
        map::{
            MapGenerator, MapGeneratorSettings, PlanetSurface, TerrainKind,
            surface::tests::surface_from_art,
        },
        march::{Ground, points},
        nations::{GeneratedNations, NationsGeneratorSettings},
        survey::tests::survey_seeds,
    };

    /// Those of the default scenario, as far as where they start goes.
    fn rules() -> RaiderRules {
        let side = |nearest, farthest, midway| Side {
            lair: SimulationID::new_abstract_id("lair"),
            levels: Vec::new(),
            units: Default::default(),
            returns: None,
            near: Some(Reach { nearest, farthest }),
            midway,
        };
        let sides = [
            ("aliens", side(10, 16, Some(2))),
            ("bandits", side(6, 10, None)),
        ];
        RaiderRules {
            sides: sides
                .map(|(id, side)| (SimulationID::new_abstract_id(id), side))
                .into(),
            clear_of: 6,
            apart: 5,
            ..RaiderRules::default()
        }
    }

    struct Planet {
        surface: PlanetSurface,
        nations: GeneratedNations,
        deposits: GeneratedDeposits,
    }

    impl Planet {
        fn duel(seed: u32) -> Self {
            let duel = duel::generate(&DuelSettings::new(seed, 46, 32), |_| {});
            Self {
                surface: duel.surface,
                nations: duel.settlement.nations,
                deposits: duel.settlement.deposits,
            }
        }

        fn shared(seed: u32, nations: u16) -> Self {
            let settings = MapGeneratorSettings::new(seed, 80, 52);
            let map = MapGenerator::from_settings(settings.clone()).generate(|_| {});
            let surface = PlanetSurface::classify(&map, &settings);
            let nations = NationsGeneratorSettings::new(u64::from(seed), nations);
            let deposits = DepositsGeneratorSettings::new(u64::from(seed));
            let (nations, deposits) = settle(&surface, &nations, &deposits);
            Self {
                surface,
                nations,
                deposits,
            }
        }

        fn lairs(&self, rules: &RaiderRules, seed: u64) -> Vec<GeneratedLair> {
            let forests = Forests::grow(&self.surface);
            place(
                &self.surface,
                &forests,
                &self.nations,
                &self.deposits,
                rules,
                seed,
            )
        }

        /// What marching to a lair costs, in movement points, from each of the capitals it is by.
        fn away(&self, lair: &GeneratedLair) -> Vec<f64> {
            let forests = Forests::grow(&self.surface);
            let ground = Ground::of(&self.surface, &forests);
            let by = self.nations.nations().iter();
            by.filter(|nation| lair.by.contains(&nation.id()))
                .map(|nation| {
                    let capital = self.surface.index(nation.capital()).unwrap();
                    points(ground.marches(capital, |_| false).costs[lair.tile as usize])
                })
                .collect()
        }

        /// That each lair stands where one may.
        fn check(&self, lairs: &[GeneratedLair], rules: &RaiderRules, seed: u32) {
            let shape = self.surface.shape();
            let at = |lair: &GeneratedLair| self.surface.coords(lair.tile);
            for (index, lair) in lairs.iter().enumerate() {
                let ground = self.surface.terrain_at(lair.tile);
                assert!(self.surface.is_land(lair.tile) && ground != TerrainKind::Mountains);
                assert!(self.deposits.on(lair.tile).next().is_none(), "seed {seed}");
                assert_eq!(self.nations.owner_of(lair.tile), None, "seed {seed}");
                for nation in self.nations.nations() {
                    let steps = shape.distance(nation.capital(), at(lair));
                    assert!(steps >= rules.clear_of, "seed {seed}: {steps} tiles");
                }
                for other in &lairs[..index] {
                    let steps = shape.distance(at(other), at(lair));
                    assert!(steps >= rules.apart, "seed {seed}: {steps} tiles");
                }
            }
        }
    }

    fn over_seeds(seeds: &[u32], check: impl Fn(u32) + Sync) {
        let check = &check;
        thread::scope(|scope| {
            for seeds in seeds.chunks(seeds.len().div_ceil(6)) {
                scope.spawn(move || seeds.iter().for_each(|&seed| check(seed)));
            }
        });
    }

    #[test]
    fn test_both_sides_of_a_duel_have_lairs_as_far_away() {
        over_seeds(&survey_seeds()[..12], |seed| {
            let planet = Planet::duel(seed);
            let rules = rules();
            let lairs = planet.lairs(&rules, u64::from(seed));
            planet.check(&lairs, &rules, seed);
            let [midway, first, second, third, fourth] = &lairs[..] else {
                panic!("seed {seed}: {lairs:?}");
            };
            assert_eq!((midway.side.name(), midway.level), ("aliens", 2));
            let [west, east] = planet.away(midway)[..] else {
                panic!("between the two");
            };
            assert!((west - east).abs() <= 1.0, "seed {seed}: {west} and {east}");
            for (pair, side, reach) in [
                ([first, second], "bandits", 6.0..=10.0),
                ([third, fourth], "aliens", 10.0..=16.0),
            ] {
                let away = pair.map(|lair| {
                    assert_eq!((lair.side.name(), lair.level), (side, 1));
                    planet.away(lair)[0]
                });
                assert!(away.iter().all(|away| reach.contains(away)), "{away:?}");
                let gap = (away[0] - away[1]).abs();
                assert!(gap <= 1.0, "seed {seed}: {side} {away:?}");
                assert_ne!(pair[0].by, pair[1].by);
            }
        });
    }

    #[test]
    fn test_the_nations_of_a_planet_have_lairs_wherever_there_is_room() {
        let seeds = &survey_seeds()[..6];
        over_seeds(seeds, |seed| {
            let planet = Planet::shared(seed, 6);
            let rules = rules();
            let lairs = planet.lairs(&rules, u64::from(seed));
            planet.check(&lairs, &rules, seed);
            let served: BTreeSet<_> = lairs.iter().flat_map(|lair| &lair.by).collect();
            assert!(served.len() >= 4, "seed {seed}: {served:?}");
            // each side by a nation once at most, and each nation between two once at most
            let mut by: Vec<_> = lairs
                .iter()
                .flat_map(|lair| {
                    let midway = lair.by.len() > 1;
                    lair.by.iter().map(move |by| (midway, &lair.side, by))
                })
                .collect();
            let all = by.len();
            by.sort();
            by.dedup();
            assert_eq!(by.len(), all, "seed {seed}");
        });
    }

    #[test]
    fn test_a_seed_places_the_same_lairs_every_time() {
        let planet = Planet::duel(3);
        let lairs = planet.lairs(&rules(), 3);
        assert_eq!(lairs, planet.lairs(&rules(), 3));
        assert_ne!(lairs, planet.lairs(&rules(), 4), "and another others");
    }

    #[test]
    fn test_there_are_only_the_lairs_the_rules_ask_for() {
        let planet = Planet::duel(3);
        assert!(planet.lairs(&RaiderRules::default(), 3).is_empty());
        let mut rules = rules();
        rules.sides.values_mut().for_each(|side| side.near = None);
        let lairs = planet.lairs(&rules, 3);
        assert!(matches!(&lairs[..], [midway] if midway.by.len() == 2));
        // further than there is land
        for side in rules.sides.values_mut() {
            side.midway = None;
            side.near = Some(Reach {
                nearest: 900,
                farthest: 901,
            });
        }
        assert!(planet.lairs(&rules, 3).is_empty());
    }

    #[test]
    fn test_an_island_too_small_has_no_lair() {
        let surface =
            surface_from_art("~~~~~~~~~~~|~....~....~|~....~....~|~....~....~|~~~~~~~~~~~");
        let (nations, deposits) = settle(
            &surface,
            &NationsGeneratorSettings::new(1, 2),
            &DepositsGeneratorSettings::new(1),
        );
        let planet = Planet {
            surface,
            nations,
            deposits,
        };
        assert!(planet.lairs(&rules(), 1).is_empty());
    }

    /// Where the lairs of many duels are: `cargo test -p asterra_procgen view_lairs --release -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore = "prints the lairs of many duels"]
    fn view_lairs() {
        let seeds: Vec<u32> = (1..=48).collect();
        over_seeds(&seeds, |seed| {
            let planet = Planet::duel(seed);
            let lairs = planet.lairs(&rules(), u64::from(seed));
            planet.check(&lairs, &rules(), seed);
            let told: Vec<String> = lairs
                .iter()
                .map(|lair| {
                    let side = &lair.side.name()[..1];
                    let rich = planet.surface.neighbors(lair.tile);
                    let mut rich = rich.filter(|&tile| planet.deposits.on(tile).next().is_some());
                    let rich = if rich.next().is_some() { "*" } else { "" };
                    format!("{side}{}{rich} {:?}", lair.level, planet.away(lair))
                })
                .collect();
            println!("seed {seed:>2}: {} lairs, {}", lairs.len(), told.join(", "));
        });
    }
}

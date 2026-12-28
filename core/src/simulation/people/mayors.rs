//! Who runs a settlement: a leader made up when it is founded, with traits out of what the scenario has to
//! draw from. Their name is a leader's like any other's: see `names`.

use rand::RngExt;

use crate::{
    game::rng::{GameRng, GameSeed, RngPurpose},
    simulation::ids::SimulationID,
};

use super::traits::{Trait, TraitKind};

/// What the scenario makes mayors out of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MayorRules {
    /// A mayor's traits, one for each: the kinds it is drawn among.
    pub traits: Vec<Vec<TraitKind>>,
}

impl MayorRules {
    /// The traits of a settlement's mayor, drawn from `pool`.
    ///
    /// From a stream of their own, `purpose` being `Mayor` or `Successor`: whoever else is appointed, the same
    /// seed gives them the same traits, and shifts no other draw of the game.
    pub fn draw_traits<'a>(
        &self,
        seed: GameSeed,
        purpose: RngPurpose,
        pool: impl Iterator<Item = &'a Trait> + Clone,
    ) -> Vec<SimulationID> {
        let mut rng = GameRng::new(seed, purpose);
        let mut traits: Vec<&Trait> = Vec::with_capacity(self.traits.len());
        for kinds in &self.traits {
            let open = pool.clone().filter(|drawn| {
                kinds.contains(&drawn.kind) && traits.iter().all(|had| had.goes_with(drawn))
            });
            traits.extend(draw(&mut rng, open));
        }
        traits.into_iter().map(|had| had.id.clone()).collect()
    }
}

/// One of the traits still `open`, by their weights; `None` when there is none.
fn draw<'a>(rng: &mut GameRng, open: impl Iterator<Item = &'a Trait> + Clone) -> Option<&'a Trait> {
    // `u32` and not `usize`, which the WASM build would draw differently
    let total: u32 = open.clone().map(|drawn| u32::from(drawn.weight)).sum();
    if total == 0 {
        return None;
    }
    let mut left = rng.random_range(0..total);
    open.into_iter().find(|drawn| {
        let weight = u32::from(drawn.weight);
        let found = left < weight;
        left = left.saturating_sub(weight);
        found
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        game::rng::RngPurpose,
        simulation::{
            effects::Effects,
            ids::{EntityIndex, SettlementId, SimulationID},
            people::traits::{Trait, TraitKind},
        },
    };

    use super::MayorRules;

    fn defined(id: &str, kind: TraitKind, weight: u16, excludes: &[&str]) -> Trait {
        Trait {
            id: SimulationID::new_abstract_id(id),
            name: id.to_string(),
            kind,
            effects: Effects::default(),
            excludes: excludes
                .iter()
                .map(|id| SimulationID::new_abstract_id(id))
                .collect(),
            weight,
        }
    }

    fn pool() -> [Trait; 5] {
        [
            defined("banker", TraitKind::Ability, 1, &[]),
            defined("builder", TraitKind::Ability, 1, &[]),
            defined("slow", TraitKind::Personality, 1, &["builder"]),
            defined("thrifty", TraitKind::Personality, 3, &[]),
            defined("ascetic", TraitKind::Lifestyle, 1, &[]),
        ]
    }

    fn rules() -> MayorRules {
        MayorRules {
            traits: vec![
                vec![TraitKind::Ability],
                vec![TraitKind::Personality, TraitKind::Lifestyle],
            ],
        }
    }

    fn mayor(seed: u64, settlement: usize) -> Vec<SimulationID> {
        let settlement = SettlementId::from_index(settlement);
        rules().draw_traits(seed, RngPurpose::Mayor(settlement), pool().iter())
    }

    fn named(traits: &[SimulationID]) -> Vec<&str> {
        traits.iter().map(SimulationID::name).collect()
    }

    #[test]
    fn test_a_seed_gives_the_mayor_of_a_settlement_the_same_traits() {
        assert_eq!(mayor(7, 0), mayor(7, 0));
        let of_each: Vec<_> = (0..20).map(|settlement| mayor(7, settlement)).collect();
        assert!(of_each.iter().any(|other| *other != of_each[0]));
        assert!((0..20).any(|seed| mayor(seed, 0) != of_each[0]));
    }

    #[test]
    fn test_a_mayor_has_a_trait_of_each_kind_asked_for_and_none_that_clash() {
        let mut drawn: BTreeMap<&str, u32> = BTreeMap::new();
        for seed in 0..4_000 {
            let mayor = mayor(seed, 0);
            let [ability, other] = named(&mayor)[..] else {
                panic!("two traits, and not {mayor:?}");
            };
            // counted past the mayor they are read off
            let known = ["banker", "builder", "slow", "thrifty", "ascetic"];
            let [ability, other] =
                [ability, other].map(|had| *known.iter().find(|&&known| known == had).unwrap());
            assert!(["banker", "builder"].contains(&ability));
            assert!(["slow", "thrifty", "ascetic"].contains(&other));
            assert_ne!(
                (ability, other),
                ("builder", "slow"),
                "they exclude each other"
            );
            *drawn.entry(ability).or_default() += 1;
            if ability == "banker" {
                *drawn.entry(other).or_default() += 1;
            }
        }
        // half of them each, then 1, 3 and 1 out of 5 of those that exclude nothing
        for (name, expected) in [("banker", 2_000), ("slow", 400), ("thrifty", 1_200)] {
            assert!(
                drawn[name].abs_diff(expected) < expected / 5,
                "{name} came up {} times",
                drawn[name]
            );
        }
    }

    #[test]
    fn test_a_kind_without_any_trait_gives_none() {
        let rules = MayorRules {
            traits: vec![vec![TraitKind::Custom], vec![TraitKind::Lifestyle]],
        };
        let mayor = rules.draw_traits(1, RngPurpose::Successor(0), pool().iter());
        assert_eq!(named(&mayor), ["ascetic"]);
    }
}

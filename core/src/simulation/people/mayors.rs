//! Who runs a settlement: a leader made up when it is founded, out of what the scenario has to draw from.

use rand::RngExt;

use crate::{
    game::rng::{GameRng, GameSeed, RngPurpose},
    simulation::ids::SettlementId,
};

use super::{
    leaders::{IndividualIDCard, IndividualName, Leader},
    traits::{Trait, TraitKind},
};

/// What the scenario makes mayors out of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MayorRules {
    /// A mayor's traits, one for each: the kinds it is drawn among.
    pub traits: Vec<Vec<TraitKind>>,
    /// What they are called: one of each.
    pub first_names: Vec<String>,
    pub last_names: Vec<String>,
}

impl MayorRules {
    /// The mayor of a settlement, its traits drawn from `pool`.
    ///
    /// From a stream of the settlement's own: whoever is appointed anywhere, and in whatever order, the
    /// same seed gives it the same mayor, and shifts no other draw of the game.
    pub fn appoint<'a>(
        &self,
        seed: GameSeed,
        settlement: SettlementId,
        pool: impl Iterator<Item = &'a Trait> + Clone,
    ) -> Leader {
        let mut rng = GameRng::new(seed, RngPurpose::Mayor(settlement));
        let name = IndividualName::HumanLike(
            pick(&mut rng, &self.first_names),
            pick(&mut rng, &self.last_names),
        );
        let mut traits: Vec<&Trait> = Vec::with_capacity(self.traits.len());
        for kinds in &self.traits {
            let open = pool.clone().filter(|drawn| {
                kinds.contains(&drawn.kind) && traits.iter().all(|had| had.goes_with(drawn))
            });
            traits.extend(draw(&mut rng, open));
        }
        Leader::new(
            IndividualIDCard::new(name),
            traits.into_iter().map(|had| had.id.clone()).collect(),
        )
    }
}

fn pick(rng: &mut GameRng, names: &[String]) -> String {
    match u32::try_from(names.len()) {
        Ok(count @ 1..) => names[rng.random_range(0..count) as usize].clone(),
        _ => String::new(),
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

    use crate::simulation::{
        effects::Effects,
        ids::{EntityIndex, SettlementId, SimulationID},
        people::{
            leaders::Leader,
            traits::{Trait, TraitKind},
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
        let names = |names: [&str; 3]| names.map(str::to_string).to_vec();
        MayorRules {
            traits: vec![
                vec![TraitKind::Ability],
                vec![TraitKind::Personality, TraitKind::Lifestyle],
            ],
            first_names: names(["Ada", "Bo", "Cy"]),
            last_names: names(["Reyes", "Sato", "Toure"]),
        }
    }

    fn mayor(seed: u64, settlement: usize) -> Leader {
        let settlement = SettlementId::from_index(settlement);
        rules().appoint(seed, settlement, pool().iter())
    }

    fn traits_of(mayor: &Leader) -> Vec<&str> {
        mayor.traits().iter().map(SimulationID::name).collect()
    }

    #[test]
    fn test_a_seed_gives_a_settlement_the_same_mayor() {
        assert_eq!(mayor(7, 0), mayor(7, 0));
        let of_each: Vec<Leader> = (0..20).map(|settlement| mayor(7, settlement)).collect();
        assert!(of_each.iter().any(|other| *other != of_each[0]));
        assert!((0..20).any(|seed| mayor(seed, 0) != of_each[0]));
    }

    #[test]
    fn test_a_mayor_has_a_trait_of_each_kind_asked_for_and_none_that_clash() {
        let mut drawn: BTreeMap<&str, u32> = BTreeMap::new();
        for seed in 0..4_000 {
            let mayor = mayor(seed, 0);
            let [ability, other] = traits_of(&mayor)[..] else {
                panic!("two traits, and not {:?}", mayor.traits());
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
            ..rules()
        };
        let mayor = rules.appoint(1, SettlementId::from_index(0), pool().iter());
        assert_eq!(traits_of(&mayor), ["ascetic"]);
    }
}

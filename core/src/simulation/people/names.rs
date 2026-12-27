//! What people are called: the names of a culture, which the scenario defines and a nation is of.
//!
//! A leader is named the same way whatever they come to lead. What sets them apart is up to who appoints
//! them - `mayors`, for those who run a settlement - and so is their title, which is no part of their name.

use rand::RngExt;

use crate::{
    game::rng::{GameRng, GameSeed, RngPurpose},
    simulation::ids::SimulationID,
};

use super::leaders::{Gender, IndividualIDCard, IndividualName};

/// Where a nation has its names from, as defined by a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Culture {
    /// Must be a `SimulationID::Abstract`.
    pub id: SimulationID,
    pub leaders: LeaderNames,
}

/// What the leaders of a culture are called: a first name of a woman's or of a man's, and a last name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeaderNames {
    pub women: Vec<String>,
    pub men: Vec<String>,
    pub last: Vec<String>,
}

impl LeaderNames {
    /// Who the leader numbered `number` is, counting everyone the game ever named; `None` when there are no
    /// names to draw from.
    ///
    /// The names the `others` have the least come first: no two leaders share a last name before each was
    /// given once, nor a whole name as long as another first name goes with the last.
    pub fn draw(
        &self,
        seed: GameSeed,
        number: u32,
        others: &[&IndividualName],
    ) -> Option<IndividualIDCard> {
        let mut rng = GameRng::new(seed, RngPurpose::LeaderName(number));
        let (gender, first_names) = if rng.random() {
            (Gender::Woman, &self.women)
        } else {
            (Gender::Man, &self.men)
        };
        let last = least_used(&mut rng, &self.last, |name| {
            others.iter().filter(|other| other.last() == name).count()
        })?;
        let first = least_used(&mut rng, first_names, |name| {
            let namesakes = others.iter().filter(|other| other.first() == name);
            let relatives = namesakes.clone().filter(|other| other.last() == last);
            (relatives.count(), namesakes.count())
        })?;
        let name = IndividualName::HumanLike(first.to_string(), last.to_string());
        Some(IndividualIDCard::new(number, name, gender))
    }
}

/// One of the `names` with the fewest `uses`; `None` when there is no name at all.
fn least_used<'a, U: Ord>(
    rng: &mut GameRng,
    names: &'a [String],
    uses: impl Fn(&str) -> U,
) -> Option<&'a str> {
    let uses: Vec<U> = names.iter().map(|name| uses(name)).collect();
    let fewest = uses.iter().min()?;
    let open: Vec<&str> = names
        .iter()
        .zip(&uses)
        .filter(|&(_, uses)| uses == fewest)
        .map(|(name, _)| name.as_str())
        .collect();
    // `u32` and not `usize`, which the WASM build would draw differently
    let drawn = rng.random_range(0..u32::try_from(open.len()).ok()?);
    open.get(drawn as usize).copied()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::simulation::people::leaders::{Gender, IndividualIDCard, IndividualName};

    use super::LeaderNames;

    const WOMEN: [&str; 3] = ["Ada", "Bea", "Cleo"];
    const MEN: [&str; 3] = ["Abel", "Bo", "Cy"];
    const LAST: [&str; 4] = ["Reyes", "Sato", "Toure", "Ueda"];

    fn names() -> LeaderNames {
        LeaderNames {
            women: WOMEN.map(str::to_string).to_vec(),
            men: MEN.map(str::to_string).to_vec(),
            last: LAST.map(str::to_string).to_vec(),
        }
    }

    /// The first `count` leaders of a game, each named unlike those before.
    fn cast(seed: u64, count: u32) -> Vec<IndividualIDCard> {
        let mut cast: Vec<IndividualIDCard> = Vec::new();
        for number in 0..count {
            let others: Vec<&IndividualName> = cast.iter().map(IndividualIDCard::name).collect();
            let named = names().draw(seed, number, &others);
            let named = named.expect("there are names");
            cast.push(named);
        }
        cast
    }

    #[test]
    fn test_a_seed_gives_its_leaders_the_same_names() {
        assert_eq!(cast(7, 10), cast(7, 10));
        assert!((0..20).any(|seed| cast(seed, 1) != cast(7, 1)));
    }

    #[test]
    fn test_a_first_name_goes_with_the_gender() {
        let mut women = 0;
        for named in (0..200).flat_map(|seed| cast(seed, 1)) {
            let first = named.name().first();
            match named.gender() {
                Gender::Woman => assert!(WOMEN.contains(&first), "{first}"),
                Gender::Man => assert!(MEN.contains(&first), "{first}"),
            }
            women += u32::from(named.gender() == Gender::Woman);
        }
        assert!((70..=130).contains(&women), "about half, and not {women}");
    }

    #[test]
    fn test_no_last_name_comes_up_again_before_every_other_did() {
        for seed in 0..50 {
            let cast = cast(seed, 8);
            for round in cast.chunks(LAST.len()) {
                let last: BTreeSet<&str> = round.iter().map(|named| named.name().last()).collect();
                assert_eq!(last.len(), LAST.len(), "seed {seed}");
            }
        }
    }

    #[test]
    fn test_a_whole_name_comes_up_again_only_once_there_is_no_other() {
        for seed in 0..50 {
            // each last name three times: a first name each, even if they are all of a gender
            let named: BTreeSet<String> = cast(seed, 12)
                .iter()
                .map(|named| named.name().to_string())
                .collect();
            assert_eq!(named.len(), 12, "seed {seed}");
        }
        // and past every one there is, leaders are still named
        assert_eq!(cast(7, 40).len(), 40);
    }

    #[test]
    fn test_nobody_is_named_out_of_nothing() {
        assert_eq!(LeaderNames::default().draw(7, 0, &[]), None);
    }
}

//! What people pay, eat, and how many of them come and go.
//!
//! Figures only, the scenario's to set: `economy` has them pay and eat, on a stockpile or on a copy
//! of it, and `outlook` says what that makes of their number.

use std::collections::BTreeMap;

use crate::simulation::{
    ids::SettlementId,
    resources::{Resource, ResourceQuantity},
};

/// The scenario's figures for people. Those it leaves at zero ask for nothing and change nothing:
/// by default, settlements keep the people they have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeopleRules {
    /// How many people a unit of food feeds for a turn; zero, and they do not eat.
    pub per_food: u32,
    /// How many a unit of water does; zero, and they do not drink.
    pub per_water: u32,
    /// How many pay a credit between them every turn; zero, and there are no taxes.
    pub per_credit: u32,
    /// How much a settlement grows by in a turn when nothing holds it back, in percent.
    pub growth: u8,
    /// How much of it leaves in a turn it goes unfed or has no room for all of it, in percent.
    pub leaving: u8,
    /// The fewest that come or leave in such a turn, for a percentage of few people not to be none.
    pub fewest: u32,
    /// The people a district houses once it is laid out.
    pub district_housing: u32,
    /// The people a settlement is founded with.
    pub founders: u32,
}

/// Something a settlement's people want for: what keeps their number from growing as it could, or
/// has them leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Electricity,
    Food,
    Water,
    Housing,
}

/// How a settlement's people fare over a turn, once it has made and used everything it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lot {
    pub people: u32,
    pub housing: u32,
    /// What was missing for them to eat and drink; empty when they were fed.
    pub missing: Vec<Need>,
    pub dark: bool,
}

/// What becomes of a settlement's people in a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outlook {
    pub settlement: SettlementId,
    pub people: u32,
    pub housing: u32,
    /// How many more there are after it, or fewer.
    pub change: i32,
    /// What they want for, the most pressing first; empty when they grow as fast as they can.
    pub wants: Vec<Need>,
    /// Whether they went unfed.
    pub starving: bool,
    /// What they pay.
    pub taxes: ResourceQuantity,
    /// What they eat and drink, had or not.
    pub meals: BTreeMap<Resource, ResourceQuantity>,
}

/// What a nation's turn makes of food and water beyond what it uses, which is what its people can
/// grow on: never what it has in stock. Negative when it runs its stock down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surplus {
    pub food: i64,
    pub water: i64,
}

impl PeopleRules {
    /// What so many people pay in a turn.
    pub fn taxes(&self, people: u32) -> ResourceQuantity {
        quantity(people.checked_div(self.per_credit).unwrap_or(0))
    }

    /// What so many people eat and drink in a turn: whole units, for each to have its share.
    pub fn meals(&self, people: u32) -> BTreeMap<Resource, ResourceQuantity> {
        [
            (Resource::Food, self.per_food),
            (Resource::Water, self.per_water),
        ]
        .into_iter()
        .filter(|&(_, per_unit)| per_unit > 0)
        .map(|(resource, per_unit)| (resource, quantity(people.div_ceil(per_unit))))
        .filter(|&(_, amount)| amount > 0)
        .collect()
    }

    /// How many people come or leave, and what they want for. Those who come eat out of `surplus`
    /// from now on: what is left of it is there for the nation's next settlement.
    pub fn change(&self, lot: &Lot, surplus: &mut Surplus) -> (i32, Vec<Need>) {
        let crowded = lot.people > lot.housing;
        if !lot.missing.is_empty() || crowded {
            let mut wants = lot.missing.clone();
            let mut leave = self.share(lot.people, self.leaving).min(lot.people);
            if crowded {
                wants.push(Need::Housing);
                if lot.missing.is_empty() {
                    // no more than there is no room for
                    leave = leave.min(lot.people - lot.housing);
                }
            }
            return (-signed(leave), wants);
        }

        let wanted = self.share(lot.people, self.growth);
        let mut room = [
            (Need::Electricity, if lot.dark { 0 } else { u32::MAX }),
            (
                Need::Food,
                self.fed_by(lot.people, self.per_food, surplus.food),
            ),
            (
                Need::Water,
                self.fed_by(lot.people, self.per_water, surplus.water),
            ),
            (Need::Housing, lot.housing - lot.people),
        ];
        room.sort_by_key(|&(_, room)| room);
        let come = wanted.min(room[0].1);
        let wants = room
            .into_iter()
            .filter(|&(_, room)| room < wanted)
            .map(|(need, _)| need)
            .collect();

        let (before, after) = (self.meals(lot.people), self.meals(lot.people + come));
        let more = |resource| {
            let of = |meals: &BTreeMap<_, ResourceQuantity>| {
                meals.get(&resource).copied().map_or(0, i64::from)
            };
            of(&after) - of(&before)
        };
        surplus.food -= more(Resource::Food);
        surplus.water -= more(Resource::Water);
        (signed(come), wants)
    }

    /// `percent` of so many people, or the fewest that move.
    fn share(&self, people: u32, percent: u8) -> u32 {
        if percent == 0 {
            return 0;
        }
        let share = u64::from(people) * u64::from(percent) / 100;
        u32::try_from(share).unwrap_or(u32::MAX).max(self.fewest)
    }

    /// How many more than `people` the surplus feeds, a unit of it feeding `per_unit`.
    fn fed_by(&self, people: u32, per_unit: u32, surplus: i64) -> u32 {
        if per_unit == 0 {
            return u32::MAX;
        }
        if surplus < 0 {
            return 0;
        }
        let units = i64::from(people.div_ceil(per_unit)) + surplus;
        let fed = units.saturating_mul(i64::from(per_unit)) - i64::from(people);
        u32::try_from(fed).unwrap_or(u32::MAX)
    }
}

fn quantity(units: u32) -> ResourceQuantity {
    ResourceQuantity::try_from(units).unwrap_or(ResourceQuantity::MAX)
}

fn signed(people: u32) -> i32 {
    i32::try_from(people).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use crate::simulation::resources::Resource;

    use super::{Lot, Need, PeopleRules, Surplus};

    const RULES: PeopleRules = PeopleRules {
        per_food: 1000,
        per_water: 2000,
        per_credit: 400,
        growth: 4,
        leaving: 5,
        fewest: 10,
        district_housing: 500,
        founders: 100,
    };
    const PLENTY: Surplus = Surplus {
        food: 100,
        water: 100,
    };

    fn settled(people: u32, housing: u32) -> Lot {
        Lot {
            people,
            housing,
            missing: vec![],
            dark: false,
        }
    }

    fn change(lot: &Lot, mut surplus: Surplus) -> (i32, Vec<Need>) {
        RULES.change(lot, &mut surplus)
    }

    #[test]
    fn test_people_pay_and_eat_by_their_number() {
        let meals = |people| {
            let meals = RULES.meals(people);
            let of = |resource| meals.get(&resource).copied().unwrap_or(0);
            (of(Resource::Food), of(Resource::Water))
        };
        assert_eq!(meals(0), (0, 0));
        assert_eq!(meals(1), (1, 1), "a unit begun is a unit eaten");
        assert_eq!(meals(1000), (1, 1));
        assert_eq!(meals(24_600), (25, 13));
        assert_eq!(
            [399, 400, 24_600].map(|people| RULES.taxes(people)),
            [0, 1, 61]
        );
    }

    #[test]
    fn test_a_settlement_with_all_it_needs_grows_as_fast_as_it_can() {
        assert_eq!(change(&settled(5_000, 9_000), PLENTY), (200, vec![]));
        assert_eq!(
            change(&settled(100, 9_000), PLENTY),
            (10, vec![]),
            "4 are too few to come"
        );
        assert_eq!(change(&settled(0, 9_000), PLENTY), (10, vec![]));
    }

    #[test]
    fn test_growth_stops_where_the_surplus_or_the_room_does() {
        // the 2 units of food they already eat feed 10 more, and so does their unit of water
        let none = Surplus::default();
        assert_eq!(
            change(&settled(1_990, 9_000), none),
            (10, vec![Need::Food, Need::Water])
        );
        assert_eq!(
            change(&settled(2_000, 9_000), none),
            (0, vec![Need::Food, Need::Water])
        );
        let food = Surplus { food: 1, water: 0 };
        assert_eq!(
            change(&settled(2_000, 9_000), food),
            (0, vec![Need::Water]),
            "food for 1,000 more, and nothing to drink"
        );
        let shrinking = Surplus { food: -1, water: 5 };
        assert_eq!(
            change(&settled(1_500, 9_000), shrinking),
            (0, vec![Need::Food]),
            "a stock being run down feeds no one new"
        );
        assert_eq!(
            change(&settled(5_000, 5_030), PLENTY),
            (30, vec![Need::Housing])
        );
    }

    #[test]
    fn test_no_one_comes_in_the_dark() {
        let dark = Lot {
            dark: true,
            ..settled(5_000, 5_000)
        };
        assert_eq!(
            change(&dark, PLENTY),
            (0, vec![Need::Electricity, Need::Housing])
        );
    }

    #[test]
    fn test_people_leave_when_unfed_or_without_room_but_no_more_than_that() {
        let unfed = Lot {
            missing: vec![Need::Water],
            ..settled(5_000, 9_000)
        };
        assert_eq!(change(&unfed, PLENTY), (-250, vec![Need::Water]));
        let few = Lot {
            people: 4,
            ..unfed.clone()
        };
        assert_eq!(change(&few, PLENTY), (-4, vec![Need::Water]));

        assert_eq!(
            change(&settled(5_000, 3_000), PLENTY),
            (-250, vec![Need::Housing])
        );
        assert_eq!(
            change(&settled(5_000, 4_980), PLENTY),
            (-20, vec![Need::Housing]),
            "20 have no room"
        );
        let both = Lot {
            housing: 4_980,
            ..unfed
        };
        assert_eq!(
            change(&both, PLENTY),
            (-250, vec![Need::Water, Need::Housing])
        );
    }

    #[test]
    fn test_a_surplus_feeds_a_nations_settlements_one_after_the_other() {
        let mut surplus = Surplus { food: 1, water: 1 };
        let mut grown = Vec::new();
        for _ in 0..2 {
            grown.push(RULES.change(&settled(10_000, 90_000), &mut surplus));
        }
        assert_eq!(grown[0], (400, vec![]));
        assert_eq!(grown[1], (0, vec![Need::Food, Need::Water]));
        assert_eq!(surplus, Surplus::default());
    }

    #[test]
    fn test_without_figures_nothing_becomes_of_people() {
        let rules = PeopleRules::default();
        for lot in [settled(500, 900), settled(500, 100)] {
            let (change, _) = rules.change(&lot, &mut Surplus::default());
            assert_eq!(change, 0);
        }
        assert_eq!(rules.taxes(500), 0);
        assert!(rules.meals(500).is_empty());
    }
}

//! What people pay, eat, and how many of them come and go.
//!
//! Figures only, the scenario's to set: `economy` has them pay and eat, on a stockpile or on a copy
//! of it, and `outlook` says what that makes of their number.

use std::collections::BTreeMap;

use crate::simulation::{
    effects::{Effects, Figure, Modifier, Stat},
    ids::SettlementId,
    resources::{Resource, ResourceQuantity, quantity},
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
    /// How many make a point of research between them every turn; zero, and they make none.
    pub per_research: u32,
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
    /// What so many people pay in a turn, under `effects`: whole units, once there are enough of them.
    pub fn taxes(&self, people: u32, effects: &Effects) -> ResourceQuantity {
        let paying = effects.on(Stat::Taxes).apply(people).hundredths();
        let taxes = paying.checked_div(100 * u64::from(self.per_credit));
        quantity(taxes.unwrap_or(0))
    }

    /// The research so many people make in a turn.
    pub fn research(&self, people: u32) -> Figure {
        Figure::shared(people, self.per_research)
    }

    /// What so many people eat and drink in a turn, under `effects`: whole units, for each to have its
    /// share.
    pub fn meals(&self, people: u32, effects: &Effects) -> BTreeMap<Resource, ResourceQuantity> {
        [
            (Resource::Food, self.per_food),
            (Resource::Water, self.per_water),
        ]
        .into_iter()
        .filter(|&(_, per_unit)| per_unit > 0)
        .map(|(resource, per_unit)| {
            let eating = effects.on(Stat::Meals(resource)).apply(people).hundredths();
            let meals = eating.div_ceil(100 * u64::from(per_unit));
            (resource, quantity(meals))
        })
        .filter(|&(_, amount)| amount > 0)
        .collect()
    }

    /// How many people come or leave under `effects`, and what they want for. Those who come eat out of
    /// `surplus` from now on: what is left of it is there for the nation's next settlement.
    pub fn change(&self, lot: &Lot, effects: &Effects, surplus: &mut Surplus) -> (i32, Vec<Need>) {
        let crowded = lot.people > lot.housing;
        if !lot.missing.is_empty() || crowded {
            let mut wants = lot.missing.clone();
            let leaving = effects.on(Stat::Leaving).apply(self.leaving.into());
            let mut leave = self.share(lot.people, leaving).min(lot.people);
            if crowded {
                wants.push(Need::Housing);
                if lot.missing.is_empty() {
                    // no more than there is no room for
                    leave = leave.min(lot.people - lot.housing);
                }
            }
            return (-signed(leave), wants);
        }

        let growth = effects.on(Stat::Growth).apply(self.growth.into());
        let wanted = self.share(lot.people, growth);
        let meals = self.meals(lot.people, effects);
        let fed = |resource, per_unit, surplus| {
            let eaten = meals.get(&resource).copied().unwrap_or(0);
            self.fed_by(
                lot.people,
                eaten,
                per_unit,
                surplus,
                effects.on(Stat::Meals(resource)),
            )
        };
        let mut room = [
            (Need::Electricity, if lot.dark { 0 } else { u32::MAX }),
            (Need::Food, fed(Resource::Food, self.per_food, surplus.food)),
            (
                Need::Water,
                fed(Resource::Water, self.per_water, surplus.water),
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

        let after = self.meals(lot.people + come, effects);
        let more = |resource| {
            let of = |meals: &BTreeMap<_, ResourceQuantity>| {
                meals.get(&resource).copied().map_or(0, i64::from)
            };
            of(&after) - of(&meals)
        };
        surplus.food -= more(Resource::Food);
        surplus.water -= more(Resource::Water);
        (signed(come), wants)
    }

    /// `percent` of so many people, or the fewest that move.
    fn share(&self, people: u32, percent: Figure) -> u32 {
        if percent.hundredths() == 0 {
            return 0;
        }
        let share = u64::from(people) * percent.hundredths() / 10_000;
        u32::try_from(share).unwrap_or(u32::MAX).max(self.fewest)
    }

    /// How many more than `people` the surplus feeds on top of the `eaten` units they have already, a unit
    /// feeding `per_unit` with the appetite of most.
    fn fed_by(
        &self,
        people: u32,
        eaten: ResourceQuantity,
        per_unit: u32,
        surplus: i64,
        appetite: Modifier,
    ) -> u32 {
        if per_unit == 0 {
            return u32::MAX;
        }
        if surplus < 0 {
            return 0;
        }
        let units = i64::from(eaten).saturating_add(surplus);
        let shares = units.saturating_mul(per_unit.into());
        let fed = appetite.undo(u32::try_from(shares).unwrap_or(u32::MAX));
        fed.saturating_sub(people)
    }
}

fn signed(people: u32) -> i32 {
    i32::try_from(people).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use crate::simulation::{
        effects::{Effects, Modifier, Stat},
        resources::Resource,
    };

    use super::{Lot, Need, PeopleRules, Surplus};

    const RULES: PeopleRules = PeopleRules {
        per_food: 1000,
        per_water: 2000,
        per_credit: 400,
        per_research: 1000,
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
        RULES.change(lot, &Effects::default(), &mut surplus)
    }

    #[test]
    fn test_people_pay_and_eat_by_their_number() {
        let meals = |people| {
            let meals = RULES.meals(people, &Effects::default());
            let of = |resource| meals.get(&resource).copied().unwrap_or(0);
            (of(Resource::Food), of(Resource::Water))
        };
        assert_eq!(meals(0), (0, 0));
        assert_eq!(meals(1), (1, 1), "a unit begun is a unit eaten");
        assert_eq!(meals(1000), (1, 1));
        assert_eq!(meals(24_600), (25, 13));
        assert_eq!(
            [399, 400, 24_600].map(|people| RULES.taxes(people, &Effects::default())),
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
            grown.push(RULES.change(&settled(10_000, 90_000), &Effects::default(), &mut surplus));
        }
        assert_eq!(grown[0], (400, vec![]));
        assert_eq!(grown[1], (0, vec![Need::Food, Need::Water]));
        assert_eq!(surplus, Surplus::default());
    }

    #[test]
    fn test_without_figures_nothing_becomes_of_people() {
        let rules = PeopleRules::default();
        for lot in [settled(500, 900), settled(500, 100)] {
            let (change, _) = rules.change(&lot, &Effects::default(), &mut Surplus::default());
            assert_eq!(change, 0);
        }
        assert_eq!(rules.taxes(500, &Effects::default()), 0);
        assert!(rules.meals(500, &Effects::default()).is_empty());
    }

    fn under<const N: usize>(moves: [(Stat, Modifier); N]) -> Effects {
        moves.into_iter().collect()
    }

    #[test]
    fn test_effects_move_what_people_pay_and_eat() {
        let generous = under([(Stat::Taxes, Modifier::percent(10))]);
        assert_eq!(RULES.taxes(4_000, &generous), 11);
        assert_eq!(RULES.taxes(10_000, &generous), 27, "27 and a half");

        let frugal = under([(Stat::Meals(Resource::Food), Modifier::percent(-10))]);
        let meals = RULES.meals(10_000, &frugal);
        assert_eq!((meals[&Resource::Food], meals[&Resource::Water]), (9, 5));
        // the food for 4,000 feeds more of them, and as far as that they grow
        let none = &mut Surplus { food: 0, water: 9 };
        assert_eq!(
            RULES.change(&settled(4_400, 9_000), &frugal, none),
            (44, vec![Need::Food]),
            "to the 4,444 that 4 units feed"
        );
    }

    #[test]
    fn test_effects_move_how_fast_people_come_and_leave() {
        let plenty = || PLENTY;
        let change = |lot: &Lot, effects: Effects| RULES.change(lot, &effects, &mut plenty()).0;
        let lot = settled(5_000, 9_000);
        assert_eq!(
            change(&lot, under([(Stat::Growth, Modifier::units(1))])),
            250
        );
        assert_eq!(
            change(&lot, under([(Stat::Growth, Modifier::units(-4))])),
            0
        );

        let unfed = Lot {
            missing: vec![Need::Food],
            ..lot
        };
        let calm = under([(Stat::Leaving, Modifier::percent(-50))]);
        assert_eq!(change(&unfed, calm), -125, "2.5% rather than 5");
    }
}

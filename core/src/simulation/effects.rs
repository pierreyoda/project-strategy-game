//! What moves the figures a settlement lives by, whatever it comes from.
//!
//! The scenario says what a farm makes, what a district costs, how fast people come. A mayor who knows
//! about farming changes some of that for the settlement they run - and so may a technology its nation
//! masters, a building, or an event. None of them is told apart here: each only says which figures it
//! moves, as `Effects`, and those of several sources add up into one.
//!
//! - A source holds `Effects`, which scripts write: see `people::traits::Trait`.
//! - `World::effects_on` adds up all there are on a settlement. **It is the one place to plug a new source
//!   in**: nothing past it knows where an effect comes from.
//! - What the scenario defines is then read *under* them - `BuildingLevel::under`,
//!   `SettlementLevel::under`, `DistrictTerms::under`, and `PeopleRules`' own methods - for an order, the
//!   turn, its forecast, the AI and the client to go by the very same figures.
//!
//! Percentages add up before they are applied, to the scenario's figure: 10% and 5% more are 15% more,
//! in whatever order they came. Units come on top.

use std::{
    collections::BTreeMap,
    iter::Sum,
    ops::{Add, AddAssign, Sub},
};

use crate::game::GameTurnScalar;

use super::{
    economy::ConstructionCosts,
    resources::{Resource, ResourceQuantity, quantity},
};

/// What works are for, each at its own price and pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Project {
    /// A building of the settlement, new or raised.
    Building,
    District,
    /// The settlement's own next level.
    Level,
}

impl Project {
    pub const ALL: [Self; 3] = [Self::Building, Self::District, Self::Level];

    /// Several of them, as `cost` and `turns` go by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Building => "buildings",
            Self::District => "districts",
            Self::Level => "levels",
        }
    }
}

/// A figure of a settlement that effects can move.
///
/// Named as the scenario names the figure it moves, wherever it defines one: see `figure`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stat {
    /// What each of its buildings that makes a resource makes of it, per turn.
    Production(Resource),
    /// What each of its buildings that takes a resource takes of it, per turn.
    Maintenance(Resource),
    /// What works cost, whichever the resources.
    Cost(Project),
    /// How long works take: a turn at least, whatever moves it.
    Turns(Project),
    /// How many people count towards its taxes.
    Taxes,
    /// How many people count towards what is eaten of a resource.
    Meals(Resource),
    /// The percentage of its people that come in a turn: a unit is a point of it.
    Growth,
    /// The percentage that leaves in one they go unfed or have no room, likewise.
    Leaving,
    /// The people its level, each district and each building house.
    Housing,
    /// The electricity it draws itself.
    Electricity,
    /// How far it supplies the land around it.
    Supply,
    /// How far it sees.
    Sight,
}

impl Stat {
    /// Every one there is. Whoever reads or writes them by name goes through it, so that one added to the
    /// list is known everywhere.
    pub fn all() -> impl Iterator<Item = Self> {
        Resource::ALL
            .into_iter()
            .flat_map(|resource| [Self::Production(resource), Self::Maintenance(resource)])
            .chain(
                Project::ALL
                    .into_iter()
                    .flat_map(|project| [Self::Cost(project), Self::Turns(project)]),
            )
            .chain([Resource::Food, Resource::Water].map(Self::Meals))
            .chain([
                Self::Taxes,
                Self::Growth,
                Self::Leaving,
                Self::Housing,
                Self::Electricity,
                Self::Supply,
                Self::Sight,
            ])
    }

    pub fn figure(self) -> &'static str {
        match self {
            Self::Production(_) => "production",
            Self::Maintenance(_) => "maintenance",
            Self::Cost(_) => "cost",
            Self::Turns(_) => "turns",
            Self::Taxes => "taxes",
            Self::Meals(_) => "meals",
            Self::Growth => "growth",
            Self::Leaving => "leaving",
            Self::Housing => "housing",
            Self::Electricity => "electricity",
            Self::Supply => "supply",
            Self::Sight => "sight",
        }
    }

    /// Which one, of a figure there are several of.
    pub fn of(self) -> Option<&'static str> {
        match self {
            Self::Production(resource) | Self::Maintenance(resource) | Self::Meals(resource) => {
                Some(resource.name())
            }
            Self::Cost(project) | Self::Turns(project) => Some(project.name()),
            _ => None,
        }
    }
}

/// How a figure moves: by a share of itself, then by so many units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifier {
    pub percent: i32,
    pub units: i32,
}

impl Modifier {
    pub const fn percent(percent: i32) -> Self {
        Self { percent, units: 0 }
    }

    pub const fn units(units: i32) -> Self {
        Self { percent: 0, units }
    }

    /// The hundredths of itself a figure is left with: none at worst, never fewer.
    fn share(self) -> u64 {
        100u64.saturating_add_signed(self.percent.into())
    }

    /// `base` once moved, which takes it down to nothing at worst. What was nothing to begin with stays
    /// so: an effect moves what there is, it makes no farm yield metals.
    pub fn apply(self, base: u32) -> Figure {
        if base == 0 {
            return Figure(0);
        }
        let units = 100 * i64::from(self.units);
        Figure((u64::from(base) * self.share()).saturating_add_signed(units))
    }

    /// The most a figure can be for it to come to no more than `whole` once moved: `apply`, the other
    /// way round.
    pub fn undo(self, whole: u32) -> u32 {
        let left = (100 * u64::from(whole)).saturating_add_signed(-100 * i64::from(self.units));
        left.checked_div(self.share()).map_or(u32::MAX, saturated)
    }
}

impl AddAssign for Modifier {
    fn add_assign(&mut self, other: Self) {
        self.percent = self.percent.saturating_add(other.percent);
        self.units = self.units.saturating_add(other.units);
    }
}

/// A figure once moved, in hundredths. The game counts in whole units: what becomes of the rest is for
/// whoever reads it to say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Figure(u64);

impl Figure {
    /// So many units, and nothing over.
    pub const fn whole(units: u32) -> Self {
        // the largest there is stays far from the end of a `u64`
        Self(units as u64 * 100)
    }

    /// `units` shared out by the `per`: what 800 people come to by the 1,000. None, by the 0.
    pub fn shared(units: u32, per: u32) -> Self {
        let hundredths = (u64::from(units) * 100).checked_div(per.into());
        Self(hundredths.unwrap_or(0))
    }

    pub fn hundredths(self) -> u64 {
        self.0
    }

    /// The nearest whole, a half going up: for a figure that stands, a price or a range.
    pub fn rounded(self) -> u32 {
        saturated((self.0 + 50) / 100)
    }

    /// What `turn` has of a figure that comes every turn. The rest is made good on a later one, so that
    /// nothing is lost: 5 and a half are 5, then 6, then 5 again.
    ///
    /// Read off the turn's number rather than carried over from the last, so that there is nothing to
    /// keep, and a forecast cannot but agree with the turn it is of.
    pub fn on_turn(self, turn: GameTurnScalar) -> u32 {
        // wide enough for the largest figure, however long the game
        let until = |turn: GameTurnScalar| u128::from(self.0) * u128::from(turn) / 100;
        saturated(until(turn) - until(turn.saturating_sub(1)))
    }
}

impl Add for Figure {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// Down to nothing at worst.
impl Sub for Figure {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl AddAssign for Figure {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sum for Figure {
    fn sum<I: Iterator<Item = Self>>(figures: I) -> Self {
        figures.fold(Self::default(), Add::add)
    }
}

/// What comes or goes every turn, by resource.
pub type Flow = BTreeMap<Resource, Figure>;

fn saturated(whole: impl TryInto<u32>) -> u32 {
    whole.try_into().unwrap_or(u32::MAX)
}

/// Which figures something moves, and how: what a single source does, or all there are together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects(BTreeMap<Stat, Modifier>);

impl Effects {
    pub fn iter(&self) -> impl Iterator<Item = (Stat, Modifier)> + '_ {
        self.0.iter().map(|(&stat, &modifier)| (stat, modifier))
    }

    /// How they move a figure, all together: not at all, one that none of them does.
    pub fn on(&self, stat: Stat) -> Modifier {
        self.0.get(&stat).copied().unwrap_or_default()
    }

    /// A figure that stands, as they leave it.
    pub fn moved(&self, stat: Stat, base: impl Into<u32>) -> u32 {
        self.on(stat).apply(base.into()).rounded()
    }

    /// The turns works take, as they leave them: one at least.
    pub fn turns(&self, project: Project, turns: u16) -> u16 {
        let turns = self.moved(Stat::Turns(project), turns);
        u16::try_from(turns).unwrap_or(u16::MAX).max(1)
    }

    /// A price, as they leave it.
    pub fn cost(&self, project: Project, cost: &ConstructionCosts) -> ConstructionCosts {
        cost.iter()
            .map(|(&resource, &amount)| {
                let amount = self.moved(Stat::Cost(project), amount);
                (resource, quantity(amount))
            })
            .collect()
    }

    /// What comes or goes every turn, each resource moved as the `stat` it is.
    pub fn flow(
        &self,
        stat: fn(Resource) -> Stat,
        quantities: &BTreeMap<Resource, ResourceQuantity>,
    ) -> Flow {
        quantities
            .iter()
            .map(|(&resource, &amount)| (resource, self.on(stat(resource)).apply(amount)))
            .collect()
    }
}

/// Two that move the same figure add up.
impl FromIterator<(Stat, Modifier)> for Effects {
    fn from_iter<T: IntoIterator<Item = (Stat, Modifier)>>(moves: T) -> Self {
        let mut effects = Self::default();
        for (stat, modifier) in moves {
            *effects.0.entry(stat).or_default() += modifier;
        }
        effects
    }
}

impl<'a> Sum<&'a Self> for Effects {
    fn sum<I: Iterator<Item = &'a Self>>(sources: I) -> Self {
        sources.flat_map(Self::iter).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::{game::GameTurnScalar, simulation::resources::Resource};

    use super::{Effects, Modifier, Project, Stat};

    fn effects<const N: usize>(moves: [(Stat, Modifier); N]) -> Effects {
        moves.into_iter().collect()
    }

    #[test]
    fn test_every_figure_goes_by_a_name_of_its_own() {
        let names: Vec<_> = Stat::all().map(|stat| (stat.figure(), stat.of())).collect();
        assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
        assert!(names.contains(&("production", Some("metals"))));
        assert!(names.contains(&("cost", Some("districts"))));
        assert!(names.contains(&("growth", None)));
    }

    #[test]
    fn test_percentages_add_up_before_they_are_applied() {
        let banker = effects([(Stat::Taxes, Modifier::percent(10))]);
        let technology = effects([
            (Stat::Taxes, Modifier::percent(5)),
            (Stat::Growth, Modifier::units(1)),
        ]);
        let all: Effects = [&banker, &technology].into_iter().sum();
        assert_eq!(all, [&technology, &banker].into_iter().sum());
        assert_eq!(
            all.moved(Stat::Taxes, 100u32),
            115,
            "and not 110 and 5% of it"
        );
        assert_eq!(all.moved(Stat::Growth, 4u8), 5);
        assert_eq!(
            all.moved(Stat::Housing, 500u32),
            500,
            "none of them moves it"
        );
    }

    #[test]
    fn test_units_come_on_top_of_the_share() {
        let both = effects([
            (Stat::Housing, Modifier::units(100)),
            (Stat::Housing, Modifier::percent(-50)),
        ]);
        assert_eq!(both.moved(Stat::Housing, 1000u32), 600);
    }

    #[test]
    fn test_a_figure_goes_down_to_nothing_and_comes_from_something() {
        assert_eq!(Modifier::percent(-150).apply(80).rounded(), 0);
        assert_eq!(Modifier::units(-3).apply(2).rounded(), 0);
        assert_eq!(Modifier::units(3).apply(0).rounded(), 0, "there was none");
        assert_eq!(Modifier::percent(100).apply(u32::MAX).rounded(), u32::MAX);
    }

    #[test]
    fn test_what_a_turn_leaves_over_comes_on_a_later_one() {
        let half_as_well = Modifier::percent(10).apply(5);
        assert_eq!(half_as_well.rounded(), 6);
        let turns: Vec<u32> = (1..=6).map(|turn| half_as_well.on_turn(turn)).collect();
        assert_eq!(turns, [5, 6, 5, 6, 5, 6]);

        for percent in -90..=90 {
            for base in [1, 3, 5, 12, 34] {
                let figure = Modifier::percent(percent).apply(base);
                let total: u32 = (1..=100).map(|turn| figure.on_turn(turn)).sum();
                assert_eq!(
                    u64::from(total),
                    figure.hundredths(),
                    "{base} at {percent}%"
                );
            }
        }
        let untouched = Modifier::default().apply(7);
        assert!((1..=200).all(|turn| untouched.on_turn(turn) == 7));
        // however large, and however long the game has been
        let most = Modifier::default().apply(u32::MAX);
        assert_eq!(most.on_turn(GameTurnScalar::MAX), u32::MAX);
    }

    #[test]
    fn test_undoing_gives_the_most_that_comes_to_so_much() {
        for modifier in [
            Modifier::default(),
            Modifier::percent(10),
            Modifier::percent(-10),
            Modifier {
                percent: 25,
                units: 40,
            },
        ] {
            for whole in [100, 1_000, 12_345] {
                let base = modifier.undo(whole);
                let limit = 100 * u64::from(whole);
                assert!(modifier.apply(base).hundredths() <= limit);
                assert!(modifier.apply(base + 1).hundredths() > limit);
            }
        }
        assert_eq!(
            Modifier::percent(-100).undo(5),
            u32::MAX,
            "nothing is ever too much"
        );
    }

    #[test]
    fn test_works_take_a_turn_at_least() {
        let quick = effects([(Stat::Turns(Project::Building), Modifier::units(-1))]);
        assert_eq!(
            [1, 2, 5].map(|turns| quick.turns(Project::Building, turns)),
            [1, 1, 4]
        );
        assert_eq!(quick.turns(Project::District, 3), 3);
    }

    #[test]
    fn test_quantities_move_each_on_its_own() {
        let industrious = effects([(Stat::Production(Resource::Metals), Modifier::percent(20))]);
        let made = [(Resource::Metals, 5), (Resource::Credits, 5)].into();
        let flow = industrious.flow(Stat::Production, &made);
        assert_eq!(flow[&Resource::Metals].hundredths(), 600);
        assert_eq!(flow[&Resource::Credits].hundredths(), 500);
        let thrifty = effects([(Stat::Cost(Project::Building), Modifier::percent(-10))]);
        assert_eq!(
            thrifty.cost(Project::Building, &[(Resource::Credits, 225)].into()),
            [(Resource::Credits, 203)].into()
        );
    }
}

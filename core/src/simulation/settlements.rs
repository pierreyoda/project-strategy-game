use std::fmt;

use crate::{
    game::GameTurnScalar,
    hex_map::coordinates::CubeCoords,
    simulation::ids::{LeaderId, NationId, PopulationGroupId, SimulationID},
};

use super::{
    buildings::Works,
    economy::ConstructionCosts,
    effects::{Effects, Project, Stat},
    resources::{ResourceQuantity, quantity},
};

/// How far a settlement has been raised, a level its nation orders: what the client draws it as.
///
/// A capital has one like any other. Being one is a role, which says nothing of how far it was
/// raised: see `Nation::capital`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum SettlementStage {
    Foothold = 0,
    Colony = 1,
    Town = 2,
    City = 3,
}

impl SettlementStage {
    /// Every stage a settlement can be raised to, from the one it is founded at.
    pub const LEVELS: [Self; 4] = [Self::Foothold, Self::Colony, Self::Town, Self::City];

    pub fn name(self) -> &'static str {
        match self {
            Self::Foothold => "foothold",
            Self::Colony => "colony",
            Self::Town => "town",
            Self::City => "city",
        }
    }
}

/// How many districts a level lets a settlement have: more of them as its people grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictCap {
    /// With the people the level takes, or fewer.
    pub from: u8,
    /// However many live there.
    pub to: u8,
    /// The people each one from `from` to `to` takes, beyond those the level does.
    pub per: u32,
}

impl DistrictCap {
    /// The same however many people there are.
    pub const fn flat(districts: u8) -> Self {
        Self {
            from: districts,
            to: districts,
            per: 0,
        }
    }

    fn with(&self, beyond: u32) -> u8 {
        let more = beyond.checked_div(self.per).unwrap_or(0);
        u8::try_from(more)
            .map_or(self.to, |more| self.from.saturating_add(more))
            .min(self.to)
    }
}

/// What reaching a stage takes, and what a settlement has once there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementLevel {
    /// The people it takes to be raised to it.
    pub people: u32,
    pub cost: ConstructionCosts,
    /// Turns the works to reach it take, at least 1.
    pub turns: u16,
    /// The people it houses itself, its districts and buildings aside.
    pub housing: u32,
    /// The most districts it can have, by how many people live there: see `districts_with`.
    pub districts: DistrictCap,
    /// The electricity it draws per turn.
    pub power_demand: ResourceQuantity,
    /// How far it supplies the land around it, in movement points. `None` in a scenario played
    /// without supply: see `SettlementLevels::supply_matters`.
    pub supply: Option<u8>,
    /// The people it keeps when it raises units, out of those beyond them; `None` for a level that raises
    /// none. See `recruiting`.
    pub recruits_above: Option<u32>,
}

impl Default for SettlementLevel {
    /// One that asks for nothing and limits nothing.
    fn default() -> Self {
        Self {
            people: 0,
            cost: ConstructionCosts::new(),
            turns: 1,
            housing: u32::MAX,
            districts: DistrictCap::flat(u8::MAX),
            power_demand: 0,
            supply: None,
            recruits_above: None,
        }
    }
}

impl SettlementLevel {
    /// The level as a settlement under `effects` has it, or would.
    pub fn under(&self, effects: &Effects) -> Self {
        Self {
            people: self.people,
            cost: effects.cost(Project::Level, &self.cost),
            turns: effects.turns(Project::Level, self.turns),
            housing: effects.moved(Stat::Housing, self.housing),
            districts: self.districts,
            power_demand: quantity(effects.moved(Stat::Electricity, self.power_demand)),
            supply: self
                .supply
                .map(|supply| u8::try_from(effects.moved(Stat::Supply, supply)).unwrap_or(u8::MAX)),
            recruits_above: self.recruits_above,
        }
    }

    /// The most districts a settlement of `people` can have at it. One that has more already, its people
    /// having left, keeps them.
    pub fn districts_with(&self, people: u32) -> u8 {
        self.districts.with(people.saturating_sub(self.people))
    }

    /// How many people it takes for one district more than `people` allow; `None` when only a level
    /// further does.
    pub fn people_for_more_districts(&self, people: u32) -> Option<u32> {
        let DistrictCap { from, to, per } = self.districts;
        let most = self.districts_with(people);
        (most < to).then(|| {
            self.people
                .saturating_add(per.saturating_mul(u32::from(most - from) + 1))
        })
    }
}

/// The scenario's table of what each stage takes and gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementLevels {
    /// From the foothold up, as far as settlements can be raised.
    levels: Vec<SettlementLevel>,
}

impl Default for SettlementLevels {
    /// A scenario that says nothing of it: footholds without limits, which nothing raises.
    fn default() -> Self {
        Self::new(vec![SettlementLevel::default()])
    }
}

impl SettlementLevels {
    pub fn new(levels: Vec<SettlementLevel>) -> Self {
        assert!(
            (1..=SettlementStage::LEVELS.len()).contains(&levels.len()),
            "a level per stage, the foothold's at least"
        );
        assert!(
            levels.iter().all(|level| level.turns >= 1),
            "reaching a level takes at least a turn"
        );
        Self { levels }
    }

    /// What a settlement of `stage` has. One past the table's last has what the last one does.
    pub fn of(&self, stage: SettlementStage) -> &SettlementLevel {
        self.levels
            .get(stage as usize)
            .unwrap_or(&self.levels[self.levels.len() - 1])
    }

    /// Whether settlements supply the land around them, and nowhere else is in supply. Unless one of
    /// their levels says how far, everywhere is.
    pub fn supply_matters(&self) -> bool {
        self.levels.iter().any(|level| level.supply.is_some())
    }

    /// The stage a settlement of `stage` is raised to next, and what it takes; none past the last.
    pub fn after(&self, stage: SettlementStage) -> Option<(SettlementStage, &SettlementLevel)> {
        let next = stage as usize + 1;
        Some((*SettlementStage::LEVELS.get(next)?, self.levels.get(next)?))
    }
}

/// A unit a settlement is raising: its people have left already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raising {
    /// The unit's, a `SimulationID::Abstract`.
    template: SimulationID,
    works: Works,
}

impl Raising {
    pub fn template(&self) -> &SimulationID {
        &self.template
    }

    pub fn works(&self) -> &Works {
        &self.works
    }
}

#[derive(Debug)]
pub struct Settlement {
    name: String,
    owner: NationId,
    position: CubeCoords,
    leader: Option<LeaderId>,
    population: Vec<PopulationGroupId>,
    stage: SettlementStage,
    /// The works under way to raise it to the next stage.
    works: Option<Works>,
    /// The unit it is raising, one at a time, whatever its works.
    raising: Option<Raising>,
    /// Whether it went without electricity the last time the economy ran.
    dark: bool,
    /// Whether its people went unfed, likewise.
    starving: bool,
    /// The turn raiders sacked it on, the last time.
    sacked_on: Option<GameTurnScalar>,
}

/// The longest a settlement's name gets, in characters.
pub const MAX_NAME_LENGTH: usize = 32;

/// Why a settlement cannot be called something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRefusal {
    Blank,
    TooLong,
    /// It has a line break, or another character that shows as nothing.
    Unreadable,
    /// Another settlement of the nation's has it.
    Taken,
    /// None was given, and the nation is of no culture to have one from.
    NoneToGive,
}

impl fmt::Display for NameRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => f.write_str("it is blank"),
            Self::TooLong => write!(f, "it takes {MAX_NAME_LENGTH} characters at most"),
            Self::Unreadable => f.write_str("it has characters that cannot be read"),
            Self::Taken => f.write_str("another settlement has it"),
            Self::NoneToGive => f.write_str("its nation has none to give it"),
        }
    }
}

/// What a settlement is called when it is asked to be called `name`: that, without the spaces around it.
pub fn checked_name(name: &str) -> Result<&str, NameRefusal> {
    let name = name.trim();
    if name.is_empty() {
        Err(NameRefusal::Blank)
    } else if name.chars().any(char::is_control) {
        Err(NameRefusal::Unreadable)
    } else if name.chars().count() > MAX_NAME_LENGTH {
        Err(NameRefusal::TooLong)
    } else {
        Ok(name)
    }
}

impl Settlement {
    /// A foothold, with no one in it yet.
    pub fn found(name: String, owner: NationId, position: CubeCoords) -> Self {
        Self {
            name,
            owner,
            position,
            leader: None,
            population: Vec::new(),
            stage: SettlementStage::Foothold,
            works: None,
            raising: None,
            dark: false,
            starving: false,
            sacked_on: None,
        }
    }

    pub fn sacked_on(&self) -> Option<GameTurnScalar> {
        self.sacked_on
    }

    pub fn set_sacked_on(&mut self, turn: GameTurnScalar) {
        self.sacked_on = Some(turn);
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn owner(&self) -> NationId {
        self.owner
    }

    /// Put it in another nation's hands: `handover` sees to all that goes with it.
    pub(super) fn set_owner(&mut self, owner: NationId) {
        self.owner = owner;
    }

    pub fn position(&self) -> CubeCoords {
        self.position
    }

    pub fn leader(&self) -> Option<LeaderId> {
        self.leader
    }

    pub fn set_leader(&mut self, leader: Option<LeaderId>) {
        self.leader = leader;
    }

    pub fn population(&self) -> &[PopulationGroupId] {
        &self.population
    }

    pub fn add_population_group(&mut self, group: PopulationGroupId) {
        self.population.push(group);
    }

    /// The level it was raised to, foothold to city: never `Capital`, which is what its nation
    /// makes of it. It keeps it whatever becomes of its people.
    pub fn stage(&self) -> SettlementStage {
        self.stage
    }

    pub fn works(&self) -> Option<&Works> {
        self.works.as_ref()
    }

    /// Start the works towards its next stage. Whether it may is the command's to check.
    pub fn start_upgrade(&mut self, turns: u16) {
        debug_assert!(self.works.is_none(), "one level at a time");
        self.works = Some(Works::new(turns));
    }

    /// One turn of works. Returns whether they completed, which is when it goes up a stage.
    pub fn advance_works(&mut self) -> bool {
        if !self.works.as_mut().is_some_and(Works::advance) {
            return false;
        }
        self.works = None;
        if let Some(&next) = SettlementStage::LEVELS.get(self.stage as usize + 1) {
            self.stage = next;
        }
        true
    }

    /// Give up all it was at: its works, and the unit it was raising, with the people who had joined it.
    pub fn drop_works(&mut self) {
        self.works = None;
        self.raising = None;
    }

    pub fn raising(&self) -> Option<&Raising> {
        self.raising.as_ref()
    }

    /// Start raising a unit. Whether it may is the command's to check.
    pub fn start_raising(&mut self, template: SimulationID, turns: u16) {
        debug_assert!(self.raising.is_none(), "one unit at a time");
        let works = Works::new(turns);
        self.raising = Some(Raising { template, works });
    }

    /// One turn of raising a unit. Returns whether it was the last, which is when the unit is there.
    pub fn advance_raising(&mut self) -> bool {
        let ready = self
            .raising
            .as_mut()
            .is_some_and(|raising| raising.works.advance());
        if ready {
            self.raising = None;
        }
        ready
    }

    pub fn dark(&self) -> bool {
        self.dark
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }

    pub fn starving(&self) -> bool {
        self.starving
    }

    pub fn set_starving(&mut self, starving: bool) {
        self.starving = starving;
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        hex_map::coordinates::OffsetCoords,
        simulation::{
            ids::{EntityIndex, NationId},
            resources::ResourceQuantity,
        },
    };

    use super::{
        DistrictCap, MAX_NAME_LENGTH, NameRefusal, Settlement, SettlementLevel, SettlementLevels,
        SettlementStage, checked_name,
    };

    fn drawing(power_demand: ResourceQuantity) -> SettlementLevel {
        SettlementLevel {
            power_demand,
            ..SettlementLevel::default()
        }
    }

    #[test]
    fn test_what_a_settlement_can_be_called() {
        assert_eq!(checked_name("  Cinder Reach "), Ok("Cinder Reach"));
        // characters, and not bytes
        let longest = "é".repeat(MAX_NAME_LENGTH);
        assert_eq!(checked_name(&longest), Ok(longest.as_str()));
        for (name, refusal) in [
            ("", NameRefusal::Blank),
            (" \n ", NameRefusal::Blank),
            ("Cinder\nReach", NameRefusal::Unreadable),
            (&format!("{longest}s"), NameRefusal::TooLong),
        ] {
            assert_eq!(checked_name(name), Err(refusal), "{name:?}");
        }
    }

    #[test]
    fn test_a_settlement_is_raised_through_every_stage() {
        let mut settlement = Settlement::found(
            "Landfall".to_string(),
            NationId::from_index(0),
            OffsetCoords::new(1, 1).into(),
        );
        let mut stages = vec![settlement.stage()];
        for _ in 0..3 {
            settlement.start_upgrade(2);
            assert!(!settlement.advance_works(), "one turn of two");
            assert!(settlement.advance_works(), "and the last");
            assert_eq!(settlement.works(), None);
            stages.push(settlement.stage());
        }
        assert_eq!(stages, SettlementStage::LEVELS);
        assert!(!settlement.advance_works(), "nothing left to advance");
    }

    #[test]
    fn test_a_table_says_what_a_stage_has_and_what_comes_after_it() {
        let table = SettlementLevels::new([1, 2, 4, 8].map(drawing).to_vec());
        for (stage, draws) in SettlementStage::LEVELS.into_iter().zip([1, 2, 4, 8]) {
            assert_eq!(table.of(stage).power_demand, draws);
        }
        assert_eq!(
            table.after(SettlementStage::Town),
            Some((SettlementStage::City, &drawing(8)))
        );
        assert_eq!(table.after(SettlementStage::City), None);
    }

    #[test]
    fn test_a_level_lets_more_districts_in_as_people_come_up_to_its_most() {
        let colony = SettlementLevel {
            people: 1000,
            districts: DistrictCap {
                from: 4,
                to: 6,
                per: 1500,
            },
            ..SettlementLevel::default()
        };
        for (people, most, for_more) in [
            // a level is kept whatever becomes of its people, and what it starts from with it
            (0, 4, Some(2500)),
            (1000, 4, Some(2500)),
            (2499, 4, Some(2500)),
            (2500, 5, Some(4000)),
            (4000, 6, None),
            (u32::MAX, 6, None),
        ] {
            assert_eq!(colony.districts_with(people), most, "{people} people");
            assert_eq!(
                colony.people_for_more_districts(people),
                for_more,
                "{people} people"
            );
        }

        let flat = SettlementLevel {
            districts: DistrictCap::flat(3),
            ..SettlementLevel::default()
        };
        assert_eq!(flat.districts_with(0), 3);
        assert_eq!(flat.districts_with(u32::MAX), 3);
        assert_eq!(flat.people_for_more_districts(0), None);
    }

    #[test]
    fn test_without_a_table_a_foothold_is_all_there_is_and_nothing_limits_it() {
        let table = SettlementLevels::default();
        assert_eq!(
            table.of(SettlementStage::Foothold),
            &SettlementLevel::default()
        );
        assert_eq!(table.after(SettlementStage::Foothold), None);
    }

    #[test]
    #[should_panic(expected = "at least a turn")]
    fn test_a_level_takes_at_least_a_turn() {
        SettlementLevels::new(vec![SettlementLevel {
            turns: 0,
            ..SettlementLevel::default()
        }]);
    }
}

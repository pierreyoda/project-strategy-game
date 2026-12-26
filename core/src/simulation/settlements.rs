use crate::{
    hex_map::coordinates::CubeCoords,
    simulation::ids::{LeaderId, NationId, PopulationGroupId},
};

use super::{buildings::Works, economy::ConstructionCosts, resources::ResourceQuantity};

/// How far a settlement has been raised, which is what the client draws it as.
///
/// A level its nation orders, with one exception: `Capital` is a role. A nation's first settlement
/// is its capital however small it is (see `Nation::add_settlement`), because what the map has to
/// show there is "this is where they rule from", not "this is where most of them live". The
/// settlement itself is never at it: see `Settlement::stage`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum SettlementStage {
    Foothold = 0,
    Colony = 1,
    Town = 2,
    City = 3,
    Capital = 4,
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
            Self::Capital => "capital",
        }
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
    /// The most districts it can have.
    pub districts: u8,
    /// The electricity it draws per turn.
    pub power_demand: ResourceQuantity,
    /// How far it supplies the land around it, in movement points. `None` in a scenario played
    /// without supply: see `SettlementLevels::supply_matters`.
    pub supply: Option<u8>,
}

impl Default for SettlementLevel {
    /// One that asks for nothing and limits nothing.
    fn default() -> Self {
        Self {
            people: 0,
            cost: ConstructionCosts::new(),
            turns: 1,
            housing: u32::MAX,
            districts: u8::MAX,
            power_demand: 0,
            supply: None,
        }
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

    /// What a settlement of `stage` has. One past the table's last - a capital, which is a role
    /// rather than a level - has what the last one does.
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
    /// Whether it went without electricity the last time the economy ran.
    dark: bool,
    /// Whether its people went unfed, likewise.
    starving: bool,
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
            dark: false,
            starving: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn owner(&self) -> NationId {
        self.owner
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
        simulation::ids::{EntityIndex, NationId},
    };

    use super::{Settlement, SettlementLevel, SettlementLevels, SettlementStage};

    fn drawing(power_demand: u16) -> SettlementLevel {
        SettlementLevel {
            power_demand,
            ..SettlementLevel::default()
        }
    }

    #[test]
    fn test_a_settlement_is_raised_through_every_stage_but_the_capital() {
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
        assert_eq!(table.after(SettlementStage::Capital), None);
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

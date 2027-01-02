use std::collections::BTreeMap;

use crate::hex_map::coordinates::CubeCoords;

use super::{
    economy::{ConstructionCosts, MaintenanceCosts},
    effects::{Effects, Flow, Project, Stat},
    ids::{BuildingId, NationId, SettlementId, SimulationID},
    outposts::OutpostLevel,
    raiders::lairs::Lair,
    resources::{Resource, ResourceQuantity, quantity},
    storage::Storage,
};

/// Resources output of a building, per turn.
///
/// Ordered, like the costs in `economy`: it is iterated during turn resolution.
pub type BuildingProduction = BTreeMap<Resource, ResourceQuantity>;

/// The most levels a template can have: levels are numbered in a `u8`, and 0 is taken by a building
/// still being built.
pub const MAX_BUILDING_LEVELS: usize = u8::MAX as usize;

/// One level of a building template: everything that changes with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingLevel {
    /// What reaching this level costs: the construction for level 1, an upgrade above.
    pub cost: ConstructionCosts,
    /// Turns the works to reach it take, at least 1.
    pub turns: u16,
    /// Per turn, while it works at this level.
    pub maintenance: MaintenanceCosts,
    /// Per turn, while it works at this level.
    pub production: BuildingProduction,
    /// The people of its settlement it houses while it works at this level.
    pub housing: u32,
    /// The room it adds for what its nation holds, while it works at this level: see `simulation::storage`.
    pub stores: Storage,
    /// What an outpost does at this level; `None` for any other building.
    pub outpost: Option<OutpostLevel>,
    /// What the client draws the level with: a key into its art, opaque to the simulation.
    pub sprite: String,
}

impl BuildingLevel {
    /// What the level comes to in a settlement under `effects`.
    pub fn under(&self, effects: &Effects) -> BuildingFigures {
        BuildingFigures {
            cost: effects.cost(Project::Building, &self.cost),
            turns: effects.turns(Project::Building, self.turns),
            maintenance: effects.flow(Stat::Maintenance, &self.maintenance),
            production: effects.flow(Stat::Production, &self.production),
            housing: effects.moved(Stat::Housing, self.housing),
            outpost: self.outpost.map(|outpost| outpost.under(effects)),
        }
    }

    /// The electricity it makes: written among its production, but never stored.
    pub fn power_supply(&self) -> ResourceQuantity {
        self.production
            .get(&Resource::Electricity)
            .copied()
            .unwrap_or(0)
    }

    /// The electricity it draws while it works: written among its maintenance, likewise.
    pub fn power_demand(&self) -> ResourceQuantity {
        self.maintenance
            .get(&Resource::Electricity)
            .copied()
            .unwrap_or(0)
    }
}

/// What a level of a building comes to where it stands, once everything that bears on its settlement, or on its
/// whole nation out of any, is counted: see `BuildingLevel::under`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingFigures {
    pub cost: ConstructionCosts,
    pub turns: u16,
    /// Per turn, to the hundredth: how much of it a given turn has is `Figure::on_turn`'s to say.
    pub maintenance: Flow,
    pub production: Flow,
    pub housing: u32,
    /// What an outpost does at it.
    pub outpost: Option<OutpostLevel>,
}

impl BuildingFigures {
    /// The electricity it makes and draws: the same every turn, which leaves none of it to the next.
    pub fn power_supply(&self) -> ResourceQuantity {
        power(&self.production)
    }

    pub fn power_demand(&self) -> ResourceQuantity {
        power(&self.maintenance)
    }
}

fn power(flow: &Flow) -> ResourceQuantity {
    flow.get(&Resource::Electricity)
        .map_or(0, |power| quantity(power.rounded()))
}

/// Template of a building, as defined by a script: a list of levels.
#[derive(Debug)]
pub struct BuildingTemplate {
    /// Must be a `SimulationID::Abstract`.
    id: SimulationID,
    r#type: String,
    /// The resource it extracts, out of a deposit of it on its tile.
    deposit: Option<Resource>,
    /// The outpost it stands next to, for a building that goes with one.
    beside: Option<SimulationID>,
    /// Level n is `levels[n - 1]`.
    levels: Vec<BuildingLevel>,
}

impl BuildingTemplate {
    pub fn new(
        id: SimulationID,
        r#type: String,
        deposit: Option<Resource>,
        levels: Vec<BuildingLevel>,
    ) -> Self {
        assert!(matches!(id, SimulationID::Abstract(_)));
        assert!(
            (1..=MAX_BUILDING_LEVELS).contains(&levels.len()),
            "a building template has from 1 to {MAX_BUILDING_LEVELS} levels"
        );
        assert!(
            levels.iter().all(|level| level.turns >= 1),
            "reaching a level takes at least a turn"
        );
        // these are balances of each turn: nothing holds any to pay with or to dig out
        assert!(
            deposit.is_none_or(Resource::is_stored)
                && levels
                    .iter()
                    .all(|level| level.cost.keys().all(|resource| resource.is_stored())),
            "neither electricity nor research is extracted or paid with"
        );
        assert!(
            levels
                .iter()
                .all(|level| !level.maintenance.contains_key(&Resource::Research)),
            "nothing runs on research"
        );
        assert!(
            levels
                .iter()
                .all(|level| level.power_supply() == 0 || level.power_demand() == 0),
            "a level makes electricity or draws it, not both"
        );
        assert!(
            levels
                .iter()
                .all(|level| level.outpost.is_some() == levels[0].outpost.is_some()),
            "a template is an outpost at every level, or at none"
        );
        assert!(
            levels[0].outpost.is_none() || deposit.is_none(),
            "an outpost extracts nothing"
        );
        Self {
            id,
            r#type,
            deposit,
            beside: None,
            levels,
        }
    }

    /// The same, for a building that stands next to an `outpost` and works with it, away from any
    /// settlement: see `simulation::outposts`.
    pub fn beside(mut self, outpost: SimulationID) -> Self {
        assert!(matches!(outpost, SimulationID::Abstract(_)));
        assert!(
            !self.is_outpost() && self.deposit.is_none(),
            "what stands next to an outpost is none itself, and extracts nothing"
        );
        self.beside = Some(outpost);
        self
    }

    pub fn r#type(&self) -> &str {
        &self.r#type
    }

    pub fn deposit(&self) -> Option<Resource> {
        self.deposit
    }

    /// Whether it stands on its own, away from any settlement: see `simulation::outposts`.
    pub fn is_outpost(&self) -> bool {
        self.levels[0].outpost.is_some()
    }

    /// The template of the outpost it stands next to; `None` for a building that needs none.
    pub fn stands_beside(&self) -> Option<&SimulationID> {
        self.beside.as_ref()
    }

    /// Whether it belongs to a settlement, once built.
    pub fn is_settled(&self) -> bool {
        !self.is_outpost() && self.beside.is_none()
    }

    pub fn levels(&self) -> &[BuildingLevel] {
        &self.levels
    }

    /// Level `level`, counted from 1: `None` for 0 - a building still being built - and past the
    /// last one.
    pub fn level(&self, level: u8) -> Option<&BuildingLevel> {
        self.levels.get(usize::from(level).checked_sub(1)?)
    }

    /// Level 1, which every template has: what building one costs, and takes.
    pub fn first_level(&self) -> &BuildingLevel {
        &self.levels[0]
    }

    pub fn max_level(&self) -> u8 {
        // at most `MAX_BUILDING_LEVELS`, asserted on construction
        self.levels.len() as u8
    }
}

impl super::ids::WithSimulationID for BuildingTemplate {
    fn id(&self) -> &SimulationID {
        &self.id
    }
}

/// A construction or an upgrade under way, towards the building's next level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Works {
    turns_left: u16,
    turns_total: u16,
}

impl Works {
    pub fn new(turns: u16) -> Self {
        assert!(turns >= 1, "works take at least a turn");
        Self {
            turns_left: turns,
            turns_total: turns,
        }
    }

    /// Turns until it is done, from 1: the turn it reaches 1 is its last.
    pub fn turns_left(&self) -> u16 {
        self.turns_left
    }

    pub fn turns_total(&self) -> u16 {
        self.turns_total
    }

    /// One turn of works. Returns whether it was their last.
    pub fn advance(&mut self) -> bool {
        self.turns_left -= 1;
        self.turns_left == 0
    }
}

/// Why a building its owner left switched on does not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaltCause {
    /// Its maintenance could not be paid.
    Unpaid,
    /// There was not enough electricity left for it.
    Unpowered,
}

/// What a building belongs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// One of its nation's settlements.
    Settlement(SettlementId),
    /// Nothing but its nation: it is an outpost.
    Alone,
    /// The outpost next to it, which it works with.
    Beside(BuildingId),
}

impl From<SettlementId> for Seat {
    fn from(settlement: SettlementId) -> Self {
        Self::Settlement(settlement)
    }
}

/// A building somewhere on the world map. Not supposed to be moved.
#[derive(Debug)]
pub struct Building {
    /// Template it was built from. Must be a `SimulationID::Abstract`.
    template: SimulationID,
    owner: NationId,
    seat: Seat,
    position: CubeCoords,
    health_points: u16,
    /// The level it works at, from 1 - or 0 while it is first being built. What the map draws it
    /// as, so the simulation's call.
    level: u8,
    /// The construction or upgrade under way, towards `level + 1`: one level at a time.
    works: Option<Works>,
    /// Why it did not work the last time the economy ran, if it did not.
    halt: Option<HaltCause>,
    /// Whether its owner switched it off: it neither costs, makes nor draws anything.
    switched_off: bool,
    /// What it has gathered, for a lair of raiders': see `raiders::lairs`.
    lair: Option<Lair>,
}

impl Building {
    /// A building just ordered: level 0, its construction under way for `turns`.
    pub fn order(
        template: SimulationID,
        owner: NationId,
        seat: impl Into<Seat>,
        position: CubeCoords,
        turns: u16,
    ) -> Self {
        Self {
            template,
            owner,
            seat: seat.into(),
            position,
            health_points: u16::MAX,
            level: 0,
            works: Some(Works::new(turns)),
            halt: None,
            switched_off: false,
            lair: None,
        }
    }

    /// A lair of raiders', standing at a level from the start: nobody orders one.
    pub fn lair(template: SimulationID, owner: NationId, position: CubeCoords, level: u8) -> Self {
        Self {
            level: level.max(1),
            works: None,
            lair: Some(Lair::default()),
            ..Self::order(template, owner, Seat::Alone, position, 1)
        }
    }

    pub fn template(&self) -> &SimulationID {
        &self.template
    }

    pub fn owner(&self) -> NationId {
        self.owner
    }

    /// Put it in another nation's hands, as it stands: `handover` sees to all that goes with it.
    pub(super) fn set_owner(&mut self, owner: NationId) {
        self.owner = owner;
    }

    /// Have it belong to another settlement from now on.
    pub(super) fn set_settlement(&mut self, settlement: SettlementId) {
        self.seat = Seat::Settlement(settlement);
    }

    /// The settlement it belongs to; an outpost has none, nor has what stands next to one.
    pub fn settlement(&self) -> Option<SettlementId> {
        match self.seat {
            Seat::Settlement(settlement) => Some(settlement),
            Seat::Alone | Seat::Beside(_) => None,
        }
    }

    /// A lair of raiders' included.
    pub fn is_outpost(&self) -> bool {
        self.seat == Seat::Alone
    }

    /// What it has gathered; `None` for what is no lair.
    pub fn as_lair(&self) -> Option<&Lair> {
        self.lair.as_ref()
    }

    pub fn lair_mut(&mut self) -> Option<&mut Lair> {
        self.lair.as_mut()
    }

    /// The outpost it stands next to and works with, if it needs one.
    pub fn host(&self) -> Option<BuildingId> {
        match self.seat {
            Seat::Beside(outpost) => Some(outpost),
            Seat::Settlement(_) | Seat::Alone => None,
        }
    }

    pub fn position(&self) -> CubeCoords {
        self.position
    }

    pub fn health_points(&self) -> u16 {
        self.health_points
    }

    pub fn level(&self) -> u8 {
        self.level
    }

    /// Whether it is built at all: a building under its first construction makes and pays
    /// nothing. One being upgraded still works, at its current level.
    pub fn is_operating(&self) -> bool {
        self.level >= 1
    }

    pub fn works(&self) -> Option<&Works> {
        self.works.as_ref()
    }

    pub fn halted(&self) -> bool {
        self.halt.is_some()
    }

    pub fn halt(&self) -> Option<HaltCause> {
        self.halt
    }

    pub fn set_halt(&mut self, halt: Option<HaltCause>) {
        self.halt = halt;
    }

    pub fn switched_off(&self) -> bool {
        self.switched_off
    }

    /// Switch it on or off. Its works go on either way. Switched off, it wants for nothing: it is
    /// no longer halted.
    pub fn switch(&mut self, on: bool) {
        self.switched_off = !on;
        if !on {
            self.halt = None;
        }
    }

    /// Start the works towards its next level. Whether it may - its owner's order, a level left
    /// above it, no works already under way - is the command's to check.
    pub fn start_upgrade(&mut self, turns: u16) {
        debug_assert!(self.works.is_none(), "one level at a time");
        self.works = Some(Works::new(turns));
    }

    /// Give up the works under way: it stays at the level it has.
    pub fn drop_works(&mut self) {
        self.works = None;
    }

    /// Go up a level by itself, as a lair does.
    pub fn rise(&mut self) {
        self.level = self.level.saturating_add(1);
    }

    /// One turn of works. Returns whether they completed, which is when the level goes up.
    pub fn advance_works(&mut self) -> bool {
        if !self.works.as_mut().is_some_and(Works::advance) {
            return false;
        }
        self.works = None;
        self.level += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        hex_map::coordinates::OffsetCoords,
        simulation::{
            ids::{EntityIndex, NationId, SettlementId, SimulationID},
            resources::{Resource, ResourceQuantity},
        },
    };

    use super::{Building, BuildingLevel, BuildingTemplate, Works};

    fn level(turns: u16, metals: ResourceQuantity) -> BuildingLevel {
        BuildingLevel {
            cost: Default::default(),
            turns,
            maintenance: Default::default(),
            production: [(Resource::Metals, metals)].into(),
            housing: 0,
            stores: Default::default(),
            outpost: None,
            sprite: "mine".to_string(),
        }
    }

    fn mine(levels: Vec<BuildingLevel>) -> BuildingTemplate {
        BuildingTemplate::new(
            SimulationID::new_abstract_id("mine"),
            "mine".to_string(),
            Some(Resource::Metals),
            levels,
        )
    }

    fn ordered(turns: u16) -> Building {
        Building::order(
            SimulationID::new_abstract_id("mine"),
            NationId::from_index(0),
            SettlementId::from_index(0),
            OffsetCoords::new(1, 1).into(),
            turns,
        )
    }

    #[test]
    fn test_a_template_counts_its_levels_from_one() {
        let template = mine(vec![level(3, 5), level(4, 8)]);
        assert_eq!(template.max_level(), 2);
        assert_eq!(
            template.level(0),
            None,
            "a building being built has no level yet"
        );
        assert_eq!(template.level(1), Some(template.first_level()));
        assert_eq!(template.level(2).map(|level| level.turns), Some(4));
        assert_eq!(template.level(3), None);
        assert_eq!(template.deposit(), Some(Resource::Metals));
    }

    #[test]
    #[should_panic(expected = "from 1 to")]
    fn test_a_template_has_at_least_one_level() {
        mine(Vec::new());
    }

    #[test]
    #[should_panic(expected = "at least a turn")]
    fn test_a_level_takes_at_least_a_turn() {
        mine(vec![level(0, 5)]);
    }

    #[test]
    fn test_an_ordered_building_works_once_its_construction_is_done() {
        let mut building = ordered(2);
        assert_eq!(building.level(), 0);
        assert!(!building.is_operating());
        assert_eq!(building.works().map(Works::turns_left), Some(2));

        assert!(!building.advance_works(), "one turn of two");
        assert_eq!(building.works().map(Works::turns_left), Some(1));
        assert!(building.advance_works(), "and the last");
        assert_eq!(building.level(), 1);
        assert!(building.is_operating());
        assert_eq!(building.works(), None);
        assert!(!building.advance_works(), "nothing left to advance");
    }

    #[test]
    fn test_an_upgrading_building_keeps_working_at_its_level() {
        let mut building = ordered(1);
        building.advance_works();

        building.start_upgrade(3);
        assert_eq!(building.level(), 1);
        assert!(
            building.is_operating(),
            "it works at level 1 while it is raised to 2"
        );
        assert_eq!(
            building
                .works()
                .map(|works| (works.turns_left(), works.turns_total())),
            Some((3, 3))
        );
        for _ in 0..2 {
            assert!(!building.advance_works());
        }
        assert!(building.advance_works());
        assert_eq!(building.level(), 2);
    }
}

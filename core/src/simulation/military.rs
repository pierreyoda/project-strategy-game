use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    economy::{ConstructionCosts, MaintenanceCosts},
    ids::{HqUnitId, LeaderId, NationId, SimulationID, UnitId, WithSimulationID},
    properties::SimulationPropertyStorage,
    strength::{Damage, MAX_UNIT_COMPANIES, Recovery, Strength, StrengthOutcome},
};

/// What raising a unit asks of the settlement that does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recruitment {
    pub cost: ConstructionCosts,
    /// The people who leave the settlement to join it.
    pub people: u32,
    /// Turns it takes, at least 1.
    pub turns: u16,
}

/// Template of a military unit, as defined by a script.
#[derive(Debug)]
pub struct UnitTemplate {
    /// Must be a `SimulationID::Abstract`.
    id: SimulationID,
    r#type: String,
    /// What raising one asks; `None` when a nation only has those it starts with.
    recruitment: Option<Recruitment>,
    /// What one takes every turn: see `recruiting`.
    upkeep: MaintenanceCosts,
    /// What a nation has back of one it disbands.
    returned: ConstructionCosts,
    /// Movement points a unit of this template gets at the start of every turn.
    movement: u8,
    /// How far a unit of this template sees, in tiles.
    sight: u8,
    /// Companies a unit of this template is recruited with, from 1 to `MAX_UNIT_COMPANIES`.
    companies: u8,
    /// How its suppressed companies recover at the end of every turn.
    recovery: Recovery,
    attributes: SimulationPropertyStorage,
}

impl UnitTemplate {
    pub fn new(
        id: SimulationID,
        r#type: String,
        movement: u8,
        sight: u8,
        companies: u8,
        recovery: Recovery,
    ) -> Self {
        assert!(matches!(id, SimulationID::Abstract(_)));
        assert!((1..=MAX_UNIT_COMPANIES).contains(&companies));
        Self {
            id,
            r#type,
            recruitment: None,
            upkeep: MaintenanceCosts::new(),
            returned: ConstructionCosts::new(),
            movement,
            sight,
            companies,
            recovery,
            attributes: SimulationPropertyStorage::new(),
        }
    }

    /// The same, for a unit settlements raise.
    pub fn raised_for(mut self, recruitment: Recruitment) -> Self {
        assert!(
            recruitment.turns >= 1,
            "raising a unit takes at least a turn"
        );
        assert!(
            recruitment.cost.keys().all(|resource| resource.is_stored()),
            "electricity pays for nothing"
        );
        self.recruitment = Some(recruitment);
        self
    }

    /// The same, for a unit that takes `upkeep` every turn.
    pub fn kept_for(mut self, upkeep: MaintenanceCosts) -> Self {
        assert!(
            upkeep.keys().all(|resource| resource.is_stored()),
            "a unit draws no electricity"
        );
        self.upkeep = upkeep;
        self
    }

    /// The same, for a unit that leaves `returned` behind when it is disbanded.
    pub fn giving_back(mut self, returned: ConstructionCosts) -> Self {
        assert!(
            returned.keys().all(|resource| resource.is_stored()),
            "electricity is not kept"
        );
        self.returned = returned;
        self
    }

    pub fn r#type(&self) -> &str {
        &self.r#type
    }

    pub fn recruitment(&self) -> Option<&Recruitment> {
        self.recruitment.as_ref()
    }

    pub fn upkeep(&self) -> &MaintenanceCosts {
        &self.upkeep
    }

    pub fn returned(&self) -> &ConstructionCosts {
        &self.returned
    }

    /// Movement points per turn, whole ones.
    pub fn movement(&self) -> u8 {
        self.movement
    }

    pub fn sight(&self) -> u8 {
        self.sight
    }

    pub fn companies(&self) -> u8 {
        self.companies
    }

    pub fn recovery(&self) -> Recovery {
        self.recovery
    }

    pub fn attributes(&self) -> &SimulationPropertyStorage {
        &self.attributes
    }
}

impl WithSimulationID for UnitTemplate {
    fn id(&self) -> &SimulationID {
        &self.id
    }
}

/// A military unit.
#[derive(Debug)]
pub struct Unit {
    /// Template it was recruited from. Must be a `SimulationID::Abstract`.
    template: SimulationID,
    owner: NationId,
    position: CubeCoords,
    strength: Strength,
    /// Movement left this turn, in half points, refilled by `TurnPhase::Finalize`.
    movement_left: u8,
    /// Turns in a row it has ended out of its nation's supply, or unpaid: see `logistics`.
    turns_unsupplied: u8,
    /// Whether its upkeep could not be paid the last time the economy ran.
    unpaid: bool,
}

impl Unit {
    /// A unit of the template, at full strength.
    pub fn recruit(template: &UnitTemplate, owner: NationId, position: CubeCoords) -> Self {
        Self {
            template: template.id().clone(),
            owner,
            position,
            strength: Strength::full(template.companies()),
            movement_left: 0,
            turns_unsupplied: 0,
            unpaid: false,
        }
    }

    pub fn template(&self) -> &SimulationID {
        &self.template
    }

    pub fn owner(&self) -> NationId {
        self.owner
    }

    pub fn position(&self) -> CubeCoords {
        self.position
    }

    pub fn set_position(&mut self, position: CubeCoords) {
        self.position = position;
    }

    pub fn strength(&self) -> Strength {
        self.strength
    }

    pub fn strength_mut(&mut self) -> &mut Strength {
        &mut self.strength
    }

    /// What it can still spend this turn, in half points: see `movement::POINT`.
    pub fn movement_left(&self) -> u8 {
        self.movement_left
    }

    pub fn spend_movement(&mut self, half_points: u8) {
        self.movement_left = self.movement_left.saturating_sub(half_points);
    }

    pub fn refill_movement(&mut self, half_points: u8) {
        self.movement_left = half_points;
    }

    /// Turns in a row it has ended out of supply or unpaid, as of the last one: 0 for a unit that wants for
    /// nothing.
    pub fn turns_unsupplied(&self) -> u8 {
        self.turns_unsupplied
    }

    pub fn set_turns_unsupplied(&mut self, turns: u8) {
        self.turns_unsupplied = turns;
    }

    pub fn unpaid(&self) -> bool {
        self.unpaid
    }

    pub fn set_unpaid(&mut self, unpaid: bool) {
        self.unpaid = unpaid;
    }
}

/// Deal a blow to a unit: a unit destroyed by it is removed from the world, and its owner told.
/// `None` for a unit that does not exist.
pub fn damage_unit(
    world: &mut WorldMut<'_>,
    unit: UnitId,
    damage: Damage,
    events: &mut EventBuffer,
) -> Option<StrengthOutcome> {
    let outcome = world.unit_mut(unit)?.strength_mut().take(damage);
    if outcome == StrengthOutcome::Destroyed {
        let destroyed = world.remove_unit(unit)?;
        events.push(GameEvent::UnitDestroyed {
            unit,
            nation: destroyed.owner(),
            tile: world
                .world()
                .tile_index(destroyed.position())
                .unwrap_or_default(),
        });
    }
    Some(outcome)
}

/// Bring back the suppressed companies of every unit in supply, as its template says: at the end of a
/// turn.
pub fn recover_suppression(world: &mut WorldMut<'_>) {
    let recoveries = suppressed_units(world.world());
    for (id, recovery) in recoveries {
        if let Some(unit) = world.unit_mut(id) {
            unit.strength_mut().recover(recovery);
        }
    }
}

/// The units in supply with suppressed companies, and how each recovers. A unit whose template is
/// unknown recovers them all.
fn suppressed_units(world: &World) -> Vec<(UnitId, Recovery)> {
    world
        .units()
        .iter()
        .filter(|(_, unit)| unit.strength().suppressed() > 0 && unit.turns_unsupplied() == 0)
        .map(|(id, unit)| {
            let recovery = world
                .unit_template(unit.template())
                .map_or(Recovery::All, UnitTemplate::recovery);
            (id, recovery)
        })
        .collect()
}

/// A HeadQuarters military unit.
///
/// The chain of command is held by ID: a HQ owning its superior and its subordinates
/// would make the hierarchy a tree of boxes that cannot be rearranged.
#[derive(Debug)]
pub struct HqUnit {
    owner: NationId,
    position: CubeCoords,
    leader: Option<LeaderId>,
    superior: Option<HqUnitId>,
    subordinates: Vec<HqUnitId>,
    attributes: SimulationPropertyStorage,
    attached_units: Vec<UnitId>,
}

impl HqUnit {
    pub fn owner(&self) -> NationId {
        self.owner
    }

    pub fn position(&self) -> CubeCoords {
        self.position
    }

    pub fn leader(&self) -> Option<LeaderId> {
        self.leader
    }

    pub fn superior(&self) -> Option<HqUnitId> {
        self.superior
    }

    pub fn subordinates(&self) -> &[HqUnitId] {
        &self.subordinates
    }

    pub fn attributes(&self) -> &SimulationPropertyStorage {
        &self.attributes
    }

    pub fn attached_units(&self) -> &[UnitId] {
        &self.attached_units
    }
}

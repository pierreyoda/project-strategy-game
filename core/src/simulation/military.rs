use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    combat, conquest,
    economy::{ConstructionCosts, MaintenanceCosts},
    experience::{bonuses_of, movement_of},
    ids::{BuildingId, HqUnitId, LeaderId, NationId, SimulationID, UnitId, WithSimulationID},
    logistics, movement,
    properties::SimulationPropertyStorage,
    strength::{Damage, MAX_UNIT_COMPANIES, Recovery, Strength, StrengthOutcome},
    theatre::Truth,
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
#[derive(Clone, Debug)]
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
    /// How its suppressed companies recover at the start of every turn of its nation's.
    recovery: Recovery,
    /// What each active company makes of an attack, and of being attacked; nothing, and it does not attack.
    attack: u8,
    defence: u8,
    /// Whether it has armour, which counts for more on open ground: see `combat`.
    armored: bool,
    /// Whether it gets over mountains, which stop any other: see `movement`.
    climbs: bool,
    /// Whether it attacks the better for others of its kind next to its target: see `combat`.
    in_packs: bool,
    /// For one that does without supply, living off the land: how many suppressed companies it brings back every
    /// turn where its nation supplies nothing, for want of a place to rest.
    off_the_land: Option<u8>,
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
            attack: 0,
            defence: 0,
            armored: false,
            climbs: false,
            in_packs: false,
            off_the_land: None,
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

    /// The same, for a unit that fights, each of its active companies with so much.
    pub fn fighting(mut self, attack: u8, defence: u8) -> Self {
        self.attack = attack;
        self.defence = defence;
        self
    }

    /// The same, with armour.
    pub fn with_armor(mut self) -> Self {
        self.armored = true;
        self
    }

    /// The same, for a unit that gets over mountains.
    pub fn climbing(mut self) -> Self {
        self.climbs = true;
        self
    }

    /// The same, for a unit that hunts in packs.
    pub fn hunting_in_packs(mut self) -> Self {
        self.in_packs = true;
        self
    }

    /// The same, for a unit that lives off the land, and so brings back `recovered` companies a turn out of supply.
    pub fn living_off_the_land(mut self, recovered: u8) -> Self {
        self.off_the_land = Some(recovered);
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

    pub fn attack(&self) -> u8 {
        self.attack
    }

    pub fn defence(&self) -> u8 {
        self.defence
    }

    pub fn is_armored(&self) -> bool {
        self.armored
    }

    pub fn climbs(&self) -> bool {
        self.climbs
    }

    pub fn hunts_in_packs(&self) -> bool {
        self.in_packs
    }

    pub fn lives_off_the_land(&self) -> bool {
        self.off_the_land.is_some()
    }

    /// How its suppressed companies recover where its nation supplies it, or does not.
    pub fn recovery_when(&self, supplied: bool) -> Recovery {
        match self.off_the_land {
            Some(recovered) if !supplied => Recovery::UpTo(recovered),
            _ => self.recovery,
        }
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// Template it was recruited from. Must be a `SimulationID::Abstract`.
    template: SimulationID,
    owner: NationId,
    position: CubeCoords,
    strength: Strength,
    /// Movement left this turn, in half points, refilled as its nation's turn begins: see `begin_turn`.
    movement_left: u8,
    /// Turns in a row it has begun out of its nation's supply, or unpaid: see `logistics`.
    turns_unsupplied: u8,
    /// Whether its upkeep could not be paid the last time the economy ran.
    unpaid: bool,
    /// Whether it can still attack this turn.
    attack_left: bool,
    /// Whether one of its companies was replaced this turn.
    replaced: bool,
    /// Whether it moved or attacked since its nation's turn began, or was driven off since.
    acted: bool,
    /// Whether it attacked since then, even if it can again.
    fought: bool,
    /// Whether it spent the whole of a turn where it stands, without attacking.
    dug_in: bool,
    /// Whether it was driven off since a turn, anyone's, began.
    fallen_back: bool,
    /// The companies attacks cost it since then, those suppressed included.
    hurt: u8,
    /// The units that made those attacks, each once.
    assailants: Vec<UnitId>,
    /// What it learned so far: see `experience`.
    experience: u32,
    /// The lair it came out of, for a raider: it is gone with it.
    home: Option<BuildingId>,
    /// Whether it is of the raid its lair has under way, gathering or out: see `raiders::raids`.
    raiding: bool,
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
            attack_left: false,
            replaced: false,
            // it has yet to spend a turn there
            acted: true,
            fought: false,
            dug_in: false,
            fallen_back: false,
            hurt: 0,
            assailants: Vec::new(),
            experience: 0,
            home: None,
            raiding: false,
        }
    }

    /// The same, for a raider out of a lair.
    pub fn of_lair(mut self, lair: BuildingId) -> Self {
        self.home = Some(lair);
        self
    }

    /// The lair it came out of; `None` for what is no raider.
    pub fn home(&self) -> Option<BuildingId> {
        self.home
    }

    pub fn is_raiding(&self) -> bool {
        self.raiding
    }

    pub fn set_raiding(&mut self, raiding: bool) {
        self.raiding = raiding;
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

    /// Put it somewhere else, where it has yet to dig in.
    pub fn set_position(&mut self, position: CubeCoords) {
        self.position = position;
        self.act();
    }

    fn act(&mut self) {
        self.acted = true;
        self.dug_in = false;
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

    /// Give it what it has for a turn, so much movement and an attack: it is dug in if it did nothing with the
    /// last.
    pub fn start_turn(&mut self, half_points: u8) {
        self.movement_left = half_points;
        self.attack_left = true;
        self.replaced = false;
        self.dug_in = !self.acted;
        self.acted = false;
        self.fought = false;
    }

    /// Whether it has made the attack it has every turn.
    pub fn has_attacked(&self) -> bool {
        !self.attack_left
    }

    /// Have it attack, and `again` if it can once more. Either way it moves no more this turn.
    pub fn spend_attack(&mut self, again: bool) {
        self.attack_left = again;
        self.movement_left = 0;
        self.fought = true;
        self.act();
    }

    /// Whether it attacked since its nation's turn began, even if it can again.
    pub fn fought(&self) -> bool {
        self.fought
    }

    /// Whether it has had the company it can have replaced every turn.
    pub fn had_one_replaced(&self) -> bool {
        self.replaced
    }

    /// Replace one of its lost companies.
    pub fn replace_company(&mut self) {
        self.replaced = self.strength.replace();
    }

    /// Whether it dug in over a whole turn. Experience may have a unit do it sooner: see `experience::is_dug_in`.
    pub fn is_dug_in(&self) -> bool {
        self.dug_in
    }

    /// Drive it off to another tile. It holds no ground until a new turn begins.
    pub fn fall_back(&mut self, position: CubeCoords) {
        self.set_position(position);
        self.fallen_back = true;
    }

    pub fn has_fallen_back(&self) -> bool {
        self.fallen_back
    }

    /// The companies attacks cost it since a turn, anyone's, began: those lost and those suppressed.
    pub fn hurt(&self) -> u8 {
        self.hurt
    }

    pub fn wear(&mut self, companies: u8) {
        self.hurt = self.hurt.saturating_add(companies);
    }

    /// Those who attacked it since a turn, anyone's, began.
    pub fn assailants(&self) -> &[UnitId] {
        &self.assailants
    }

    pub fn attacked_by(&mut self, unit: UnitId) {
        if !self.assailants.contains(&unit) {
            self.assailants.push(unit);
        }
    }

    pub fn experience(&self) -> u32 {
        self.experience
    }

    pub fn set_experience(&mut self, experience: u32) {
        self.experience = experience;
    }

    /// Have what attacks did to it this turn weigh on it no longer.
    fn regroup(&mut self) {
        self.hurt = 0;
        self.assailants.clear();
        self.fallen_back = false;
    }

    /// Turns in a row it has begun out of supply or unpaid, as of the last one: 0 for a unit that wants for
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

/// Open a nation's turn for its units: count the turns each has gone without supply and what comes of it,
/// ready it for the turn, bring back its suppressed companies, and take what it stands on.
///
/// Each nation's own, right before it plays, and not one time for all: what a rival did to a unit since its
/// last turn is made good, or not, before it is asked for anything, whichever of the two plays first. The
/// supply of the nation is taken to have been worked out by then.
pub fn begin_turn(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    regroup(world);
    if let Some(nation) = world.nation_mut(nation) {
        nation.attacks_suffered_mut().turn_begins();
        nation.losses_mut().turn_begins();
    }
    logistics::count_turns_unsupplied(world, nation);
    combat::wear_unsupplied(world, nation, events);
    ready(world, nation);
    recover_suppression(world, nation);
    // whoever was too weak to take what they stand on may not be any more
    let units: Vec<UnitId> = units_of(world.world(), nation).map(|(id, _)| id).collect();
    for unit in units {
        conquest::take_ground(world, unit, events);
    }
}

/// Have everyone's units regroup: what attacks did in one turn weighs on them for that turn alone.
fn regroup(world: &mut WorldMut<'_>) {
    let units = world.world().units().iter();
    let shaken: Vec<UnitId> = units
        .filter(|(_, unit)| {
            unit.hurt() > 0 || unit.has_fallen_back() || !unit.assailants().is_empty()
        })
        .map(|(id, _)| id)
        .collect();
    for id in shaken {
        if let Some(unit) = world.unit_mut(id) {
            unit.regroup();
        }
    }
}

/// Give a nation's units what they have for a turn, less movement to one out of supply for a while.
pub fn ready(world: &mut WorldMut<'_>, nation: NationId) {
    let state = world.world();
    let readied: Vec<(UnitId, u8)> = units_of(state, nation)
        .map(|(id, unit)| {
            let movement = movement_of(&Truth(state), unit);
            let points = logistics::movement_supplied(movement, unit.turns_unsupplied());
            (id, points.saturating_mul(movement::POINT))
        })
        .collect();
    for (id, movement) in readied {
        if let Some(unit) = world.unit_mut(id) {
            unit.start_turn(movement);
        }
    }
}

/// Bring back the suppressed companies of a nation's units in supply, as their templates and experience say.
fn recover_suppression(world: &mut WorldMut<'_>, nation: NationId) {
    for (id, recovery) in recovering_units(world.world(), nation) {
        if let Some(unit) = world.unit_mut(id) {
            unit.strength_mut().recover(recovery);
        }
    }
}

/// The units of a nation in supply with suppressed companies, and how each recovers. A unit whose template
/// is unknown recovers them all. One that lives off the land never counts a turn without supply, but rests
/// better where there is some.
fn recovering_units(world: &World, nation: NationId) -> Vec<(UnitId, Recovery)> {
    units_of(world, nation)
        .filter(|(_, unit)| unit.strength().suppressed() > 0 && unit.turns_unsupplied() == 0)
        .map(|(id, unit)| {
            let template = world.unit_template(unit.template());
            let supplied = world.supplies(nation, unit.position());
            let recovery = template.map(|template| template.recovery_when(supplied));
            let recovery = match recovery.unwrap_or(Recovery::All) {
                Recovery::UpTo(companies) => {
                    let more = bonuses_of(&Truth(world), unit).recovery;
                    Recovery::UpTo(companies.saturating_add(more))
                }
                Recovery::All => Recovery::All,
            };
            (id, recovery)
        })
        .collect()
}

fn units_of(world: &World, nation: NationId) -> impl Iterator<Item = (UnitId, &Unit)> {
    world
        .units()
        .iter()
        .filter(move |(_, unit)| unit.owner() == nation)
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

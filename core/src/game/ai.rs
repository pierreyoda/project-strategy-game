//! The slot a nation's AI plays it through.
//!
//! Scaffolding, deliberately: `StubAiController` plans nothing. What matters at this stage is the
//! shape of the thing, because it is the shape that keeps the AI honest.
//!
//! A controller is handed a **read-only, fog-filtered** `NationView` and returns `GameCommand`s. It
//! cannot reach the world, so it cannot write to it, so it cannot see what its nation should not
//! see nor break a rule the player is held to. Its commands go through `commands::apply` like
//! anyone else's, and a command it gets wrong comes back as a `CommandRejected` event rather than
//! as a silent corruption of the world.
//!
//! The scripted controller of the `scripting` crate plugs in here, and nothing else in the loop
//! changes.
//!
//! **NB** A controller is not only for the nations nobody plays. A human nation will have parts of
//! it played by one too: automation the player hands units over to, or a disloyal general acting on
//! their own. What keeps a controller honest holds the same there - a view of what the nation knows,
//! orders judged as the nation's - and its `Charge` says which part it was handed. What does not exist yet is
//! the slot: `ControllerSlot` is one per nation, `Human` *or* `Ai`, and only AI nations get a planning phase.
//! See D9 in `docs/architecture/scripting.md`.

use std::fmt::Debug;

use crate::{
    game::{
        GameTurnScalar,
        charge::{Charge, WHOLE_NATION},
        commands::GameCommand,
        events::GameEvent,
        rng::GameRng,
        state::World,
        turn::StepBudget,
    },
    hex_map::{coordinates::CubeCoords, terrain::TerrainKind, vegetation::Vegetation},
    simulation::{
        buildings::{Building, BuildingTemplate},
        combat::{self, AttackRefusal, Attacked, Forecast, Shortage},
        conquest::LostSettlement,
        districts::{self, District, DistrictTerms},
        economy::{self, ConstructionCosts, NationForecast},
        effects::Effects,
        experience::Tiers,
        fog::TileVisibility,
        ids::{BuildingId, DepositId, EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        incidents::{Waiting, consequences::Consequence},
        market::Market,
        memory::Memory,
        military::{Unit, UnitTemplate},
        movement::{self, Reachable},
        nations::Nation,
        outposts,
        people::leaders::Leader,
        raiders::{
            self, LairLevel, Side,
            raids::{self, Leave, Mark, RaidAhead},
            truces,
        },
        recruiting::{self, Replacement},
        research::{Research, Technologies, Unlock},
        resources::{ResourceDataStorage, ResourceDeposit},
        roads::{
            Exits,
            planning::{self, RoadSurvey},
            works::RoadWorks,
        },
        settlements::{Settlement, SettlementLevel, SettlementStage},
        storage::{self, Storage},
        theatre::KnownTo,
    },
};

/// What one nation is allowed to know of the world, and what of it is a controller's to command: all of it,
/// unless it is `for_charge`.
///
/// Borrowed for the duration of a planning step, so a controller cannot squirrel it away and read
/// it later, after the world moved on.
#[derive(Debug)]
pub struct NationView<'a> {
    world: &'a World,
    nation: NationId,
    charge: &'a Charge,
    step: u32,
}

impl<'a> NationView<'a> {
    pub fn new(world: &'a World, nation: NationId) -> Self {
        Self {
            world,
            nation,
            charge: &WHOLE_NATION,
            step: 1,
        }
    }

    /// What a controller that asked to go on is shown: the world as its orders so far left it.
    pub fn at_step(self, step: u32) -> Self {
        Self { step, ..self }
    }

    /// What a controller of part of the nation is shown: all that the nation knows, but as its own only what
    /// is in its charge.
    pub fn for_charge(self, charge: &'a Charge) -> Self {
        Self { charge, ..self }
    }

    /// How many times this nation's controller has planned this turn, this one included.
    pub fn step(&self) -> u32 {
        self.step
    }

    pub fn nation(&self) -> NationId {
        self.nation
    }

    pub fn turn(&self) -> crate::game::GameTurnScalar {
        self.world.turn()
    }

    pub fn shape(&self) -> crate::hex_map::shape::RectangularHexMapShape {
        self.world.shape()
    }

    /// What this nation knows of a tile.
    pub fn visibility(&self, coords: crate::hex_map::coordinates::CubeCoords) -> TileVisibility {
        let Some(index) = self.world.tile_index(coords) else {
            return TileVisibility::Unexplored;
        };
        self.world
            .fog_of(self.nation)
            .map_or(TileVisibility::Unexplored, |fog| {
                fog.visibility(index as usize)
            })
    }

    /// The ground of a tile, or `None` while this nation has never explored it.
    ///
    /// Fogged ground is known: terrain does not move, so what was seen once still holds.
    pub fn terrain(&self, coords: CubeCoords) -> Option<TerrainKind> {
        if self.visibility(coords) == TileVisibility::Unexplored {
            return None;
        }
        self.world.tile(coords).map(|tile| tile.natural().terrain())
    }

    /// What grows on a tile, or `None` while this nation has never explored it. Known once seen,
    /// like the terrain.
    pub fn vegetation(&self, coords: CubeCoords) -> Option<Vegetation> {
        if self.visibility(coords) == TileVisibility::Unexplored {
            return None;
        }
        self.world
            .tile(coords)
            .map(|tile| tile.natural().vegetation())
    }

    /// Whose land a tile is, or `None` for nobody's and while this nation has never explored it. Known
    /// once seen, like the projection's.
    pub fn owner(&self, coords: CubeCoords) -> Option<NationId> {
        if self.visibility(coords) == TileVisibility::Unexplored {
            return None;
        }
        self.world
            .tile(coords)
            .and_then(|tile| tile.artificial().owner())
    }

    /// Whether this nation's supply reaches a tile it has explored: beyond, it would tell land from
    /// water. How far a rival's does is not its to know.
    pub fn supplied(&self, coords: CubeCoords) -> bool {
        self.visibility(coords) != TileVisibility::Unexplored
            && self.world.supplies(self.nation, coords)
    }

    /// Whether this nation can place an outpost on a tile, its price aside: the rule its order will
    /// be judged by.
    pub fn takes_outpost(&self, coords: CubeCoords) -> bool {
        outposts::site_refusal(self.world, self.nation, coords).is_none()
    }

    /// Where this nation can place a building that goes with an outpost, its price aside: next to one of its
    /// own, by the rule its order will be judged by. Nowhere for any other building.
    pub fn sites_beside(&self, template: &BuildingTemplate) -> Vec<CubeCoords> {
        outposts::sites_beside(self.world, self.nation, template)
            .into_iter()
            .filter_map(|index| self.world.tile_coords(index))
            .collect()
    }

    /// The most this nation can hold of the resources there is only so much room for.
    pub fn storage(&self) -> Storage {
        storage::limits_of(self.world, self.nation)
    }

    /// The market as this nation has it, if there is one: its own prices, and nobody else's.
    pub fn market(&self) -> Option<Market> {
        Market::of(self.world, self.nation)
    }

    /// What this nation's next outpost costs on top of its template's price, or why it cannot have
    /// one: the terms its order will be judged by.
    pub fn outpost_surcharge(&self) -> Result<ConstructionCosts, String> {
        self.world.outpost_surcharge(self.nation)
    }

    /// The roads and streets out of a tile, none on one this nation has never explored: they show on its
    /// map.
    pub fn exits(&self, coords: CubeCoords) -> Exits {
        if self.visibility(coords) == TileVisibility::Unexplored {
            return 0;
        }
        self.world
            .tile(coords)
            .map_or(0, |tile| tile.artificial().exits())
    }

    /// What this nation knows of the ground for laying roads, by which its orders will be judged. `None`
    /// in a scenario without any to lay.
    pub fn road_survey(&self) -> Option<RoadSurvey> {
        RoadSurvey::of(self.world, self.nation)
    }

    /// The roads this nation is laying, with the turns each has left.
    pub fn road_works(&self) -> Vec<(&RoadWorks, u16)> {
        let nation = self.world.nations().get(self.nation);
        nation
            .map_or(&[][..], |nation| nation.road_works())
            .iter()
            .zip(planning::turns_left(self.world, self.nation))
            .collect()
    }

    /// Where one of this nation's units can get to this turn, by the very rules its move order
    /// will be judged by. `None` for a unit it does not own.
    ///
    /// Built for this nation, like everything else here: unexplored ground counts as impassable.
    pub fn reachable(&self, unit: UnitId) -> Option<Reachable> {
        let is_ours = self.charge.units.has(unit);
        is_ours.then(|| movement::reachable(self.world, self.nation, unit))?
    }

    /// This nation's own units.
    pub fn own_units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.units_of_the_nation()
            .filter(|&(id, _)| self.charge.units.has(id))
    }

    /// Those it has as well, but which are in someone else's charge.
    pub fn fellow_units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.units_of_the_nation()
            .filter(|&(id, _)| !self.charge.units.has(id))
    }

    fn units_of_the_nation(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        let units = self.world.units().iter();
        units.filter(|(_, unit)| unit.owner() == self.nation)
    }

    /// What came of the attacks on this nation's units since its last turn, a unit after the other.
    pub fn units_attacked(&self) -> &[Attacked] {
        self.world
            .nations()
            .get(self.nation)
            .map_or(&[], |nation| nation.attacks_suffered().told())
    }

    /// The settlements this nation lost since its last turn, but for those it has back.
    pub fn settlements_lost(&self) -> impl Iterator<Item = &LostSettlement> {
        let nation = self.world.nations().get(self.nation);
        let lost = nation.map_or(&[][..], |nation| nation.losses().told());
        lost.iter().filter(|lost| {
            let mut kept = self.settlements_of_the_nation();
            kept.all(|(id, _)| id != lost.settlement)
        })
    }

    /// Whether a nation is out of the game, which everyone is told of.
    pub fn has_fallen(&self, nation: NationId) -> bool {
        let nation = self.world.nations().get(nation);
        nation.is_some_and(Nation::has_fallen)
    }

    /// The settlements of the others on ground this nation explored, as its map shows them: whose each is now,
    /// for one never goes anywhere.
    pub fn known_foreign_settlements(&self) -> impl Iterator<Item = (SettlementId, &Settlement)> {
        self.world.settlements().iter().filter(|(_, seat)| {
            seat.owner() != self.nation
                && self.visibility(seat.position()) != TileVisibility::Unexplored
        })
    }

    /// Their outposts, likewise.
    pub fn known_foreign_outposts(&self) -> impl Iterator<Item = (BuildingId, &Building)> {
        self.world.buildings().iter().filter(|(_, building)| {
            building.is_outpost()
                && building.owner() != self.nation
                && self.visibility(building.position()) != TileVisibility::Unexplored
        })
    }

    /// The raids there are against this nation, which it is always told of.
    pub fn raids_on_us(&self) -> impl Iterator<Item = RaidAhead> {
        raids::told_to(self.world, self.nation)
    }

    /// What a nation is called; "" for one there is not.
    pub fn name_of(&self, nation: NationId) -> &'a str {
        let nation = self.world.nations().get(nation);
        nation.map_or("", |nation| nation.name())
    }

    /// Whether a nation is a side of raiders, which everyone can tell.
    pub fn are_raiders(&self, nation: NationId) -> bool {
        raiders::are_raiders(self.world, nation)
    }

    /// The name this nation is defined by, "bandits" for instance.
    pub fn own_definition(&self) -> Option<&'a str> {
        self.definition_of(self.nation)
    }

    /// The name a nation is defined by.
    pub fn definition_of(&self, nation: NationId) -> Option<&'a str> {
        let nation = self.world.nations().get(nation)?;
        Some(nation.definition().name())
    }

    /// The raiders that leave this nation alone, each for how many turns still, this one included.
    pub fn truces(&self) -> impl Iterator<Item = (NationId, GameTurnScalar)> {
        truces::truces_of(self.world, self.nation)
    }

    /// The nations this one was paid to leave alone: none, for anyone but raiders.
    pub fn paid_by(&self) -> Vec<NationId> {
        let nations = self.world.nations().iter();
        let nations = nations.map(|(id, _)| id);
        nations
            .filter(|&nation| truces::left(self.world, self.nation, nation).is_some())
            .collect()
    }

    /// What the scenario makes of this nation as a side of raiders, if it is one.
    pub fn raider_side(&self) -> Option<&'a Side> {
        raiders::side_of(self.world, self.nation)
    }

    /// Its lairs, with what the level of each is for its raiders: none, for anyone else.
    pub fn own_lairs(&self) -> impl Iterator<Item = (BuildingId, &'a Building, &'a LairLevel)> {
        let world = self.world;
        let lairs = raiders::lairs::lairs_of(world, self.nation);
        lairs.filter_map(|(id, lair)| Some((id, lair, raiders::lairs::level_of(world, lair)?)))
    }

    /// All there is for it to raid, as its spies tell it: nothing, for anyone else.
    pub fn marks(&self) -> Vec<Mark<'a>> {
        match self.are_raiders(self.nation) {
            true => raids::marks_for(self.world, self.nation),
            false => Vec::new(),
        }
    }

    /// What one of its raiders is free to do; `None` for one of no lair, and for anyone else's.
    pub fn leave_of(&self, unit: UnitId) -> Option<Leave> {
        let unit = self.world.units().get(unit)?;
        unit.home().filter(|_| unit.owner() == self.nation)?;
        Some(raids::leave_of(self.world, unit))
    }

    /// The field its units move and fight on, as it knows it: what a plan starts from.
    pub fn theatre(&self) -> KnownTo<'a> {
        KnownTo {
            world: self.world,
            nation: self.nation,
        }
    }

    /// The enemies next to one of this nation's units, with what would come of attacking each, by the very
    /// figures its order will be fought by, or why it cannot.
    pub fn targets_of(&self, unit: UnitId) -> Vec<(UnitId, Result<Forecast, AttackRefusal>)> {
        if !self.charge.units.has(unit) {
            return Vec::new();
        }
        combat::targets_of(self.world, self.nation, unit)
    }

    /// What replacing one of the companies a unit of this nation's lost takes, if it can be.
    pub fn replacement_for(&self, id: UnitId) -> Option<Replacement> {
        let unit = self.world.units().get(id)?;
        (unit.owner() == self.nation && self.charge.units.has(id))
            .then(|| recruiting::replacement_for(self.world, unit).ok())
            .flatten()
    }

    /// This nation's own settlements.
    pub fn own_settlements(&self) -> impl Iterator<Item = (SettlementId, &Settlement)> {
        self.settlements_of_the_nation()
            .filter(|&(id, _)| self.charge.settlements.has(id))
    }

    /// Those it has as well, but which are in someone else's charge.
    pub fn fellow_settlements(&self) -> impl Iterator<Item = (SettlementId, &Settlement)> {
        self.settlements_of_the_nation()
            .filter(|&(id, _)| !self.charge.settlements.has(id))
    }

    fn settlements_of_the_nation(&self) -> impl Iterator<Item = (SettlementId, &Settlement)> {
        let settlements = self.world.settlements().iter();
        settlements.filter(|(_, settlement)| settlement.owner() == self.nation)
    }

    /// The districts of one of this nation's settlements, with their tiles, those being laid out
    /// included: none for a rival's.
    pub fn districts_of(&self, settlement: SettlementId) -> Vec<(CubeCoords, &District)> {
        if !self.owns(settlement) {
            return Vec::new();
        }
        self.world.districts_of(settlement)
    }

    /// The tiles one of this nation's settlements could lay its next district out on, its terms aside:
    /// none for a rival's.
    pub fn district_sites(&self, settlement: SettlementId) -> Vec<CubeCoords> {
        if !self.owns(settlement) {
            return Vec::new();
        }
        districts::sites_of(self.world, settlement)
    }

    /// What one of this nation's settlements' next district costs and takes, by the scenario's
    /// rules, or why it cannot have one: the terms its order will be judged by. `None` for a
    /// rival's.
    pub fn district_terms(
        &self,
        settlement: SettlementId,
    ) -> Option<Result<DistrictTerms, String>> {
        self.owns(settlement)
            .then(|| self.world.district_terms(settlement))
    }

    /// The level one of this nation's settlements was raised to, and the stage it is raised to next with
    /// what that takes: as it has them. `None` for a rival's, and past the last.
    pub fn settlement_level(&self, settlement: SettlementId) -> Option<SettlementLevel> {
        self.owns(settlement)
            .then(|| self.world.settlement_level(settlement))?
    }

    pub fn next_settlement_level(
        &self,
        settlement: SettlementId,
    ) -> Option<(SettlementStage, SettlementLevel)> {
        self.owns(settlement)
            .then(|| self.world.next_settlement_level(settlement))?
    }

    /// The people each district of one of this nation's settlements houses: none for a rival's.
    pub fn district_housing(&self, settlement: SettlementId) -> u32 {
        if !self.owns(settlement) {
            return 0;
        }
        self.world.district_housing(settlement)
    }

    /// The people one of this nation's settlements can raise units out of; `None` for a rival's, and at a
    /// level that raises none.
    pub fn recruits_in(&self, settlement: SettlementId) -> Option<u32> {
        self.owns(settlement)
            .then(|| recruiting::recruits_in(self.world, settlement))?
    }

    /// Who runs one of this nation's settlements, if anyone does. A rival's is not its to know.
    pub fn mayor_of(&self, settlement: SettlementId) -> Option<&Leader> {
        self.owns(settlement)
            .then(|| self.world.mayor_of(settlement))?
    }

    /// Everything that moves the figures of one of this nation's settlements: nothing it knows of, for a
    /// rival's.
    pub fn effects_on(&self, settlement: SettlementId) -> Effects {
        if !self.owns(settlement) {
            return Effects::default();
        }
        self.world.effects_on(settlement)
    }

    /// Likewise, of everything it has.
    pub fn effects_across(&self) -> Effects {
        self.world.effects_across(self.nation)
    }

    /// What there is to research: the game's rules, which every nation knows.
    pub fn technologies(&self) -> &Technologies {
        self.world.technologies()
    }

    /// What this nation knows and learns. A rival's is not its to know.
    pub fn research(&self) -> Option<&Research> {
        let nation = self.world.nations().get(self.nation)?;
        Some(nation.research())
    }

    /// What happened to this nation and waits for its answer, each with what comes of every option as things stand:
    /// what its player is shown. Nothing, for whoever plays but a part of it.
    pub fn waiting_events(&self) -> Vec<(&Waiting, Vec<Vec<Consequence>>)> {
        let nation = self.world.nations().get(self.nation);
        let nation = nation.filter(|_| self.charge.runs_the_nation());
        let waiting = nation.map_or(&[][..], |nation| nation.incidents().waiting());
        let waiting = waiting.iter();
        waiting
            .map(|event| (event, event.foreseen(self.world, self.nation)))
            .collect()
    }

    /// What its events asked to remember. A rival's is not its to know, like all that happens to it.
    pub fn events_memory(&self) -> Option<&Memory> {
        let nation = self.world.nations().get(self.nation)?;
        Some(nation.incidents().memory())
    }

    /// The highest level this nation can raise a building of `template` to: 0 for one it cannot build at all.
    pub fn unlocked_level(&self, template: &BuildingTemplate) -> u8 {
        self.world.unlocked_level(self.nation, template)
    }

    /// Whether no technology is missing for it to raise units of a template.
    pub fn unlocks_unit(&self, template: &SimulationID) -> bool {
        let template = template.clone();
        let unlock = Unlock::Unit { template };
        self.world.locked_behind(self.nation, &unlock).is_none()
    }

    fn owns(&self, id: SettlementId) -> bool {
        let settlement = self.world.settlements().get(id);
        settlement.is_some_and(|settlement| settlement.owner() == self.nation)
            && self.charge.settlements.has(id)
    }

    /// This nation's own buildings, its works under way included.
    pub fn own_buildings(&self) -> impl Iterator<Item = (BuildingId, &Building)> {
        self.world.buildings().iter().filter(move |(_, building)| {
            building.owner() == self.nation && self.charge.has_building_of(building.settlement())
        })
    }

    /// The tiles this nation owns: its own land, known to it whether it is watching or not.
    pub fn territory(&self) -> impl Iterator<Item = CubeCoords> + '_ {
        let world = self.world;
        (0..world.tiles_count() as u32)
            .filter_map(move |index| world.tile_coords(index))
            .filter(move |&coords| {
                world
                    .tile(coords)
                    .is_some_and(|tile| tile.artificial().owner() == Some(self.nation))
            })
    }

    /// The deposits this nation knows of: those on the tiles it has explored, like the projection's.
    pub fn known_deposits(&self) -> impl Iterator<Item = (DepositId, &ResourceDeposit)> {
        self.world.deposits().iter().filter(move |(_, deposit)| {
            self.visibility(deposit.position()) != TileVisibility::Unexplored
        })
    }

    /// What this nation holds and earns. A rival's stockpile is not its to know.
    pub fn stockpile(&self) -> Option<&ResourceDataStorage> {
        self.world
            .nations()
            .get(self.nation)
            .map(|nation| nation.resources())
    }

    /// What each of this nation's stockpiles gains and loses next turn, its people and buildings
    /// included, what its electricity comes to, and what becomes of its people: the figures its
    /// player is shown (see `economy::forecast`).
    pub fn forecast(&self) -> NationForecast {
        economy::forecast(self.world, self.nation)
    }

    /// The game's building templates: its rules, which every nation knows. Not the lairs of raiders, which nobody
    /// orders.
    pub fn building_templates(&self) -> impl Iterator<Item = (&SimulationID, &BuildingTemplate)> {
        let rules = self.world.raider_rules();
        let templates = self.world.building_templates();
        templates.filter(move |(id, _)| !rules.is_some_and(|rules| rules.is_lair(id)))
    }

    /// The game's unit templates, likewise.
    pub fn unit_templates(&self) -> impl Iterator<Item = (&SimulationID, &UnitTemplate)> {
        self.world.unit_templates()
    }

    /// The tiers of experience units go through, likewise.
    pub fn tiers(&self) -> &Tiers {
        self.world.tiers()
    }

    /// What becomes of a unit out of supply, in a game with combat: its rules, likewise.
    pub fn shortage(&self) -> Option<Shortage> {
        self.world.combat_rules().map(|rules| rules.shortage)
    }

    /// Foreign units standing on a tile this nation is watching right now.
    ///
    /// Fogged tiles are left out on purpose: what was there last time it was looked at is not what
    /// is there now, and an AI that plans against stale positions should have to say so explicitly.
    pub fn visible_foreign_units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.world.units().iter().filter(move |(_, unit)| {
            unit.owner() != self.nation
                && self.visibility(unit.position()) == TileVisibility::Visible
        })
    }

    /// Read-only access to the whole world.
    ///
    /// **NB** This is the escape hatch fog exists to prevent: it is here for debugging tooling and
    /// for an "omniscient" difficulty setting, and a controller reaching for it is cheating.
    pub fn world_unfiltered(&self) -> &World {
        self.world
    }
}

/// How many times a controller may plan in a turn. No plan comes near it: it is there for one that would never
/// be done, and the turn with it.
pub const MAX_PLANNING_STEPS: u32 = 100;

/// Plans for a nation: the whole of its turn for an AI nation, and - once a human nation can hand
/// some of it over - the part it was handed.
pub trait NationController: Debug {
    /// What this controller is, for logs and for the turn's progress report.
    fn name(&self) -> &str;

    /// What it commands: its orders for anything else are refused, and its views show nothing else as its own.
    fn charge(&self) -> &Charge {
        &WHOLE_NATION
    }

    /// Plan, within the step's budget.
    ///
    /// Returning fewer commands than the nation could issue is fine: a controller that needs more
    /// than one step says so with `needs_more_steps`, and is called again with a fresh budget. Its orders
    /// are carried out in between, and what they let its nation see is in the next view: that is how it
    /// waits for the outcome of an attack before it orders another.
    fn plan(&mut self, view: &NationView<'_>, budget: StepBudget) -> Vec<GameCommand>;

    /// Whether this controller wants another step before the phase moves on. It gets `MAX_PLANNING_STEPS` of
    /// them at most, and no other once all it ordered was refused: it would order the same again.
    fn needs_more_steps(&self) -> bool {
        false
    }

    /// What came of the orders it just gave, as they were carried out: its nation was there for all of it.
    fn hear(&mut self, _events: &[GameEvent]) {}

    /// What the controller has to say since it was last asked.
    ///
    /// Drained after every `plan` into `GameEvent::ControllerLog`s, so that a controller's
    /// diagnostics - a script's `print`, an error it ran into - reach the client rather than a
    /// console nobody reads. Whether the player gets to read them is the client's call.
    fn take_log(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// The scaffold: a nation that does nothing at all.
///
/// It carries its own RNG stream so that the day it starts drawing numbers, it cannot shift any
/// other subsystem's stream by doing so.
#[derive(Debug)]
pub struct StubAiController {
    rng: GameRng,
}

impl StubAiController {
    pub fn new(rng: GameRng) -> Self {
        Self { rng }
    }

    /// Its own random stream, for whatever eventually plans with it.
    pub fn rng_mut(&mut self) -> &mut GameRng {
        &mut self.rng
    }
}

impl NationController for StubAiController {
    fn name(&self) -> &str {
        "stub"
    }

    fn plan(&mut self, _view: &NationView<'_>, _budget: StepBudget) -> Vec<GameCommand> {
        // TODO: this is where the AI goes. Everything it will need is already in `view`, and
        // everything it may do is already a `GameCommand`.
        Vec::new()
    }
}

/// Who plays a nation.
///
/// One slot per nation, for now: a human nation's automation and its disloyal generals will need
/// controllers *alongside* its `Human` slot, each with the units in its charge (see the module's NB).
#[derive(Debug)]
pub enum ControllerSlot {
    /// A person: their commands arrive from the client, so there is nothing to plan here.
    Human,
    Ai(Box<dyn NationController>),
}

impl ControllerSlot {
    pub fn is_ai(&self) -> bool {
        matches!(self, Self::Ai(_))
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Human => "human",
            Self::Ai(controller) => controller.name(),
        }
    }
}

/// The stub controller for a nation, seeded off the playthrough's seed.
pub fn stub_ai_for(seed: crate::game::rng::GameSeed, nation: NationId) -> ControllerSlot {
    use crate::game::rng::RngPurpose;
    debug_assert!(nation.index() <= NationId::MAX_INDEX);
    ControllerSlot::Ai(Box::new(StubAiController::new(GameRng::new(
        seed,
        RngPurpose::Ai(nation),
    ))))
}

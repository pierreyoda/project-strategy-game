//! The façade the client holds: one session, one world, one turn loop.
//!
//! Everything the WASM bridge can do, it does here. The bridge owns a `GameSession` and nothing
//! else - no reference into the world, no entity handle - which is what keeps the boundary a
//! command/event/buffer boundary rather than an object graph.

use std::{collections::BTreeMap, fmt};

use crate::{
    game::{
        GameTurnScalar,
        ai::{ControllerSlot, MAX_PLANNING_STEPS, NationView},
        charge::Charge,
        commands::{self, CommandRejection, GameCommand},
        events::{EventBuffer, GameEvent},
        journal::{ChangeJournal, StateVersion},
        projection::{self, Projection, Viewer, WorldSnapshot},
        rng::GameSeed,
        state::{Outcome, World, WorldMut},
        turn::{StepBudget, TurnPhase, TurnProgress, TurnState},
    },
    simulation::{
        economy,
        effects::Stat,
        ids::{BuildingId, EntityIndex, NationId},
        incidents::{running::run_incidents, table::Happening},
        logistics, market, military,
        nations::Nation,
        outposts,
        people::rules::Outlook,
        raiders::lairs,
        recruiting,
        research::run_research,
        resources::ResourceDataStore,
        roads::{self, works::run_road_works},
        storage,
    },
};

/// How far a settlement watches around itself, unless something moves it.
const SETTLEMENT_SIGHT: u32 = 2;

/// One playthrough.
#[derive(Debug)]
pub struct GameSession {
    world: World,
    journal: ChangeJournal,
    events: EventBuffer,
    seed: GameSeed,
    /// The nation this client plays. Orders are only taken from it.
    local_player: NationId,
    controllers: BTreeMap<NationId, ControllerSlot>,
    /// Every accepted command, in order: `seed + command log` replays the playthrough exactly.
    command_log: Vec<LoggedCommand>,
    /// The resolution in progress, if any.
    turn_state: Option<TurnState>,
    /// What becomes of everyone's people in the turn being resolved, as its economy phase was
    /// forecast right before it ran: its population phase does as it says.
    outlooks: Vec<Outlook>,
    /// What happened since the last turn that may set scripted events off, while its events phase runs.
    happened: Vec<Happening>,
}

/// Why a turn cannot be ended as things stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnRefusal {
    /// One nation is left: there is no next turn.
    GameOver,
    /// The player left more switched on than there is electricity for: these buildings would go
    /// without. Which ones to switch off instead is theirs to choose.
    GridShort { buildings: Vec<BuildingId> },
    /// Events happened that the player has yet to answer, by their numbers.
    EventsWaiting { events: Vec<u32> },
}

impl fmt::Display for TurnRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GameOver => write!(f, "the game is over"),
            Self::GridShort { buildings } if buildings.len() == 1 => {
                write!(f, "a building would go without electricity")
            }
            Self::GridShort { buildings } => {
                write!(
                    f,
                    "{} buildings would go without electricity",
                    buildings.len()
                )
            }
            Self::EventsWaiting { events } if events.len() == 1 => {
                write!(f, "an event waits for an answer")
            }
            Self::EventsWaiting { events } => {
                write!(f, "{} events wait for an answer", events.len())
            }
        }
    }
}

/// An accepted command, with what it needs to be replayed in the right place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoggedCommand {
    pub turn: GameTurnScalar,
    pub nation: NationId,
    pub command: GameCommand,
}

impl GameSession {
    pub fn new(world: World, seed: GameSeed, local_player: NationId) -> Self {
        let mut session = Self {
            world,
            journal: ChangeJournal::new(),
            events: EventBuffer::new(),
            seed,
            local_player,
            controllers: BTreeMap::new(),
            command_log: Vec::new(),
            turn_state: None,
            outlooks: Vec::new(),
            happened: Vec::new(),
        };
        session
            .controllers
            .insert(local_player, ControllerSlot::Human);
        // the first turn starts the way every other one ends: everyone is supplied, can move and looks
        // - the supply of an outpost it starts with being no news
        let mut world = WorldMut::new(&mut session.world, session.journal.pending_mut());
        roads::pave_streets(&mut world);
        logistics::resupply(&mut world, &mut EventBuffer::new());
        let nations: Vec<NationId> = world.world().nations().ids().collect();
        for nation in nations {
            military::ready(&mut world, nation);
        }
        session.recompute_all_fog();
        session.journal.commit();
        session.events.push(GameEvent::TurnStarted {
            turn: session.world.turn(),
        });
        session
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Write into the world outside of any order, for a test to set up what no order would.
    #[cfg(test)]
    pub(crate) fn write<T>(&mut self, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> T {
        write(&mut WorldMut::new(
            &mut self.world,
            self.journal.pending_mut(),
        ))
    }

    /// Have the local player look at what a test wrote.
    #[cfg(test)]
    pub(crate) fn look_around(&mut self) {
        self.look_around_for(self.local_player);
    }

    /// Likewise, another nation.
    #[cfg(test)]
    pub(crate) fn look_around_for(&mut self, nation: NationId) {
        self.recompute_fog_of(nation);
    }

    pub fn seed(&self) -> GameSeed {
        self.seed
    }

    pub fn turn(&self) -> GameTurnScalar {
        self.world.turn()
    }

    pub fn version(&self) -> StateVersion {
        self.journal.version()
    }

    pub fn local_player(&self) -> NationId {
        self.local_player
    }

    /// How the game ended, once it has: no order is taken any more, and no turn begins.
    pub fn outcome(&self) -> Option<Outcome> {
        self.world.outcome()
    }

    pub fn command_log(&self) -> &[LoggedCommand] {
        &self.command_log
    }

    /// Who plays a nation. A nation with no controller is left inert.
    pub fn set_controller(&mut self, nation: NationId, controller: ControllerSlot) {
        self.controllers.insert(nation, controller);
    }

    pub fn controller(&self, nation: NationId) -> Option<&ControllerSlot> {
        self.controllers.get(&nation)
    }

    /// Take an order from the local player.
    ///
    /// Applied immediately: this is a single-player session with no server to wait for, so deferring
    /// the player's own orders to the end of the turn would buy nothing and cost responsiveness.
    pub fn submit(&mut self, command: GameCommand) -> Result<(), CommandRejection> {
        let issuer = self.local_player;
        if self.world.active_nation() != issuer {
            return Err(CommandRejection::NotYourTurn {
                active: self.world.active_nation(),
            });
        }
        self.apply_command(&command, issuer)?;
        // the player is looking at the result right now, so their own sighting is redone at once
        // rather than at the turn's `Fog` phase: a scout that steps forward reveals what it sees.
        // The AI's own fog waits for that phase, since nothing is watching it move.
        self.recompute_fog_of(issuer);
        self.command_log.push(LoggedCommand {
            turn: self.world.turn(),
            nation: issuer,
            command,
        });
        self.journal.commit();
        Ok(())
    }

    /// Everything buffered since the last drain.
    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        self.events.drain()
    }

    /// Start resolving a turn, unless the player has to settle something first. Does nothing if one
    /// is already being resolved: that is how an interrupted turn is resumed, whatever was ordered
    /// meanwhile - what goes without electricity then halts, like an AI's.
    ///
    /// Switching off the buildings a refusal names always lifts it: see `Grid::short`. So does answering the events
    /// it names, each of which has an option anyone can choose, whatever they have. A game that is over has
    /// no next turn, whatever is done.
    pub fn begin_turn(&mut self) -> Result<(), TurnRefusal> {
        if self.turn_state.is_some() {
            return Ok(());
        }
        if self.outcome().is_some() {
            return Err(TurnRefusal::GameOver);
        }
        // a nation left to a controller plans once the turn has begun: refused, it never would
        let played = !self
            .controllers
            .get(&self.local_player)
            .is_some_and(ControllerSlot::is_ai);
        if played {
            // first: an answer may well change what there is electricity for
            let events = self.events_waiting_for(self.local_player);
            if !events.is_empty() {
                return Err(TurnRefusal::EventsWaiting { events });
            }
            let buildings = economy::forecast(&self.world, self.local_player).grid.short;
            if !buildings.is_empty() {
                return Err(TurnRefusal::GridShort { buildings });
            }
        }
        self.start_resolving();
        Ok(())
    }

    fn start_resolving(&mut self) {
        let ai_nations: Vec<NationId> = self
            .controllers
            .iter()
            .filter(|(_, controller)| controller.is_ai())
            .map(|(&nation, _)| nation)
            .collect();
        self.turn_state = Some(TurnState::begin(ai_nations));
    }

    /// Whether a turn is being resolved right now.
    pub fn is_resolving(&self) -> bool {
        self.turn_state.is_some()
    }

    /// Do one bounded slice of turn resolution.
    ///
    /// The caller loops on this: it is where progress is reported from, and the only point at which
    /// the worker driving it can read its inbox.
    pub fn step(&mut self, budget: StepBudget) -> TurnProgress {
        let Some(mut state) = self.turn_state.take() else {
            return TurnProgress::Idle;
        };

        if let Some(phase) = state.current_phase().cloned() {
            match phase {
                // the player's orders applied as they were given: there is nothing left to commit
                TurnPhase::PlayerCommit => state.finish_phase(),
                // fallen to one that played before it, or with nobody left to play against: the turn still
                // ends like any other
                TurnPhase::AiPlanning { nation } if self.is_out(nation) => state.finish_phase(),
                TurnPhase::AiPlanning { nation } => {
                    // once, however many steps its plan takes
                    if state.cursor() == 0 {
                        self.begin_turn_of(nation);
                    }
                    state.advance_cursor(1);
                    if self.step_ai(nation, state.cursor() as u32, budget) {
                        self.answer_the_rest(nation);
                        state.finish_phase();
                    }
                }
                TurnPhase::Economy => {
                    if self.step_economy(&mut state, budget) {
                        state.finish_phase();
                    }
                }
                TurnPhase::Logistics => {
                    let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
                    logistics::resupply(&mut world, &mut self.events);
                    state.finish_phase();
                }
                // attacks are fought as they are ordered: nothing is left to settle
                TurnPhase::Military => state.finish_phase(),
                // TODO: migration, unrest
                TurnPhase::Population => {
                    let outlooks = std::mem::take(&mut self.outlooks);
                    let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
                    economy::move_people(&mut world, &outlooks);
                    state.finish_phase();
                }
                TurnPhase::Events => {
                    if self.step_events(&mut state) {
                        state.finish_phase();
                    }
                }
                TurnPhase::Fog => {
                    self.recompute_all_fog();
                    state.finish_phase();
                }
                TurnPhase::Finalize => {
                    self.finalize_turn();
                    state.finish_phase();
                }
            }
        }

        if state.is_done() {
            let version = self.journal.commit();
            return TurnProgress::Done {
                turn: self.world.turn(),
                version,
            };
        }
        let percent = state.percent();
        let phase = state
            .current_phase()
            .cloned()
            .unwrap_or(TurnPhase::Finalize);
        self.turn_state = Some(state);
        TurnProgress::Working { phase, percent }
    }

    /// Everything the viewer can see, from scratch.
    pub fn snapshot(&self, viewer: impl Into<Viewer>) -> WorldSnapshot {
        projection::snapshot(&self.world, viewer.into(), self.journal.version())
    }

    /// What the viewer has to be sent to catch up with `since`.
    ///
    /// Returns a full snapshot when `since` is too old to catch up from, or when so much changed
    /// that a delta would cost more. That choice is made here rather than client-side so that there
    /// is exactly one rule for it.
    ///
    /// Whether the whole map is shown is no change of the world: a viewer that turns it on or off starts over
    /// from a snapshot.
    pub fn project(&self, viewer: impl Into<Viewer>, since: StateVersion) -> Projection {
        let viewer = viewer.into();
        match self.journal.changes_since(since) {
            Some(changes) if projection::delta_is_worth_it(&self.world, &changes) => {
                Projection::Delta(projection::delta(&self.world, viewer, &changes))
            }
            _ => Projection::Full(self.snapshot(viewer)),
        }
    }

    fn apply_command(
        &mut self,
        command: &GameCommand,
        issuer: NationId,
    ) -> Result<(), CommandRejection> {
        let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
        commands::apply(command, issuer, &mut world, &mut self.events)
    }

    /// Let one AI nation plan, for the `step`th time this turn, and apply what it came up with. Returns
    /// whether it is done.
    fn step_ai(&mut self, nation: NationId, step: u32, budget: StepBudget) -> bool {
        let (planned, needs_more, charge) = match self.controllers.get_mut(&nation) {
            Some(ControllerSlot::Ai(controller)) => {
                let charge = controller.charge().clone();
                let view = NationView::new(&self.world, nation)
                    .at_step(step)
                    .for_charge(&charge);
                let planned = controller.plan(&view, budget);
                let mut said = controller.take_log();
                if controller.needs_more_steps() && step >= MAX_PLANNING_STEPS {
                    said.push(format!(
                        "still not done after {step} steps: the turn goes on without it"
                    ));
                }
                for message in said {
                    self.events.push(GameEvent::ControllerLog {
                        nation,
                        controller: controller.name().to_string(),
                        message,
                    });
                }
                (planned, controller.needs_more_steps(), charge)
            }
            _ => (Vec::new(), false, Charge::default()),
        };

        let heard = self.events.len();
        let mut carried_out = 0;
        for command in &planned {
            // one of the orders won the game: those left are no mistake
            if self.world.outcome().is_some() {
                break;
            }
            // the AI goes through the very same validation a player does: a command it gets wrong
            // is a bug report, not a world quietly corrupted
            let refused = charge.refusal(&self.world, nation, command);
            let applied = refused.map_or_else(|| self.apply_command(command, nation), Err);
            if let Err(rejection) = applied {
                self.events.push(GameEvent::CommandRejected {
                    nation,
                    reason: rejection.to_string(),
                });
            } else {
                carried_out += 1;
                self.command_log.push(LoggedCommand {
                    turn: self.world.turn(),
                    nation,
                    command: command.clone(),
                });
            }
        }
        if let Some(ControllerSlot::Ai(controller)) = self.controllers.get_mut(&nation) {
            controller.hear(self.events.since(heard));
        }
        let is_stuck = !planned.is_empty() && carried_out == 0;
        if !needs_more || is_stuck || step >= MAX_PLANNING_STEPS || self.is_out(nation) {
            return true;
        }
        // it plans on with what its units now see
        self.recompute_fog_of(nation);
        false
    }

    fn events_waiting_for(&self, nation: NationId) -> Vec<u32> {
        let holder = self.world.nations().get(nation);
        let waiting = holder.map_or(&[][..], |holder| holder.incidents().waiting());
        waiting.iter().map(|waiting| waiting.number).collect()
    }

    /// Answer the events a controller did not, once it is done: by the first option anyone can choose, and an order
    /// like any other, for the game to replay.
    fn answer_the_rest(&mut self, nation: NationId) {
        for event in self.events_waiting_for(nation) {
            // what came of the one before may have done away with it, or with the nation
            let holder = self
                .world
                .nations()
                .get(nation)
                .filter(|_| !self.is_out(nation));
            let left = holder.and_then(|holder| holder.incidents().waiting_for(event));
            let left = left.and_then(|left| left.scene.default_choice().zip(Some(left)));
            let Some((choice, left)) = left else {
                continue;
            };
            let message = format!(
                "event `{}` was left without an answer: `{}` it is",
                left.incident.name(),
                choice.id
            );
            let command = GameCommand::AnswerEvent {
                event,
                option: choice.id.clone(),
            };
            let controller = match self.controllers.get(&nation) {
                Some(ControllerSlot::Ai(controller)) => controller.name().to_string(),
                _ => String::new(),
            };
            self.events.push(GameEvent::ControllerLog {
                nation,
                controller,
                message,
            });
            if self.apply_command(&command, nation).is_ok() {
                self.command_log.push(LoggedCommand {
                    turn: self.world.turn(),
                    nation,
                    command,
                });
            }
        }
    }

    /// Have events happen to a nation a step, as their scripts take a while. Returns whether all are done.
    fn step_events(&mut self, state: &mut TurnState) -> bool {
        if state.cursor() == 0 {
            self.happened = self.events.take_happened();
        }
        let nations = self.world.contenders();
        let nations: Vec<NationId> = nations.map(|(id, _)| id).collect();
        let Some(&nation) = nations.get(state.cursor()) else {
            return true;
        };
        state.advance_cursor(1);
        if !self.is_out(nation) {
            let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
            run_incidents(&mut world, nation, &self.happened, &mut self.events);
        }
        state.cursor() >= nations.len()
    }

    /// Whether a nation has nothing left to play for.
    fn is_out(&self, nation: NationId) -> bool {
        let fallen = self.world.nations().get(nation);
        fallen.is_some_and(Nation::has_fallen) || self.world.outcome().is_some()
    }

    /// Tick every nation's economy, a few per step. Returns whether all of them are done.
    fn step_economy(&mut self, state: &mut TurnState, budget: StepBudget) -> bool {
        // one that fell has nothing left to run, and raiders never had anything
        let nations: Vec<NationId> = self
            .world
            .contenders()
            .filter(|(_, nation)| !nation.has_fallen())
            .map(|(id, _)| id)
            .collect();
        let start = state.cursor();
        let end = (start + budget.work_units as usize).min(nations.len());
        for &nation in &nations[start.min(nations.len())..end] {
            // the very figures its player ended the turn on
            let forecast = economy::forecast(&self.world, nation);
            self.outlooks.extend(forecast.people);
            let limits = storage::limits_of(&self.world, nation);
            let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
            let shortage = world.nation_mut(nation).and_then(|nation| {
                let stockpile = nation.resources_mut();
                stockpile.update_with(&limits, &mut |_, _, _| {})
            });
            if let Some(resource) = shortage {
                self.events
                    .push(GameEvent::ResourceShortage { nation, resource });
            }
            // its income is in: its people pay and eat, its buildings pay and make, its units are paid
            economy::run_people(&mut world, nation, &mut self.events);
            economy::run_buildings(&mut world, nation, &limits, &mut self.events);
            recruiting::run_payroll(&mut world, nation, &mut self.events);
            economy::run_settlement_works(&mut world, nation, &mut self.events);
            recruiting::run_raising(&mut world, nation, &mut self.events);
            run_road_works(&mut world, nation, &mut self.events);
            // last: what a technology changes is for the next turn
            run_research(&mut world, nation, forecast.research, &mut self.events);
        }
        state.advance_cursor(end - start.min(end));
        end >= nations.len()
    }

    /// Open the turn of a nation an AI plays: its supply is worked out again, for the others have moved since
    /// the last time, the lairs of raiders grow, and its units are readied.
    fn begin_turn_of(&mut self, nation: NationId) {
        let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
        logistics::resupply_nations(&mut world, &[nation], &mut self.events);
        lairs::begin_turn(&mut world, nation, &mut self.events);
        military::begin_turn(&mut world, nation, &mut self.events);
    }

    fn finalize_turn(&mut self) {
        // whoever has no turn of its own among the phases is up next: the player, first of all
        let next: Vec<NationId> = self
            .world
            .nations()
            .ids()
            .filter(|nation| {
                let controller = self.controllers.get(nation);
                !controller.is_some_and(ControllerSlot::is_ai)
            })
            .collect();
        let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
        market::end_turn(&mut world);
        // the turn they begin is the next one
        let turn = world.advance_turn();
        for nation in next {
            lairs::begin_turn(&mut world, nation, &mut self.events);
            military::begin_turn(&mut world, nation, &mut self.events);
        }
        world.set_active_nation(self.local_player);
        self.events.push(GameEvent::TurnStarted { turn });
    }

    /// Redo every nation's sighting pass.
    fn recompute_all_fog(&mut self) {
        let nations: Vec<NationId> = self.world.nations().ids().collect();
        for nation in nations {
            self.recompute_fog_of(nation);
        }
    }

    /// Redo one nation's sighting pass, dirtying only the tiles whose visibility actually moved.
    fn recompute_fog_of(&mut self, nation: NationId) {
        // read what this nation watches before touching its fog record
        let mut watched: Vec<u32> = Vec::new();
        for (_, unit) in self.world.units().iter() {
            if unit.owner() != nation {
                continue;
            }
            let sight = self
                .world
                .unit_template(unit.template())
                .map_or(1, |template| template.sight());
            watched.extend(self.world.tiles_in_sight(unit.position(), sight as u32));
        }
        for (id, settlement) in self.world.settlements().iter() {
            if settlement.owner() != nation {
                continue;
            }
            let sight = self
                .world
                .effects_on(id)
                .moved(Stat::Sight, SETTLEMENT_SIGHT);
            watched.extend(self.world.tiles_in_sight(settlement.position(), sight));
        }

        for (_, building) in self.world.buildings().iter() {
            if building.owner() == nation && building.is_outpost() {
                let sight = outposts::sight_of(&self.world, building);
                watched.extend(
                    self.world
                        .tiles_in_sight(building.position(), u32::from(sight)),
                );
            }
        }

        let mut world = WorldMut::new(&mut self.world, self.journal.pending_mut());
        let changed: Vec<usize> = {
            let Some(fog) = world.fog_mut(nation) else {
                return;
            };
            fog.begin_recompute();
            for index in watched {
                fog.reveal(index as usize);
            }
            fog.end_recompute().collect()
        };
        // only the tiles whose visibility moved: re-dirtying a whole field of view every turn
        // would make the delta the size of the map in all but name
        for index in changed {
            world.mark_tile_index(index as u32);
        }
    }
}

/// Convenience for the bridge and for tests: the stub AI for every nation but the local player.
pub fn fill_with_stub_ai(session: &mut GameSession) {
    use crate::game::ai::stub_ai_for;
    let seed = session.seed();
    let local = session.local_player();
    let nations: Vec<NationId> = session.world().nations().ids().collect();
    for nation in nations {
        if nation != local {
            debug_assert!(nation.index() <= NationId::MAX_INDEX);
            session.set_controller(nation, stub_ai_for(seed, nation));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex},
    };

    use crate::{
        game::{
            ai::{ControllerSlot, MAX_PLANNING_STEPS, NationController, NationView},
            commands::{CommandRejection, GameCommand},
            events::GameEvent,
            genesis::{Homeland, WorldGenesis},
            journal::TurnChanges,
            projection::{self, BuildingShare, NO_NATION, Projection, Viewer, tile_flags},
            rng::GameSeed,
            state::{World, WorldMut},
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
        },
        simulation::{
            buildings::{Building, BuildingTemplate, HaltCause},
            districts::{District, DistrictRules, DistrictSite, DistrictTerms},
            economy,
            fog::TileVisibility,
            ids::{
                BuildingId, EntityIndex, EntityRef, NationId, SettlementId, SimulationID, UnitId,
            },
            military::{Unit, UnitTemplate},
            movement,
            nations::Nation,
            people::rules::{Need, PeopleRules},
            power::Grid,
            resources::{
                Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit, ResourceQuantity,
            },
            roads,
            settlements::{
                DistrictCap, Settlement, SettlementLevel, SettlementLevels, SettlementStage,
            },
            strength::{Damage, Recovery, StrengthOutcome},
        },
    };

    use crate::hex_map::vegetation::Vegetation;
    use crate::simulation::ids::DepositId;

    use super::{GameSession, TurnRefusal, fill_with_stub_ai, military};

    const SEED: GameSeed = 20_260_129;
    const SCOUT: &str = "scout";
    const MINE: &str = "mine";

    fn scout_template() -> UnitTemplate {
        // one company back a turn: the session tests tell the recovery apart from a reset
        UnitTemplate::new(
            SimulationID::new_abstract_id(SCOUT),
            "scout".to_string(),
            2,
            1,
            4,
            Recovery::UpTo(1),
        )
    }

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    /// A district of `settlement` on (col, row), laid out already: set down as a scenario's setup
    /// would, rather than ordered.
    fn laid_out(session: &mut GameSession, settlement: SettlementId, col: i16, row: i16) {
        let mut changes = TurnChanges::new();
        let mut world = WorldMut::new(&mut session.world, &mut changes);
        world
            .tile_mut(at(col, row))
            .unwrap()
            .artificial_mut()
            .set_district(Some(District::laid_out(settlement)));
        roads::pave_streets(&mut world);
    }

    /// A free building, so that a test can construct one without a stockpile to budget for.
    fn mine_template() -> crate::simulation::buildings::BuildingTemplate {
        crate::simulation::buildings::BuildingTemplate::new(
            SimulationID::new_abstract_id(MINE),
            "mine".to_string(),
            None,
            vec![crate::simulation::buildings::BuildingLevel {
                cost: Default::default(),
                turns: 1,
                maintenance: Default::default(),
                production: Default::default(),
                housing: 0,
                stores: Default::default(),
                outpost: None,
                sprite: "mine_1".to_string(),
            }],
        )
    }

    /// Two nations, one scout each, far enough apart not to see one another.
    fn two_nation_session() -> (GameSession, NationId, NationId, UnitId, UnitId) {
        let (world, first, second, own, rival) = two_nation_world();
        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);
        (session, first, second, own, rival)
    }

    /// The world of `two_nation_session`, before the session starts watching it.
    fn two_nation_world() -> (World, NationId, NationId, UnitId, UnitId) {
        let shape = RectangularHexMapShape::new(10, 8);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.register_unit_template(scout_template());
        world.register_building_template(mine_template());

        let first = world.register_nation(Nation::new(
            SimulationID::new_abstract_id("first"),
            "First".to_string(),
        ));
        let second = world.register_nation(Nation::new(
            SimulationID::new_abstract_id("second"),
            "Second".to_string(),
        ));
        let template = scout_template();
        let own = world.place_unit(Unit::recruit(&template, first, at(1, 1)));
        let rival = world.place_unit(Unit::recruit(&template, second, at(8, 6)));
        (world, first, second, own, rival)
    }

    /// `two_nation_session` on the ground `terrain` paints by column and row, with `extra` scouts
    /// of the first nation placed at the given columns and rows.
    fn session_on(
        terrain: impl Fn(i16, i16) -> TerrainKind,
        extra: &[(i16, i16)],
    ) -> (GameSession, NationId, NationId, UnitId, UnitId, Vec<UnitId>) {
        let (mut world, first, second, own, rival) = two_nation_world();
        let kinds: Vec<TerrainKind> = world
            .shape()
            .coords()
            .map(|coords| {
                let offset = OffsetCoords::from(coords);
                terrain(offset.col(), offset.row())
            })
            .collect();
        world.paint_terrain(&kinds);
        let template = scout_template();
        let extras = extra
            .iter()
            .map(|&(col, row)| world.place_unit(Unit::recruit(&template, first, at(col, row))))
            .collect();
        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);
        (session, first, second, own, rival, extras)
    }

    fn movement_left(session: &GameSession, unit: UnitId) -> u8 {
        session.world().units().get(unit).unwrap().movement_left()
    }

    /// Whole movement points, in the halves a unit's are counted in.
    fn points(count: u8) -> u8 {
        count * movement::POINT
    }

    fn position(session: &GameSession, unit: UnitId) -> CubeCoords {
        session.world().units().get(unit).unwrap().position()
    }

    #[test]
    fn test_a_hill_costs_two_points_and_water_is_not_entered() {
        let ground = |col: i16, row: i16| match (col, row) {
            (2, 1) => TerrainKind::Hills,
            (1, 2) => TerrainKind::ShallowWater,
            _ => TerrainKind::Flat,
        };
        let (mut session, _, _, own, _, _) = session_on(ground, &[]);
        assert_eq!(movement_left(&session, own), points(2));

        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(1, 2)],
            }),
            Err(CommandRejection::IllegalMove {
                reason: "the ground cannot be crossed",
            })
        );
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            })
            .expect("a hill is slow, not forbidden");
        assert_eq!(position(&session, own), at(2, 1));
        assert_eq!(movement_left(&session, own), 0, "the hill took both points");
        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(3, 1)],
            }),
            Err(CommandRejection::IllegalMove {
                reason: "not enough movement points left",
            })
        );
    }

    #[test]
    fn test_the_last_point_still_enters_a_hill() {
        let ground = |col: i16, row: i16| match (col, row) {
            (3, 1) => TerrainKind::Hills,
            _ => TerrainKind::Flat,
        };
        let (mut session, _, _, own, _, _) = session_on(ground, &[]);
        // one flat step leaves one point; the hill costs two, and takes the one
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1), at(3, 1)],
            })
            .expect("a unit is never stranded a point short of the tile it reached");
        assert_eq!(position(&session, own), at(3, 1));
        assert_eq!(movement_left(&session, own), 0);
    }

    #[test]
    fn test_a_tile_holding_a_unit_is_not_entered_nor_crossed() {
        let (mut session, _, _, own, _, extras) = session_on(|_, _| TerrainKind::Flat, &[(2, 1)]);
        assert_eq!(extras.len(), 1);
        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            }),
            Err(CommandRejection::TileOccupied)
        );
        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1), at(3, 1)],
            }),
            Err(CommandRejection::TileOccupied),
            "no passing through a friend either: there is no stacking"
        );
        // and the whole order is refused: the unit has not budged
        assert_eq!(position(&session, own), at(1, 1));
        assert_eq!(movement_left(&session, own), points(2));
    }

    #[test]
    fn test_reachable_agrees_with_the_rules_and_hides_the_unknown() {
        let ground = |col: i16, row: i16| match (col, row) {
            (0, 1) => TerrainKind::DeepWater,
            (2, 1) => TerrainKind::Hills,
            _ => TerrainKind::Flat,
        };
        let (session, first, second, own, rival, _) = session_on(ground, &[(1, 2)]);
        let world = session.world();
        let index = |col, row| world.tile_index(at(col, row)).unwrap();
        let reach = movement::reachable(world, first, own).expect("the viewer's own unit");

        assert!(reach.tiles.contains(&index(1, 1)), "the origin is in");
        assert_eq!(reach.path_to(index(1, 1)), Some(vec![]));
        assert!(
            reach.tiles.contains(&index(2, 1)),
            "the hill, for both points"
        );
        assert_eq!(
            reach.costs[reach.tiles.binary_search(&index(2, 1)).unwrap()],
            points(2)
        );
        assert!(!reach.tiles.contains(&index(0, 1)), "water");
        assert!(!reach.tiles.contains(&index(1, 2)), "a friend's tile");
        assert!(
            !reach.tiles.contains(&index(3, 1)),
            "two flat steps away, but never seen: the scout sees one tile"
        );
        // every tile offered is one the viewer knows, and every path offered is one the order accepts
        let fog = world.fog_of(first).unwrap();
        for &tile in &reach.tiles {
            assert_ne!(fog.visibility(tile as usize), TileVisibility::Unexplored);
            let path: Vec<CubeCoords> = reach
                .path_to(tile)
                .unwrap()
                .into_iter()
                .map(|step| world.tile_coords(step).unwrap())
                .collect();
            if !path.is_empty() {
                let mut trial = session_on(ground, &[(1, 2)]).0;
                trial
                    .submit(GameCommand::MoveUnit { unit: own, path })
                    .expect("the preview only offers what the rules accept");
            }
        }
        assert!(
            movement::reachable(world, second, own).is_none(),
            "not the viewer's unit"
        );
        assert!(movement::reachable(world, first, rival).is_none());
    }

    /// Drive a whole turn the way the worker does, returning the phases it went through.
    fn resolve_turn(session: &mut GameSession) -> (Vec<String>, TurnProgress) {
        session.begin_turn().expect("nothing keeps it from ending");
        finish_turn(session)
    }

    /// `resolve_turn`, whatever goes without electricity: what an AI's nation goes through.
    fn resolve_turn_unguarded(session: &mut GameSession) -> (Vec<String>, TurnProgress) {
        session.start_resolving();
        finish_turn(session)
    }

    fn finish_turn(session: &mut GameSession) -> (Vec<String>, TurnProgress) {
        let mut phases = Vec::new();
        // a turn that needs this many steps is a turn that is not advancing
        for _ in 0..256 {
            match session.step(StepBudget::default()) {
                TurnProgress::Working { phase, percent } => {
                    assert!(percent <= 100);
                    phases.push(phase.name().to_string());
                }
                done @ TurnProgress::Done { .. } => return (phases, done),
                TurnProgress::Idle => panic!("the session stopped resolving mid-turn"),
            }
        }
        panic!("the turn never finished");
    }

    #[test]
    fn test_an_order_applies_at_once_and_dirties_both_tiles() {
        let (mut session, first, _, own, _) = two_nation_session();
        let before = session.version();
        let destination = at(2, 1);

        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![destination],
            })
            .expect("a legal move");

        assert_eq!(
            session.world().units().get(own).unwrap().position(),
            destination
        );
        assert!(session.version() > before);
        assert_eq!(session.command_log().len(), 1);

        let Projection::Delta(delta) = session.project(first, before) else {
            panic!("a single move must not cost a full snapshot");
        };
        let from = session.world().tile_index(at(1, 1)).unwrap();
        let to = session.world().tile_index(destination).unwrap();
        assert!(delta.tile_indices.contains(&from));
        assert!(delta.tile_indices.contains(&to));
        assert_eq!(delta.unit_ids, vec![own.raw()]);
        assert_eq!(delta.unit_tiles, vec![to]);
    }

    #[test]
    fn test_an_illegal_order_changes_nothing() {
        let (mut session, _, _, own, rival) = two_nation_session();
        let origin = session.world().units().get(own).unwrap().position();

        // not adjacent
        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(5, 5)],
            }),
            Err(CommandRejection::IllegalMove {
                reason: "the path skips a tile"
            })
        );
        // someone else's unit
        assert!(matches!(
            session.submit(GameCommand::MoveUnit {
                unit: rival,
                path: vec![at(7, 6)],
            }),
            Err(CommandRejection::NotYours(_))
        ));
        // further than its movement allowance
        assert_eq!(
            session.submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1), at(3, 1), at(4, 1)],
            }),
            Err(CommandRejection::IllegalMove {
                reason: "not enough movement points left"
            })
        );

        assert_eq!(session.world().units().get(own).unwrap().position(), origin);
        assert!(session.command_log().is_empty());
    }

    #[test]
    fn test_a_turn_resolves_phase_by_phase() {
        let (mut session, _, _, _, _) = two_nation_session();
        assert_eq!(session.turn(), 1);
        assert_eq!(session.step(StepBudget::default()), TurnProgress::Idle);

        let (phases, done) = resolve_turn(&mut session);
        // the stub AI plays the one nation the local player does not
        assert_eq!(
            phases,
            vec![
                "ai_planning",
                "economy",
                "logistics",
                "military",
                "population",
                // one nation at a time
                "events",
                "events",
                "fog",
                "finalize",
            ]
        );
        let TurnProgress::Done { turn, version } = done else {
            panic!("the turn must end on `Done`");
        };
        assert_eq!(turn, 2);
        assert_eq!(version, session.version());
        assert_eq!(session.turn(), 2);
        assert!(!session.is_resolving());
        assert!(
            session
                .drain_events()
                .contains(&GameEvent::TurnStarted { turn: 2 })
        );
    }

    #[test]
    fn test_a_turn_refills_what_the_orders_spent() {
        let (mut session, _, _, own, _) = two_nation_session();
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1), at(3, 1)],
            })
            .expect("a legal move");
        assert_eq!(session.world().units().get(own).unwrap().movement_left(), 0);

        resolve_turn(&mut session);
        assert_eq!(movement_left(&session, own), points(2));
    }

    /// A controller that asks for something it is not allowed to do.
    #[derive(Debug)]
    struct CheatingController {
        target: UnitId,
    }

    impl NationController for CheatingController {
        fn name(&self) -> &str {
            "cheating"
        }

        fn plan(&mut self, _view: &NationView<'_>, _budget: StepBudget) -> Vec<GameCommand> {
            vec![GameCommand::MoveUnit {
                unit: self.target,
                path: vec![at(2, 1)],
            }]
        }
    }

    #[test]
    fn test_the_ai_is_held_to_the_rules_the_player_is() {
        let (mut session, _, second, own, _) = two_nation_session();
        let origin = session.world().units().get(own).unwrap().position();
        session.set_controller(
            second,
            ControllerSlot::Ai(Box::new(CheatingController { target: own })),
        );

        resolve_turn(&mut session);

        // the other nation's unit did not budge, and the attempt came back as a rejection
        assert_eq!(session.world().units().get(own).unwrap().position(), origin);
        let rejected = session.drain_events().into_iter().any(
            |event| matches!(event, GameEvent::CommandRejected { nation, .. } if nation == second),
        );
        assert!(rejected, "an illegal AI order must surface as a rejection");
    }

    /// What a controller was shown each time it planned: the step, where its unit was, and what it knew of
    /// (5, 6).
    type Shown = Vec<(u32, CubeCoords, TileVisibility)>;

    /// A controller that has its unit go through some tiles, one a step.
    #[derive(Debug)]
    struct Stroller {
        path: VecDeque<(i16, i16)>,
        /// Whether it asks for another step even with nowhere to go.
        never_done: bool,
        shown: Arc<Mutex<Shown>>,
    }

    impl NationController for Stroller {
        fn name(&self) -> &str {
            "stroller"
        }

        fn plan(&mut self, view: &NationView<'_>, _: StepBudget) -> Vec<GameCommand> {
            let (id, unit) = view.own_units().next().expect("its unit");
            let shown = (view.step(), unit.position(), view.visibility(at(5, 6)));
            self.shown.lock().unwrap().push(shown);
            let step = self
                .path
                .pop_front()
                .map(|(col, row)| GameCommand::MoveUnit {
                    unit: id,
                    path: vec![at(col, row)],
                });
            step.into_iter().collect()
        }

        fn needs_more_steps(&self) -> bool {
            self.never_done || !self.path.is_empty()
        }
    }

    /// The unit of (8, 6) going through some tiles: what its controller was shown, and what came of it.
    fn stroll(path: &[(i16, i16)], never_done: bool) -> (Shown, Vec<GameEvent>) {
        let (mut session, _, second, _, _) = two_nation_session();
        let shown = Arc::new(Mutex::new(Shown::new()));
        let stroller = Stroller {
            path: path.iter().copied().collect(),
            never_done,
            shown: shown.clone(),
        };
        session.set_controller(second, ControllerSlot::Ai(Box::new(stroller)));
        resolve_turn(&mut session);
        let shown = shown.lock().unwrap().clone();
        (shown, session.drain_events())
    }

    #[test]
    fn test_a_controller_plans_on_with_what_its_orders_came_to() {
        let (shown, events) = stroll(&[(7, 6), (6, 6), (6, 6)], false);
        assert_eq!(
            shown,
            [
                (1, at(8, 6), TileVisibility::Unexplored),
                (2, at(7, 6), TileVisibility::Unexplored),
                (3, at(6, 6), TileVisibility::Visible),
            ]
        );
        let refused = events
            .iter()
            .filter(|event| matches!(event, GameEvent::CommandRejected { .. }));
        assert_eq!(refused.count(), 1, "the last one goes nowhere");
    }

    #[test]
    fn test_a_controller_whose_orders_are_all_refused_does_not_go_on() {
        let (shown, _) = stroll(&[(2, 2), (7, 6)], false);
        assert_eq!(shown.len(), 1);
    }

    #[test]
    fn test_a_controller_never_done_does_not_keep_the_turn_from_ending() {
        let (shown, events) = stroll(&[(7, 6)], true);
        assert_eq!(shown.len(), MAX_PLANNING_STEPS as usize);
        let said = events.iter().find_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message.as_str()),
            _ => None,
        });
        let expected = "still not done after 100 steps: the turn goes on without it";
        assert_eq!(said, Some(expected));
    }

    /// A controller that plans nothing and says so.
    #[derive(Debug)]
    struct TalkativeController;

    impl NationController for TalkativeController {
        fn name(&self) -> &str {
            "talkative"
        }

        fn plan(&mut self, _view: &NationView<'_>, _budget: StepBudget) -> Vec<GameCommand> {
            Vec::new()
        }

        fn take_log(&mut self) -> Vec<String> {
            vec!["nothing to do".to_string()]
        }
    }

    #[test]
    fn test_what_a_controller_says_lands_in_the_turn_log() {
        let (mut session, _, second, _, _) = two_nation_session();
        session.set_controller(second, ControllerSlot::Ai(Box::new(TalkativeController)));

        resolve_turn(&mut session);

        let logged = session.drain_events().into_iter().any(|event| {
            matches!(event, GameEvent::ControllerLog { nation, ref controller, ref message }
                if nation == second && controller == "talkative" && message == "nothing to do")
        });
        assert!(
            logged,
            "a controller's log must reach the events, under its nation"
        );
    }

    #[test]
    fn test_a_nation_view_knows_no_ground_it_never_explored() {
        let ground = |col: i16, _: i16| {
            if col == 8 {
                TerrainKind::Mountains
            } else {
                TerrainKind::Hills
            }
        };
        let (session, first, _, own, rival, _) = session_on(ground, &[]);
        let view = NationView::new(session.world(), first);

        assert_eq!(
            view.terrain(at(1, 1)),
            Some(TerrainKind::Hills),
            "under its own scout"
        );
        // the rival's corner of the map, which the first nation has never seen
        assert_eq!(view.terrain(at(8, 6)), None);
        assert_eq!(view.terrain(at(1, -1)), None, "beyond the pole");

        let reachable = view.reachable(own).expect("its own unit");
        assert!(
            reachable.tiles.len() > 1,
            "a scout on hills still gets somewhere"
        );
        assert!(view.reachable(rival).is_none(), "not its unit");
    }

    #[test]
    fn test_moving_reveals_the_ground_the_unit_now_watches() {
        let (mut session, first, _, own, _) = two_nation_session();
        let explored = |session: &GameSession| {
            session
                .snapshot(first)
                .visibility
                .iter()
                .filter(|&&seen| seen != TileVisibility::Unexplored as u8)
                .count()
        };
        let before = explored(&session);
        let version = session.version();

        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            })
            .expect("a legal move");

        // the player is watching: a scout that steps forward reveals what it sees, without waiting
        // for the turn to be resolved
        assert!(explored(&session) > before);
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a step must not cost a full snapshot");
        };
        // the tile left, the tile reached, and everything whose visibility moved with them
        assert!(delta.tile_indices.len() > 2);
    }

    #[test]
    fn test_the_projection_shows_only_what_the_viewer_can_see() {
        let (session, first, second, own, rival) = two_nation_session();
        let snapshot = session.snapshot(first);

        // its own scout, and not the one on the far side of the map
        assert_eq!(snapshot.unit_ids, vec![own.raw()]);
        assert!(!snapshot.unit_ids.contains(&rival.raw()));

        let watched = session.world().tile_index(at(1, 1)).unwrap() as usize;
        let unseen = session.world().tile_index(at(8, 6)).unwrap() as usize;
        assert_eq!(snapshot.visibility[watched], TileVisibility::Visible as u8);
        assert_eq!(
            snapshot.visibility[unseen],
            TileVisibility::Unexplored as u8
        );
        // nothing of an unexplored tile leaks, not even its elevation
        assert_eq!(snapshot.elevations[unseen], 0);
        assert_eq!(snapshot.tile_owner[unseen], NO_NATION);
        assert_eq!(snapshot.elevations[watched], 120);

        // and the other nation sees the mirror image of that
        let rival_snapshot = session.snapshot(second);
        assert_eq!(rival_snapshot.unit_ids, vec![rival.raw()]);
        assert_eq!(
            rival_snapshot.visibility[watched],
            TileVisibility::Unexplored as u8
        );
    }

    #[test]
    fn test_the_whole_map_shows_what_the_viewer_never_saw_and_changes_nothing_of_what_it_knows() {
        let (session, first, _, own, rival) = two_nation_session();
        let shown = session.snapshot(Viewer {
            nation: first,
            whole_map: true,
        });
        assert_eq!(shown.unit_ids, vec![own.raw(), rival.raw()]);
        let there = session.world().tile_index(at(8, 6)).unwrap() as usize;
        let ground = session.world().tile(at(8, 6)).unwrap();
        assert_eq!(shown.elevations[there], ground.elevation());

        // what it really sees is still told, for the client to know what can be ordered there
        let known = session.snapshot(first);
        assert_eq!(shown.visibility, known.visibility);
        assert_eq!(known.unit_ids, vec![own.raw()]);
        assert!(shown.meta.whole_map && !known.meta.whole_map);
        // and what a rival keeps to itself, it still does
        assert!(shown.meta.nations[1].resources.is_empty());
    }

    #[test]
    fn test_a_delta_of_the_whole_map_follows_the_units_out_of_sight() {
        let (mut session, first, _, _, rival) = two_nation_session();
        let since = session.version();
        session.write(|world| world.unit_mut(rival).unwrap().set_position(at(7, 6)));
        session.journal.commit();

        let whole = Viewer {
            nation: first,
            whole_map: true,
        };
        let Projection::Delta(delta) = session.project(whole, since) else {
            panic!("one unit moved: a delta does");
        };
        assert_eq!(delta.unit_ids, vec![rival.raw()]);
        assert_eq!(
            delta.unit_tiles,
            vec![session.world().tile_index(at(7, 6)).unwrap()]
        );
        assert!(delta.units_removed.is_empty());

        let Projection::Delta(delta) = session.project(first, since) else {
            panic!("likewise");
        };
        assert!(delta.unit_ids.is_empty(), "out of its sight");
    }

    /// `two_nation_world` with the west half of the map in the first nation's sphere of influence
    /// and the east half in the second's.
    fn two_sphere_session() -> (GameSession, NationId, NationId, UnitId) {
        let (mut world, first, second, own, _) = two_nation_world();
        let tile_sphere = world
            .shape()
            .coords()
            .map(|coords| {
                Some(if OffsetCoords::from(coords).col() < 5 {
                    first
                } else {
                    second
                })
            })
            .collect();
        world.set_genesis(WorldGenesis::new(
            tile_sphere,
            vec![
                Homeland::new(first, at(1, 1), 1.0),
                Homeland::new(second, at(8, 6), 1.0),
            ],
        ));
        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);
        (session, first, second, own)
    }

    #[test]
    fn test_a_snapshot_shows_the_viewers_sphere_everywhere_and_a_rivals_once_explored() {
        let (session, first, second, _) = two_sphere_session();
        let snapshot = session.snapshot(first);
        let index = |col, row| (row * 10 + col) as usize;

        // the viewer's own sphere, right up to its edge, explored or not
        assert_eq!(snapshot.tile_sphere[index(1, 1)], first.raw());
        assert_eq!(
            snapshot.visibility[index(4, 7)],
            TileVisibility::Unexplored as u8
        );
        assert_eq!(snapshot.tile_sphere[index(4, 7)], first.raw());
        // the rival's sphere stays unknown where the viewer has never been
        assert_eq!(
            snapshot.visibility[index(8, 6)],
            TileVisibility::Unexplored as u8
        );
        assert_eq!(snapshot.tile_sphere[index(8, 6)], NO_NATION);

        // the rival sees the mirror image
        let snapshot = session.snapshot(second);
        assert_eq!(snapshot.tile_sphere[index(8, 6)], second.raw());
        assert_eq!(snapshot.tile_sphere[index(1, 1)], NO_NATION);
    }

    #[test]
    fn test_a_delta_carries_the_sphere_of_the_tiles_it_touches() {
        let (mut session, first, _, own) = two_sphere_session();
        let since = session.version();
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            })
            .expect("a legal move");
        resolve_turn(&mut session);

        let Projection::Delta(delta) = session.project(first, since) else {
            panic!("a move is a delta");
        };
        assert_eq!(delta.tile_sphere.len(), delta.tile_indices.len());
        assert!(!delta.tile_indices.is_empty());
        for (index, sphere) in delta.tile_indices.iter().zip(&delta.tile_sphere) {
            // the scout stays in the west: everything it touched is in its own sphere
            assert!(index % 10 < 5, "tile {index}");
            assert_eq!(*sphere, first.raw(), "tile {index}");
        }
    }

    #[test]
    fn test_a_world_without_a_genesis_has_no_sphere_to_show() {
        let (session, first, _, _, _) = two_nation_session();
        let snapshot = session.snapshot(first);
        assert!(
            snapshot
                .tile_sphere
                .iter()
                .all(|&sphere| sphere == NO_NATION)
        );
    }

    #[test]
    fn test_a_version_that_cannot_be_caught_up_with_falls_back_to_a_snapshot() {
        let (session, first, _, _, _) = two_nation_session();
        assert!(matches!(
            session.project(first, session.version()),
            Projection::Delta(_)
        ));
        // ahead of the session: nothing sane can be sent but everything
        assert!(matches!(
            session.project(first, session.version() + 1),
            Projection::Full(_)
        ));
    }

    #[test]
    fn test_a_playthrough_is_reproducible_from_its_seed() {
        let log_of_three_turns = || {
            let (mut session, _, _, own, _) = two_nation_session();
            session
                .submit(GameCommand::MoveUnit {
                    unit: own,
                    path: vec![at(2, 1)],
                })
                .expect("a legal move");
            for _ in 0..3 {
                resolve_turn(&mut session);
            }
            (
                session.command_log().to_vec(),
                session.snapshot(session.local_player()).visibility,
            )
        };
        assert_eq!(log_of_three_turns(), log_of_three_turns());
    }

    #[test]
    fn test_a_nations_first_settlement_is_its_capital_and_a_foothold_like_any_other() {
        use crate::simulation::settlements::SettlementStage;

        let (mut session, first, second, own, _) = two_nation_session();
        let capitals_known_to = |session: &GameSession, viewer: NationId| {
            let nations = session.snapshot(viewer).meta.nations;
            nations
                .into_iter()
                .map(|nation| nation.capital)
                .collect::<Vec<_>>()
        };
        assert_eq!(capitals_known_to(&session, first), vec![None, None]);
        session
            .submit(GameCommand::FoundSettlement {
                founder: own,
                name: Some("Landfall".to_string()),
            })
            .expect("a legal founding");
        resolve_turn(&mut session);

        let snapshot = session.snapshot(first);
        assert_eq!(snapshot.settlement_ids.len(), 1);
        // a nation's seat is a role, which says nothing of how far it was raised
        assert_eq!(
            snapshot.settlement_stages,
            vec![SettlementStage::Foothold as u8]
        );
        let landfall = snapshot.settlement_ids[0];
        assert_eq!(
            capitals_known_to(&session, first),
            vec![Some(landfall), None]
        );
        // and a rival is told of it once it has seen it
        assert_eq!(capitals_known_to(&session, second), vec![None, None]);
    }

    #[test]
    fn test_a_settlement_founded_without_a_name_has_one_of_its_nations_culture() {
        use crate::simulation::{
            people::names::{Culture, LeaderNames},
            settlements::NameRefusal,
        };

        let found = |founder, name: Option<&str>| GameCommand::FoundSettlement {
            founder,
            name: name.map(str::to_string),
        };
        let (mut world, first, _, own, _) = two_nation_world();
        let template = scout_template();
        let next = world.place_unit(Unit::recruit(&template, first, at(4, 4)));
        let mut session = GameSession::new(world, SEED, first);
        assert_eq!(
            session.submit(found(own, None)),
            Err(CommandRejection::NameRefused(NameRefusal::NoneToGive)),
            "of no culture yet"
        );

        let settlers = SimulationID::new_abstract_id("settlers");
        let culture = Culture {
            id: settlers.clone(),
            places: ["Landfall", "Verge"].map(str::to_string).to_vec(),
            leaders: LeaderNames::default(),
        };
        session.world.set_cultures([culture], SEED);
        session.write(|world: &mut WorldMut<'_>| {
            let nation = world.nation_mut(first).unwrap();
            nation.set_culture(Some(settlers));
        });
        let told = session.world().name_for_settlement(first, at(1, 1), &[]);
        session.submit(found(own, None)).expect("a legal founding");
        session.submit(found(next, None)).expect("a legal founding");
        let settlements = session.world().settlements();
        let mut names: Vec<&str> = settlements.iter().map(|(_, it)| it.name()).collect();
        assert_eq!(Some(names[0]), told.as_deref());
        names.sort_unstable();
        assert_eq!(names, ["Landfall", "Verge"]);
    }

    #[test]
    fn test_a_settlement_is_called_as_it_is_asked_to_unless_it_cannot_be() {
        use crate::simulation::settlements::NameRefusal;

        let (mut world, first, second, own, _) = two_nation_world();
        let template = scout_template();
        let next = world.place_unit(Unit::recruit(&template, first, at(4, 4)));
        let mut session = GameSession::new(world, SEED, first);
        session.write(|world: &mut WorldMut<'_>| {
            world.insert_settlement(Settlement::found("Meridian".to_string(), second, at(8, 2)));
        });
        let mut found = |founder, name: &str| {
            let name = Some(name.to_string());
            session.submit(GameCommand::FoundSettlement { founder, name })
        };
        let refused = |refusal| Err(CommandRejection::NameRefused(refusal));
        assert_eq!(found(own, "  "), refused(NameRefusal::Blank));
        assert_eq!(found(own, &"a".repeat(33)), refused(NameRefusal::TooLong));
        // a refusal spends nobody, and nothing says that a rival has one of the name
        assert_eq!(found(own, " Meridian "), Ok(()));
        assert_eq!(found(next, "Meridian"), refused(NameRefusal::Taken));
        assert_eq!(found(next, "New Meridian"), Ok(()));

        let settlements = session.world().settlements();
        let names: Vec<&str> = settlements.iter().map(|(_, it)| it.name()).collect();
        assert_eq!(names, ["Meridian", "Meridian", "New Meridian"]);
    }

    #[test]
    fn test_a_deposit_is_projected_once_its_tile_is_explored() {
        use crate::{
            game::projection::NO_TURNS_LEFT,
            simulation::resources::{
                Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit,
            },
        };

        let (mut world, first, second, own, _) = two_nation_world();
        let mut held = ResourceDataStorage::new();
        held.replenish(Resource::Oil, 340);
        let deposit = world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_oil"),
            at(3, 1),
            held,
            600,
        ));
        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);

        // two tiles off: the scout sees one, so the deposit is not known yet
        assert!(session.snapshot(first).deposits.ids.is_empty());
        let version = session.version();
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            })
            .expect("a legal move");

        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a step must not cost a full snapshot");
        };
        assert_eq!(delta.deposits.ids, vec![deposit.raw()]);
        assert_eq!(delta.deposits.resources, vec![Resource::Oil as u8]);
        // 340 of a kind that comes 600 at most: the middle step
        assert_eq!(delta.deposits.levels, vec![2]);
        assert_eq!(delta.deposits.quantities, vec![340]);
        assert_eq!(delta.deposits.recharges, vec![0]);
        assert_eq!(delta.deposits.turns_left, vec![NO_TURNS_LEFT]);

        // from then on the snapshot carries it, while the other nation still knows nothing of it
        assert_eq!(session.snapshot(first).deposits.ids, vec![deposit.raw()]);
        assert!(session.snapshot(second).deposits.ids.is_empty());
    }

    /// Deal a blow to a unit, the way combat will.
    fn damage(
        session: &mut GameSession,
        unit: UnitId,
        lost: u8,
        suppressed: u8,
    ) -> Option<StrengthOutcome> {
        let mut world = WorldMut::new(&mut session.world, session.journal.pending_mut());
        let outcome = military::damage_unit(
            &mut world,
            unit,
            Damage { lost, suppressed },
            &mut session.events,
        );
        session.journal.commit();
        outcome
    }

    fn strength(session: &GameSession, unit: UnitId) -> (u8, u8, u8) {
        let strength = session.world.units().get(unit).unwrap().strength();
        (strength.active(), strength.suppressed(), strength.lost())
    }

    #[test]
    fn test_suppressed_companies_recover_as_the_turn_of_their_nation_begins() {
        let (mut session, first, _, own, _) = two_nation_session();
        assert_eq!(
            damage(&mut session, own, 1, 2),
            Some(StrengthOutcome::Holding)
        );
        assert_eq!(strength(&session, own), (1, 2, 1));

        let version = session.version();
        resolve_turn(&mut session);
        // the scout's template brings one company back a turn; the lost one stays lost
        assert_eq!(strength(&session, own), (2, 1, 1));
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a turn must not cost a full snapshot");
        };
        let at = delta
            .unit_ids
            .iter()
            .position(|&id| id == own.raw())
            .unwrap();
        assert_eq!(delta.unit_companies[at], 4);
        assert_eq!(delta.unit_suppressed[at], 1);
        assert_eq!(delta.unit_lost[at], 1);

        resolve_turn(&mut session);
        assert_eq!(strength(&session, own), (3, 0, 1));
    }

    /// Notes how many active companies the nation's first unit has each time it plans.
    #[derive(Debug, Default)]
    struct Watcher(Arc<Mutex<Vec<u8>>>);

    impl NationController for Watcher {
        fn name(&self) -> &str {
            "watcher"
        }

        fn plan(&mut self, view: &NationView<'_>, _: StepBudget) -> Vec<GameCommand> {
            let active = view
                .own_units()
                .next()
                .map(|(_, unit)| unit.strength().active());
            self.0.lock().unwrap().extend(active);
            Vec::new()
        }
    }

    #[test]
    fn test_a_rival_plans_with_its_units_recovered_like_the_player() {
        let (mut session, _, second, own, rival) = two_nation_session();
        let seen = Arc::new(Mutex::new(Vec::new()));
        session.set_controller(second, ControllerSlot::Ai(Box::new(Watcher(seen.clone()))));
        // both hit during the player's turn, by the same blow
        damage(&mut session, own, 0, 2);
        damage(&mut session, rival, 0, 2);
        resolve_turn(&mut session);
        assert_eq!(*seen.lock().unwrap(), vec![3], "one back before it planned");
        assert_eq!(strength(&session, rival), (3, 1, 0), "and only that once");
        assert_eq!(strength(&session, own), (3, 1, 0));
    }

    #[test]
    fn test_a_destroyed_unit_is_removed_and_its_owner_told() {
        let (mut session, first, _, own, _) = two_nation_session();
        session.drain_events();
        let version = session.version();
        assert_eq!(
            damage(&mut session, own, 3, 0),
            Some(StrengthOutcome::Holding)
        );
        // suppressing the last company it has left, and then some
        assert_eq!(
            damage(&mut session, own, 0, 2),
            Some(StrengthOutcome::Destroyed)
        );

        assert!(session.world.units().get(own).is_none());
        assert_eq!(damage(&mut session, own, 1, 0), None, "it is gone");
        let tile = session.world.tile_index(at(1, 1)).unwrap();
        assert_eq!(
            session.drain_events(),
            vec![GameEvent::UnitDestroyed {
                unit: own,
                nation: first,
                tile
            }]
        );
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a loss must not cost a full snapshot");
        };
        assert_eq!(delta.units_removed, vec![own.raw()]);
        assert!(session.snapshot(first).unit_ids.is_empty());
    }

    #[test]
    fn test_a_rival_unit_in_sight_shows_its_strength() {
        let (mut session, first, second, _, _) = two_nation_session();
        let mut changes = TurnChanges::new();
        let watched = WorldMut::new(&mut session.world, &mut changes).insert_unit(Unit::recruit(
            &scout_template(),
            second,
            at(2, 1),
        ));
        damage(&mut session, watched, 1, 1);
        session.recompute_fog_of(first);

        let snapshot = session.snapshot(first);
        assert_eq!(snapshot.meta.unit_templates[0].companies, 4);
        let at = snapshot
            .unit_ids
            .iter()
            .position(|&id| id == watched.raw())
            .expect("the rival next door is in sight");
        assert_eq!(snapshot.unit_owners[at], second.raw());
        assert_eq!(
            (
                snapshot.unit_companies[at],
                snapshot.unit_suppressed[at],
                snapshot.unit_lost[at]
            ),
            (4, 1, 1)
        );
    }

    #[test]
    fn test_units_are_projected_with_their_kind_and_points_left() {
        let (mut session, first, _, own, _) = two_nation_session();
        let snapshot = session.snapshot(first);
        // the kind names a template of the meta, which carries the figures the client shows
        assert_eq!(snapshot.meta.unit_templates.len(), 1);
        assert_eq!(snapshot.meta.unit_templates[0].r#type, "scout");
        assert_eq!(snapshot.meta.unit_templates[0].movement, 2);
        assert_eq!(snapshot.unit_kinds, vec![0]);
        assert_eq!(
            snapshot.unit_movement_left,
            vec![points(2)],
            "a fresh turn's points"
        );

        let version = session.version();
        session
            .submit(GameCommand::MoveUnit {
                unit: own,
                path: vec![at(2, 1)],
            })
            .expect("a legal move");
        // spending points reaches the delta: the unit is journaled by the move
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a step must not cost a full snapshot");
        };
        assert_eq!(delta.unit_ids, vec![own.raw()]);
        assert_eq!(delta.unit_movement_left, vec![points(1)]);
    }

    #[test]
    fn test_an_ordered_building_is_projected_with_its_kind_and_level() {
        use crate::simulation::ids::{EntityIndex, SettlementId};

        let (mut session, first, second, own, _) = two_nation_session();
        session
            .submit(GameCommand::FoundSettlement {
                founder: own,
                name: Some("Landfall".to_string()),
            })
            .expect("a legal founding");
        let settlement =
            SettlementId::from_index(session.snapshot(first).settlement_ids[0] as usize);
        laid_out(&mut session, settlement, 2, 1);
        let version = session.version();

        session
            .submit(GameCommand::ConstructBuilding {
                template: SimulationID::new_abstract_id(MINE),
                tile: at(2, 1),
            })
            .expect("a legal construction");
        let building = session
            .world()
            .tile(at(2, 1))
            .unwrap()
            .artificial()
            .buildings()[0];
        assert_eq!(
            session
                .world()
                .buildings()
                .get(building)
                .unwrap()
                .settlement(),
            Some(settlement)
        );

        let snapshot = session.snapshot(first);
        let tile = session.world().tile_index(at(2, 1)).unwrap();
        assert_eq!(snapshot.building_ids.len(), 1);
        assert_eq!(snapshot.building_tiles, vec![tile]);
        assert_eq!(snapshot.building_owners, vec![first.raw()]);
        // its kind names a template of the meta, which is how the client tells a mine from a plant
        let templates: Vec<&str> = snapshot
            .meta
            .building_templates
            .iter()
            .map(|template| template.r#type.as_str())
            .collect();
        assert_eq!(templates, ["mine"]);
        assert_eq!(snapshot.building_kinds, vec![0]);
        assert_eq!(snapshot.building_levels, vec![0], "under construction");

        // the order applied at once, so a client one version behind gets it as a delta
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a construction must not cost a full snapshot");
        };
        assert_eq!(delta.building_ids, snapshot.building_ids);
        assert_eq!(delta.building_kinds, vec![0]);
        assert!(delta.buildings_removed.is_empty());

        // and a nation that never saw the tile knows nothing of it
        assert!(session.snapshot(second).building_ids.is_empty());
    }

    const PLANT: &str = "plant";
    const DRILL: &str = "drill";

    fn level(
        credits: ResourceQuantity,
        turns: u16,
        metals: ResourceQuantity,
    ) -> crate::simulation::buildings::BuildingLevel {
        crate::simulation::buildings::BuildingLevel {
            cost: [(Resource::Credits, credits)]
                .into_iter()
                .filter(|&(_, n)| n > 0)
                .collect(),
            turns,
            maintenance: Default::default(),
            production: [(Resource::Metals, metals)]
                .into_iter()
                .filter(|&(_, n)| n > 0)
                .collect(),
            housing: 0,
            stores: Default::default(),
            outpost: None,
            sprite: String::new(),
        }
    }

    /// Two levels, paid in credits: 40 and 2 turns for the first, 60 and 3 for the second.
    fn plant_template() -> BuildingTemplate {
        BuildingTemplate::new(
            SimulationID::new_abstract_id(PLANT),
            PLANT.to_string(),
            None,
            vec![level(40, 2, 0), level(60, 3, 0)],
        )
    }

    /// An extractor of metals: free, a turn per level.
    fn drill_template() -> BuildingTemplate {
        BuildingTemplate::new(
            SimulationID::new_abstract_id(DRILL),
            DRILL.to_string(),
            Some(Resource::Metals),
            vec![level(0, 1, 4)],
        )
    }

    /// The first nation settled at (1, 1) - which claims the ring around it - holding `credits`. In
    /// that ring: water at (0, 1), metals at (2, 2), metals run dry at (1, 2), oil at (2, 0); (2, 1)
    /// and (1, 0) are plain land, both laid out as districts of the settlement.
    fn builders_session(
        credits: ResourceQuantity,
    ) -> (GameSession, NationId, NationId, SettlementId) {
        let (mut world, first, second, own, _) = two_nation_world();
        world.register_building_template(plant_template());
        world.register_building_template(drill_template());
        let kinds: Vec<TerrainKind> = world
            .shape()
            .coords()
            .map(|coords| {
                if coords == at(0, 1) {
                    TerrainKind::ShallowWater
                } else {
                    TerrainKind::Flat
                }
            })
            .collect();
        world.paint_terrain(&kinds);
        for (resource, stock, col, row) in [
            (Resource::Metals, 300, 2, 2),
            (Resource::Metals, 0, 1, 2),
            (Resource::Oil, 300, 2, 0),
        ] {
            let mut held = ResourceDataStorage::new();
            held.replenish(resource, stock);
            world.place_deposit(ResourceDeposit::new(
                SimulationID::new_abstract_id("deposit"),
                at(col, row),
                held,
                600,
            ));
        }
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut world, &mut changes)
            .nation_mut(first)
            .unwrap()
            .resources_mut()
            .replenish(Resource::Credits, credits);

        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);
        session
            .submit(GameCommand::FoundSettlement {
                founder: own,
                name: Some("Landfall".to_string()),
            })
            .expect("a legal founding");
        let settlement = session.world().settlements().ids().next().unwrap();
        laid_out(&mut session, settlement, 2, 1);
        laid_out(&mut session, settlement, 1, 0);
        session.drain_events();
        (session, first, second, settlement)
    }

    fn construct(
        session: &mut GameSession,
        template: &str,
        col: i16,
        row: i16,
    ) -> Result<(), CommandRejection> {
        session.submit(GameCommand::ConstructBuilding {
            template: SimulationID::new_abstract_id(template),
            tile: at(col, row),
        })
    }

    fn upgrade(session: &mut GameSession, building: BuildingId) -> Result<(), CommandRejection> {
        session.submit(GameCommand::UpgradeBuilding { building })
    }

    fn building_at(session: &GameSession, col: i16, row: i16) -> BuildingId {
        session
            .world()
            .tile(at(col, row))
            .unwrap()
            .artificial()
            .buildings()[0]
    }

    fn credits(session: &GameSession, nation: NationId) -> ResourceQuantity {
        session
            .world()
            .nations()
            .get(nation)
            .unwrap()
            .resources()
            .quantity_of(Resource::Credits)
    }

    /// Run a building's works to completion, as the Economy phase does once it advances them.
    fn finish_works(session: &mut GameSession, building: BuildingId) {
        let mut changes = TurnChanges::new();
        let mut world = WorldMut::new(&mut session.world, &mut changes);
        let target = world.building_mut(building).unwrap();
        while target.works().is_some() {
            target.advance_works();
        }
    }

    #[test]
    fn test_a_building_is_ordered_on_the_nations_own_land() {
        let (mut session, first, _, settlement) = builders_session(100);

        construct(&mut session, PLANT, 2, 1).expect("own land, free, affordable");

        let building = building_at(&session, 2, 1);
        let ordered = session.world().buildings().get(building).unwrap();
        assert_eq!(ordered.level(), 0, "under construction");
        assert_eq!(
            ordered
                .works()
                .map(|works| (works.turns_left(), works.turns_total())),
            Some((2, 2)),
            "level 1's turns"
        );
        assert_eq!(
            (ordered.owner(), ordered.settlement()),
            (first, Some(settlement))
        );
        assert_eq!(credits(&session, first), 60, "level 1's 40, paid at once");
        let started = session.drain_events().into_iter().any(|event| {
            event
                == GameEvent::ConstructionStarted {
                    nation: first,
                    building,
                    settlement: Some(settlement),
                }
        });
        assert!(started);
    }

    #[test]
    fn test_a_building_needs_free_land_the_nation_owns() {
        let (mut session, ..) = builders_session(1000);
        let refused = |reason| Err(CommandRejection::IllegalPlacement { reason });

        assert_eq!(
            construct(&mut session, PLANT, 5, 5),
            refused("the tile is not the nation's land")
        );
        assert_eq!(
            construct(&mut session, PLANT, 1, -1),
            refused("the tile is off the map")
        );
        assert_eq!(
            construct(&mut session, PLANT, 0, 1),
            refused("a building cannot stand on water")
        );
        construct(&mut session, PLANT, 2, 1).expect("plain land");
        assert_eq!(
            construct(&mut session, PLANT, 2, 1),
            refused("the tile is already built on"),
            "one building per tile"
        );
        assert_eq!(
            construct(&mut session, PLANT, 1, 1),
            Err(CommandRejection::NoDistrict),
            "nor on the settlement's own tile, where no district is laid out"
        );
        assert_eq!(
            construct(&mut session, "nothing", 1, 0),
            Err(CommandRejection::UnknownDefinition(
                SimulationID::new_abstract_id("nothing")
            ))
        );
    }

    #[test]
    fn test_an_extractor_stands_on_a_deposit_of_its_resource_with_something_left() {
        let (mut session, ..) = builders_session(0);
        let missing = Err(CommandRejection::MissingDeposit {
            resource: Resource::Metals,
        });

        assert_eq!(
            construct(&mut session, DRILL, 2, 1),
            missing,
            "no deposit at all"
        );
        assert_eq!(
            construct(&mut session, DRILL, 2, 0),
            missing,
            "oil is no metals"
        );
        assert_eq!(
            construct(&mut session, DRILL, 1, 2),
            missing,
            "metals run dry"
        );
        construct(&mut session, DRILL, 2, 2).expect("on its deposit");

        // it draws once it works: ordering it took nothing out
        let deposit = session.world().tile(at(2, 2)).unwrap().natural().deposits()[0];
        let held = session.world().deposits().get(deposit).unwrap().amount();
        assert_eq!(held, 300);
    }

    #[test]
    fn test_a_building_on_a_district_belongs_to_its_settlement() {
        let (mut session, first, _, landfall) = builders_session(1000);
        let mut changes = TurnChanges::new();
        let scout = WorldMut::new(&mut session.world, &mut changes).insert_unit(Unit::recruit(
            &scout_template(),
            first,
            at(3, 1),
        ));
        session
            .submit(GameCommand::FoundSettlement {
                founder: scout,
                name: Some("Foothold".to_string()),
            })
            .expect("a legal founding");
        let foothold = session
            .world()
            .settlements()
            .ids()
            .find(|&id| id != landfall)
            .unwrap();
        // between the two, as near one as the other: the nearest would be Landfall, the lower ID
        laid_out(&mut session, foothold, 2, 1);

        construct(&mut session, PLANT, 2, 1).unwrap();

        let building = building_at(&session, 2, 1);
        let settlement = session
            .world()
            .buildings()
            .get(building)
            .unwrap()
            .settlement();
        assert_eq!(settlement, Some(foothold));
    }

    #[test]
    fn test_an_extractor_belongs_to_the_nearest_settlement() {
        let (mut session, first, _, landfall) = builders_session(1000);
        let mut changes = TurnChanges::new();
        let scout = WorldMut::new(&mut session.world, &mut changes).insert_unit(Unit::recruit(
            &scout_template(),
            first,
            at(5, 1),
        ));
        session
            .submit(GameCommand::FoundSettlement {
                founder: scout,
                name: Some("Foothold".to_string()),
            })
            .expect("a legal founding");
        let foothold = session
            .world()
            .settlements()
            .ids()
            .find(|&id| id != landfall)
            .unwrap();
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 100);
        session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit"),
            at(4, 1),
            stock,
            600,
        ));

        construct(&mut session, DRILL, 2, 2).unwrap();
        construct(&mut session, DRILL, 4, 1).unwrap();

        let settlement_of = |col, row| {
            let building = building_at(&session, col, row);
            session
                .world()
                .buildings()
                .get(building)
                .unwrap()
                .settlement()
        };
        assert_eq!(
            settlement_of(2, 2),
            Some(landfall),
            "one tile from Landfall, three from Foothold"
        );
        assert_eq!(
            settlement_of(4, 1),
            Some(foothold),
            "and the other way round"
        );
    }

    #[test]
    fn test_a_nation_without_a_settlement_cannot_build() {
        let (mut world, first, ..) = two_nation_world();
        world.register_building_template(drill_template());
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 100);
        world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit"),
            at(2, 1),
            stock,
            600,
        ));
        let mut changes = TurnChanges::new();
        // land of its own, handed over rather than claimed by a founding
        WorldMut::new(&mut world, &mut changes)
            .tile_mut(at(2, 1))
            .unwrap()
            .artificial_mut()
            .set_owner(Some(first));
        let mut session = GameSession::new(world, SEED, first);

        // an extractor, since anything else needs a district, which needs a settlement
        assert_eq!(
            construct(&mut session, DRILL, 2, 1),
            Err(CommandRejection::NoSettlement)
        );
    }

    #[test]
    fn test_a_building_is_paid_in_full_or_not_at_all() {
        let (mut session, first, ..) = builders_session(39);

        assert_eq!(
            construct(&mut session, PLANT, 2, 1),
            Err(CommandRejection::InsufficientResources {
                resource: Resource::Credits,
                missing: 1,
            })
        );
        assert_eq!(credits(&session, first), 39, "nothing taken");
        assert!(
            session
                .world()
                .tile(at(2, 1))
                .unwrap()
                .artificial()
                .buildings()
                .is_empty()
        );

        // exactly what it costs is enough, and all of it goes
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .nation_mut(first)
            .unwrap()
            .resources_mut()
            .replenish(Resource::Credits, 1);
        construct(&mut session, PLANT, 2, 1).expect("40 for 40");
        assert_eq!(credits(&session, first), 0);
    }

    #[test]
    fn test_a_building_is_raised_one_level_at_a_time() {
        let (mut session, first, second, _) = builders_session(1000);
        construct(&mut session, PLANT, 2, 1).unwrap();
        let building = building_at(&session, 2, 1);

        assert_eq!(
            upgrade(&mut session, building),
            Err(CommandRejection::WorksUnderWay),
            "it is still being built"
        );

        finish_works(&mut session, building);
        session.drain_events();
        upgrade(&mut session, building).expect("level 1 stands, level 2 to go");
        let raised = session.world().buildings().get(building).unwrap();
        assert_eq!(raised.level(), 1, "it works at level 1 while it is raised");
        assert_eq!(
            raised
                .works()
                .map(|works| (works.turns_left(), works.turns_total())),
            Some((3, 3)),
            "level 2's turns"
        );
        assert_eq!(credits(&session, first), 1000 - 40 - 60);
        assert!(session.drain_events().contains(&GameEvent::UpgradeStarted {
            nation: first,
            building,
            level: 2,
        }));

        assert_eq!(
            upgrade(&mut session, building),
            Err(CommandRejection::WorksUnderWay),
            "one level at a time"
        );
        finish_works(&mut session, building);
        assert_eq!(
            session.world().buildings().get(building).unwrap().level(),
            2
        );
        assert_eq!(
            upgrade(&mut session, building),
            Err(CommandRejection::AtMaxLevel)
        );
        assert_eq!(credits(&session, first), 900, "and refusals cost nothing");

        let mut changes = TurnChanges::new();
        let rivals =
            WorldMut::new(&mut session.world, &mut changes).insert_building(Building::order(
                SimulationID::new_abstract_id(PLANT),
                second,
                SettlementId::from_index(0),
                at(8, 6),
                1,
            ));
        assert_eq!(
            upgrade(&mut session, rivals),
            Err(CommandRejection::NotYours(EntityRef::Building(rivals)))
        );
        let nowhere = BuildingId::from_index(99);
        assert_eq!(
            upgrade(&mut session, nowhere),
            Err(CommandRejection::UnknownEntity(EntityRef::Building(
                nowhere
            )))
        );
    }

    /// District terms for the tests: `credits`, and `step` more for each district the settlement
    /// has, in `turns`; none past `most`.
    #[derive(Debug)]
    struct Districts {
        credits: ResourceQuantity,
        step: ResourceQuantity,
        turns: u16,
        most: u8,
    }

    impl DistrictRules for Districts {
        fn terms(&self, site: &DistrictSite) -> Result<DistrictTerms, String> {
            if site.districts >= self.most {
                return Err(format!("{} is all it takes", self.most));
            }
            let credits = self.credits + self.step * ResourceQuantity::from(site.districts);
            Ok(DistrictTerms {
                cost: [(Resource::Credits, credits)].into(),
                turns: self.turns,
            })
        }
    }

    /// `builders_session`, with district terms of 30 credits and 10 more per district, in 2 turns,
    /// 4 districts at most: its settlement has 2.
    fn districts_session(credits: ResourceQuantity) -> (GameSession, NationId, SettlementId) {
        let (mut session, first, _, settlement) = builders_session(credits);
        session.world.set_district_rules(Box::new(Districts {
            credits: 30,
            step: 10,
            turns: 2,
            most: 4,
        }));
        (session, first, settlement)
    }

    fn lay_out(
        session: &mut GameSession,
        settlement: SettlementId,
        col: i16,
        row: i16,
    ) -> Result<(), CommandRejection> {
        session.submit(GameCommand::LayOutDistrict {
            settlement,
            tile: at(col, row),
        })
    }

    fn district_at(session: &GameSession, col: i16, row: i16) -> Option<District> {
        session
            .world()
            .tile(at(col, row))
            .unwrap()
            .artificial()
            .district()
            .copied()
    }

    #[test]
    fn test_a_building_that_extracts_nothing_stands_on_a_district() {
        let (mut session, ..) = builders_session(1000);

        assert_eq!(
            construct(&mut session, PLANT, 2, 0),
            Err(CommandRejection::NoDistrict),
            "free land of its own, but no district on it"
        );
        construct(&mut session, DRILL, 2, 2)
            .expect("an extractor needs its deposit, not a district");
        construct(&mut session, PLANT, 2, 1).expect("on a district");
    }

    fn set_owner(session: &mut GameSession, owner: Option<NationId>, col: i16, row: i16) {
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .tile_mut(at(col, row))
            .unwrap()
            .artificial_mut()
            .set_owner(owner);
    }

    fn owner_at(session: &GameSession, col: i16, row: i16) -> Option<NationId> {
        let tile = session.world().tile(at(col, row)).unwrap();
        tile.artificial().owner()
    }

    fn misplaced(reason: &'static str) -> Result<(), CommandRejection> {
        Err(CommandRejection::IllegalPlacement { reason })
    }

    #[test]
    fn test_a_district_is_laid_out_on_free_land_next_to_its_settlement_first() {
        let (mut session, first, landfall) = districts_session(1000);
        let mut changes = TurnChanges::new();
        let theirs = WorldMut::new(&mut session.world, &mut changes).insert_settlement(
            crate::simulation::settlements::Settlement::found(
                "Theirs".to_string(),
                NationId::from_index(1),
                at(8, 6),
            ),
        );
        // a tile of its ring in a rival's hands
        set_owner(&mut session, Some(NationId::from_index(1)), 2, 0);
        construct(&mut session, DRILL, 2, 2).unwrap();

        let unknown = SettlementId::from_index(99);
        assert_eq!(
            lay_out(&mut session, unknown, 2, 1),
            Err(CommandRejection::UnknownEntity(EntityRef::Settlement(
                unknown
            )))
        );
        assert_eq!(
            lay_out(&mut session, theirs, 7, 6),
            Err(CommandRejection::NotYours(EntityRef::Settlement(theirs)))
        );
        assert_eq!(
            lay_out(&mut session, landfall, 1, -1),
            misplaced("the tile is off the map")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 4, 1),
            misplaced("a district is laid out within two tiles of its settlement")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 1, 1),
            misplaced("a district is laid out within two tiles of its settlement"),
            "not on the settlement's own tile"
        );
        assert_eq!(
            lay_out(&mut session, landfall, 3, 1),
            misplaced("the tiles next to the settlement come first")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 2, 0),
            misplaced("the tile is a rival's land")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 0, 1),
            misplaced("a district cannot be laid out on water")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 2, 1),
            misplaced("a district is already laid out on the tile")
        );
        assert_eq!(
            lay_out(&mut session, landfall, 2, 2),
            misplaced("the tile is already built on")
        );

        // what the rival gives up is nobody's: a district claims it
        set_owner(&mut session, None, 2, 0);
        lay_out(&mut session, landfall, 2, 0).expect("nobody's land next to it");
        assert_eq!(owner_at(&session, 2, 0), Some(first));
        lay_out(&mut session, landfall, 1, 2)
            .expect("free land of its own next to it, deposit or not");
    }

    /// The districts of `districts_session` without a limit, all the tiles next to its settlement taken:
    /// (0, 1) is water, a drill stands on (2, 2) and the others have districts.
    fn full_ring_session() -> (GameSession, NationId, SettlementId) {
        let (mut session, first, landfall) = districts_session(5000);
        session.world.set_district_rules(Box::new(Districts {
            credits: 10,
            step: 0,
            turns: 1,
            most: u8::MAX,
        }));
        construct(&mut session, DRILL, 2, 2).unwrap();
        lay_out(&mut session, landfall, 2, 0).unwrap();
        assert_eq!(
            lay_out(&mut session, landfall, 3, 1),
            misplaced("the tiles next to the settlement come first"),
            "one short of all"
        );
        lay_out(&mut session, landfall, 1, 2).unwrap();
        (session, first, landfall)
    }

    #[test]
    fn test_with_every_tile_next_to_it_taken_a_settlement_grows_into_the_second_ring_and_no_further()
     {
        let (mut session, first, landfall) = full_ring_session();
        assert_eq!(owner_at(&session, 3, 1), None);
        lay_out(&mut session, landfall, 3, 1).expect("the second ring");
        assert_eq!(owner_at(&session, 3, 1), Some(first), "it claims its tile");
        assert_eq!(owner_at(&session, 3, 0), None, "and no other");
        assert_eq!(
            lay_out(&mut session, landfall, 4, 1),
            misplaced("a district is laid out within two tiles of its settlement")
        );
        assert_eq!(
            session.world().district_site(landfall).unwrap().districts,
            5,
            "it counts with those next to it"
        );

        // laid out in its turn, and as good a building slot as any
        resolve_turn(&mut session);
        assert!(district_at(&session, 3, 1).unwrap().is_laid_out());
        construct(&mut session, PLANT, 3, 1).unwrap();
        let building = building_at(&session, 3, 1);
        let plant = session.world().buildings().get(building).unwrap();
        assert_eq!(plant.settlement(), Some(landfall));

        // with room next to it again, that room comes first - and it keeps what it has further out
        let drill = building_at(&session, 2, 2);
        session
            .submit(GameCommand::DemolishBuilding { building: drill })
            .unwrap();
        assert_eq!(
            lay_out(&mut session, landfall, 3, 0),
            misplaced("the tiles next to the settlement come first")
        );
        assert!(district_at(&session, 3, 1).is_some());
        // what a rival holds next to it is no room
        set_owner(&mut session, Some(NationId::from_index(1)), 2, 2);
        lay_out(&mut session, landfall, 3, 0).expect("nothing left to lay out next to it");
    }

    #[test]
    fn test_a_settlement_does_not_grow_over_ground_its_nation_never_saw() {
        let (mut world, first, _, own, _) = two_nation_world();
        // a forest next to where it settles hides what lies past it
        let vegetation: Vec<Vegetation> = world
            .shape()
            .coords()
            .map(
                |coords| match coords == at(2, 1) || coords == at(2, 0) || coords == at(2, 2) {
                    true => Vegetation::Forest,
                    false => Vegetation::None,
                },
            )
            .collect();
        world.paint_vegetation(&vegetation);
        world.set_district_rules(Box::new(Districts {
            credits: 0,
            step: 0,
            turns: 1,
            most: u8::MAX,
        }));
        let mut session = GameSession::new(world, SEED, first);
        fill_with_stub_ai(&mut session);
        session
            .submit(GameCommand::FoundSettlement {
                founder: own,
                name: Some("Landfall".to_string()),
            })
            .unwrap();
        let landfall = session.world().settlements().ids().next().unwrap();
        for (col, row) in [(0, 1), (2, 1), (1, 0), (2, 0), (1, 2), (2, 2)] {
            lay_out(&mut session, landfall, col, row).unwrap();
        }
        assert_eq!(
            lay_out(&mut session, landfall, 3, 1),
            misplaced("the tile is unexplored")
        );
        lay_out(&mut session, landfall, 1, 3).expect("in sight, on the open side");
    }

    #[test]
    fn test_the_viewer_is_shown_where_its_next_district_can_go() {
        let (mut session, first, landfall) = districts_session(1000);
        let offer = |session: &GameSession| {
            let mut offers = session
                .snapshot(first)
                .meta
                .nations
                .remove(0)
                .district_offers;
            let offer = offers.remove(0);
            (offer.sites, offer.rings)
        };
        let tiles = |session: &GameSession, tiles: &[(i16, i16)]| -> Vec<u32> {
            let index = |&(col, row)| session.world().tile_index(at(col, row)).unwrap();
            tiles.iter().map(index).collect()
        };
        let next_to_it = tiles(&session, &[(2, 0), (1, 2), (2, 2)]);
        assert_eq!(offer(&session), (next_to_it, 1));

        (session, _, _) = full_ring_session();
        let (sites, rings) = offer(&session);
        assert_eq!(rings, 2);
        // the map wraps around, and stops above row 0
        let second = tiles(
            &session,
            &[
                (0, 0),
                (3, 0),
                (3, 1),
                (9, 1),
                (0, 2),
                (3, 2),
                (0, 3),
                (1, 3),
                (2, 3),
            ],
        );
        assert_eq!(sites, second);
        for &site in &sites {
            let tile = session.world().tile_coords(site).unwrap();
            let order = GameCommand::LayOutDistrict {
                settlement: landfall,
                tile,
            };
            session.submit(order).expect("shown, so it is taken");
        }
        assert_eq!(offer(&session), (Vec::new(), 2), "nowhere left");
    }

    #[test]
    fn test_a_district_is_paid_at_once_and_built_on_once_its_turns_pass() {
        let (mut session, first, landfall) = districts_session(100);

        lay_out(&mut session, landfall, 2, 0).expect("a legal district");
        assert_eq!(
            credits(&session, first),
            50,
            "30, and 10 for each of the 2 it has"
        );
        let district = district_at(&session, 2, 0).unwrap();
        assert_eq!(district.settlement(), landfall);
        assert_eq!(
            district
                .works()
                .map(|works| (works.turns_left(), works.turns_total())),
            Some((2, 2))
        );
        assert!(session.drain_events().contains(&GameEvent::Log {
            nation: Some(first),
            message: "Landfall lays out a district.".to_string(),
        }));
        assert_eq!(
            construct(&mut session, PLANT, 2, 0),
            Err(CommandRejection::IllegalPlacement {
                reason: "a district is still being laid out on the tile",
            })
        );

        resolve_turn(&mut session);
        assert!(!district_at(&session, 2, 0).unwrap().is_laid_out());
        session.drain_events();
        resolve_turn(&mut session);
        assert!(district_at(&session, 2, 0).unwrap().is_laid_out());
        assert!(session.drain_events().contains(&GameEvent::Log {
            nation: Some(first),
            message: "A district of Landfall is laid out.".to_string(),
        }));

        construct(&mut session, PLANT, 2, 0).expect("built on once laid out");
        let building = building_at(&session, 2, 0);
        let settlement = session
            .world()
            .buildings()
            .get(building)
            .unwrap()
            .settlement();
        assert_eq!(settlement, Some(landfall));
    }

    #[test]
    fn test_a_district_is_projected_in_its_tiles_flags() {
        let (mut session, first, landfall) = districts_session(100);
        let index = session.world().tile_index(at(2, 0)).unwrap() as usize;
        let both = tile_flags::DISTRICT | tile_flags::DISTRICT_WORKS;
        let flags = |session: &GameSession| session.snapshot(first).tile_flags[index] & both;
        // and with its settlement, which knows how long it still takes
        let turns = |session: &GameSession| {
            let settlement = session.snapshot(first).meta.settlements.remove(0);
            let districts = settlement.holdings.expect("the viewer's own").districts;
            let ours = districts
                .into_iter()
                .find(|district| district.tile as usize == index);
            ours.map(|district| (district.turns_left, district.turns_total))
        };
        assert_eq!((flags(&session), turns(&session)), (0, None));
        let version = session.version();

        lay_out(&mut session, landfall, 2, 0).unwrap();
        assert_eq!(flags(&session), both, "being laid out");
        assert_eq!(turns(&session), Some((2, 2)));
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a district must not cost a full snapshot");
        };
        let position = delta
            .tile_indices
            .iter()
            .position(|&tile| tile as usize == index)
            .expect("its tile is in the delta");
        assert_eq!(delta.tile_flags[position] & both, both);

        resolve_turn(&mut session);
        assert_eq!(turns(&session), Some((1, 2)));
        resolve_turn(&mut session);
        assert_eq!(flags(&session), tile_flags::DISTRICT, "laid out");
        assert_eq!(turns(&session), Some((0, 0)));
    }

    #[test]
    fn test_a_finished_districts_street_is_projected_to_whoever_explored_it() {
        let (mut session, first, landfall) = districts_session(100);
        let second = NationId::from_index(1);
        // north-east of Landfall, whose street goes south-west to it
        let [seat, district] =
            [at(1, 1), at(2, 0)].map(|tile| session.world().tile_index(tile).unwrap() as usize);
        lay_out(&mut session, landfall, 2, 0).unwrap();
        resolve_turn(&mut session);
        let before = session.snapshot(first).tile_roads;
        assert_eq!(before[district], 0, "still being laid out");
        let version = session.version();
        resolve_turn(&mut session);

        let roads = session.snapshot(first).tile_roads;
        assert_eq!(roads[district], 1 << 3);
        assert_eq!(roads[seat], before[seat] | 1 << 0);
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a street must not cost a full snapshot");
        };
        for tile in [seat, district] {
            let position = delta.tile_indices.binary_search(&(tile as u32)).unwrap();
            assert_eq!(delta.tile_roads[position], roads[tile]);
        }
        let rivals = session.snapshot(second).tile_roads;
        assert_eq!((rivals[seat], rivals[district]), (0, 0), "never seen");
    }

    #[test]
    fn test_the_scenarios_rules_set_a_districts_terms_or_refuse_it() {
        let (mut session, _, _, landfall) = builders_session(1000);
        assert_eq!(
            lay_out(&mut session, landfall, 2, 0),
            Err(CommandRejection::DistrictRefused(
                "the scenario defines no districts".to_string()
            ))
        );

        let (mut session, first, landfall) = districts_session(109);
        assert_eq!(
            session.world().district_site(landfall),
            Some(DistrictSite {
                settlement: landfall,
                stage: SettlementStage::Foothold,
                capital: true,
                districts: 2,
                population: 0,
            }),
            "what the rules are handed: a capital of no one yet, with 2 districts"
        );
        lay_out(&mut session, landfall, 2, 0).expect("50 for the third");
        assert_eq!(
            lay_out(&mut session, landfall, 1, 2),
            Err(CommandRejection::InsufficientResources {
                resource: Resource::Credits,
                missing: 1,
            }),
            "60 for the fourth"
        );
        assert_eq!(district_at(&session, 1, 2), None, "nothing laid out");
        assert_eq!(credits(&session, first), 59, "nor taken");

        give(&mut session, first, Resource::Credits, 1);
        lay_out(&mut session, landfall, 1, 2).expect("60 for 60");
        assert_eq!(
            lay_out(&mut session, landfall, 2, 2),
            Err(CommandRejection::DistrictRefused(
                "4 is all it takes".to_string()
            ))
        );

        // works take a turn at least, whatever the rules say
        session.world.set_district_rules(Box::new(Districts {
            credits: 0,
            step: 0,
            turns: 0,
            most: 6,
        }));
        assert_eq!(
            lay_out(&mut session, landfall, 2, 2),
            Err(CommandRejection::DistrictRefused(
                "laying out a district takes at least a turn".to_string()
            ))
        );
    }

    fn upgrade_settlement(
        session: &mut GameSession,
        settlement: SettlementId,
    ) -> Result<(), CommandRejection> {
        session.submit(GameCommand::UpgradeSettlement { settlement })
    }

    fn populate(session: &mut GameSession, settlement: SettlementId, people: u32) {
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes).set_population(settlement, people);
    }

    fn stage_of(session: &GameSession, settlement: SettlementId) -> SettlementStage {
        session
            .world()
            .settlements()
            .get(settlement)
            .unwrap()
            .stage()
    }

    /// `districts_session`, its settlements taking 2 districts as footholds and 3 as colonies,
    /// which takes 500 people, 40 credits and 2 turns, and draws 2 electricity rather than 1.
    fn colony_session(
        credits: ResourceQuantity,
        base: ResourceQuantity,
    ) -> (GameSession, NationId, SettlementId) {
        let (mut session, first, landfall) = districts_session(credits);
        session
            .world
            .set_settlement_levels(SettlementLevels::new(vec![
                SettlementLevel {
                    districts: DistrictCap::flat(2),
                    power_demand: 1,
                    ..SettlementLevel::default()
                },
                SettlementLevel {
                    people: 500,
                    cost: [(Resource::Credits, 40)].into(),
                    turns: 2,
                    districts: DistrictCap::flat(3),
                    power_demand: 2,
                    ..SettlementLevel::default()
                },
            ]));
        set_power_supply(&mut session, first, base);
        (session, first, landfall)
    }

    #[test]
    fn test_a_settlement_with_the_people_for_it_is_raised_a_level_which_lets_more_districts_in() {
        let (mut session, first, landfall) = colony_session(100, 2);
        assert_eq!(
            lay_out(&mut session, landfall, 2, 0),
            Err(CommandRejection::DistrictRefused(
                "its level, foothold, takes 2 districts at most".to_string()
            ))
        );
        populate(&mut session, landfall, 499);
        assert_eq!(
            upgrade_settlement(&mut session, landfall),
            Err(CommandRejection::TooFewPeople { missing: 1 })
        );

        populate(&mut session, landfall, 500);
        session.drain_events();
        upgrade_settlement(&mut session, landfall).expect("enough people, enough credits");
        assert_eq!(credits(&session, first), 60, "paid at once");
        assert_eq!(
            session.drain_events(),
            [GameEvent::SettlementUpgradeStarted {
                nation: first,
                settlement: landfall,
                stage: SettlementStage::Colony,
            }]
        );
        assert_eq!(
            upgrade_settlement(&mut session, landfall),
            Err(CommandRejection::WorksUnderWay)
        );
        assert_eq!(grid(&session, first).coming, -1, "a colony draws one more");

        resolve_turn(&mut session);
        assert_eq!(stage_of(&session, landfall), SettlementStage::Foothold);
        // it takes the people to start, not to go on
        populate(&mut session, landfall, 0);
        session.drain_events();
        resolve_turn(&mut session);
        assert_eq!(stage_of(&session, landfall), SettlementStage::Colony);
        let raised = GameEvent::SettlementUpgraded {
            nation: first,
            settlement: landfall,
            stage: SettlementStage::Colony,
        };
        assert!(session.drain_events().contains(&raised));
        assert_eq!(grid(&session, first).settlements, 2);
        assert_eq!(
            session.world().district_site(landfall).unwrap().stage,
            SettlementStage::Colony
        );

        lay_out(&mut session, landfall, 2, 0).expect("a third, 50 credits");
        assert_eq!(
            upgrade_settlement(&mut session, landfall),
            Err(CommandRejection::AtMaxLevel)
        );
    }

    #[test]
    fn test_more_people_let_more_districts_in_up_to_what_the_level_takes() {
        let (mut session, first, landfall) = districts_session(1000);
        session
            .world
            .set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                districts: DistrictCap {
                    from: 2,
                    to: 3,
                    per: 500,
                },
                ..SettlementLevel::default()
            }]));
        let shown = |session: &GameSession| {
            let holdings = session.snapshot(first).meta.settlements.remove(0).holdings;
            let holdings = holdings.expect("the viewer's own");
            (holdings.most_districts, holdings.more_districts_at)
        };
        populate(&mut session, landfall, 499);
        assert_eq!(shown(&session), (2, Some(500)));
        assert_eq!(
            lay_out(&mut session, landfall, 2, 0),
            Err(CommandRejection::DistrictRefused(
                "a foothold needs 500 people for more than 2 districts".to_string()
            ))
        );

        populate(&mut session, landfall, 500);
        assert_eq!(shown(&session), (3, None));
        lay_out(&mut session, landfall, 2, 0).expect("a third");
        populate(&mut session, landfall, 5000);
        assert_eq!(
            lay_out(&mut session, landfall, 1, 2),
            Err(CommandRejection::DistrictRefused(
                "its level, foothold, takes 3 districts at most".to_string()
            ))
        );

        // people leaving take no district with them
        populate(&mut session, landfall, 10);
        assert_eq!(shown(&session), (2, Some(500)));
        assert_eq!(session.world().districts_of(landfall).len(), 3);
    }

    #[test]
    fn test_the_viewer_is_shown_the_level_of_its_settlement_the_next_one_and_its_works() {
        let (mut session, first, landfall) = colony_session(100, 2);
        populate(&mut session, landfall, 500);
        let shown = |session: &GameSession| {
            let holdings = session.snapshot(first).meta.settlements.remove(0).holdings;
            let holdings = holdings.expect("the viewer's own");
            (
                (holdings.level.stage, holdings.level.rules.districts.to),
                holdings
                    .next_level
                    .map(|next| (next.stage, next.rules.people, next.rules.districts.to)),
                (holdings.turns_left, holdings.turns_total),
            )
        };
        let (foothold, colony) = (SettlementStage::Foothold, SettlementStage::Colony);
        let next = Some((colony, 500, 3));
        assert_eq!(shown(&session), ((foothold, 2), next, (0, 0)));

        upgrade_settlement(&mut session, landfall).unwrap();
        assert_eq!(shown(&session), ((foothold, 2), next, (2, 2)));
        resolve_turn(&mut session);
        assert_eq!(shown(&session), ((foothold, 2), next, (1, 2)));
        resolve_turn(&mut session);
        assert_eq!(shown(&session), ((colony, 3), None, (0, 0)));
    }

    #[test]
    fn test_raising_a_settlement_takes_what_it_costs_and_being_its_owner() {
        let (mut session, first, landfall) = colony_session(39, 2);
        populate(&mut session, landfall, 500);
        assert_eq!(
            upgrade_settlement(&mut session, landfall),
            Err(CommandRejection::InsufficientResources {
                resource: Resource::Credits,
                missing: 1,
            })
        );
        assert_eq!(credits(&session, first), 39);

        let mut changes = TurnChanges::new();
        let rivals = WorldMut::new(&mut session.world, &mut changes).insert_settlement(
            Settlement::found("Meridian".to_string(), NationId::from_index(1), at(8, 2)),
        );
        assert_eq!(
            upgrade_settlement(&mut session, rivals),
            Err(CommandRejection::NotYours(EntityRef::Settlement(rivals)))
        );
        let nowhere = SettlementId::from_index(99);
        assert_eq!(
            upgrade_settlement(&mut session, nowhere),
            Err(CommandRejection::UnknownEntity(EntityRef::Settlement(
                nowhere
            )))
        );
    }

    #[test]
    fn test_a_settlement_in_the_dark_is_raised_once_it_has_light() {
        let (mut session, first, landfall) = colony_session(40, 0);
        populate(&mut session, landfall, 500);
        upgrade_settlement(&mut session, landfall).unwrap();
        for _ in 0..3 {
            resolve_turn_unguarded(&mut session);
        }
        let turns_left = |session: &GameSession| {
            let settlement = session.world().settlements().get(landfall).unwrap();
            settlement.works().map(|works| works.turns_left())
        };
        assert_eq!(turns_left(&session), Some(2), "its works wait");

        set_power_supply(&mut session, first, 1);
        resolve_turn(&mut session);
        resolve_turn(&mut session);
        assert_eq!(stage_of(&session, landfall), SettlementStage::Colony);
    }

    #[test]
    fn test_a_settlements_people_are_one_group_however_often_they_are_counted() {
        let (mut session, _, landfall) = colony_session(0, 0);
        let count = |session: &GameSession| {
            let world = session.world();
            let settlement = world.settlements().get(landfall).unwrap();
            (
                world.population_of(settlement),
                settlement.population().len(),
            )
        };
        assert_eq!(count(&session), (0, 0));
        populate(&mut session, landfall, 800);
        populate(&mut session, landfall, 832);
        assert_eq!(count(&session), (832, 1));
        populate(&mut session, SettlementId::from_index(99), 5);
        assert_eq!(count(&session), (832, 1), "no such settlement");
    }

    const WORKSHOP: &str = "workshop";
    const PUMP: &str = "pump";

    /// Free to reach: level 1 in 2 turns, upkeep 1 credit, 3 food; level 2 in 1 turn, upkeep 2
    /// credits, 5 food.
    fn workshop_template() -> BuildingTemplate {
        let level = |turns, upkeep, food| crate::simulation::buildings::BuildingLevel {
            cost: Default::default(),
            turns,
            maintenance: [(Resource::Credits, upkeep)].into(),
            production: [(Resource::Food, food)].into(),
            housing: 0,
            stores: Default::default(),
            outpost: None,
            sprite: String::new(),
        };
        BuildingTemplate::new(
            SimulationID::new_abstract_id(WORKSHOP),
            WORKSHOP.to_string(),
            None,
            vec![level(2, 1, 3), level(1, 2, 5)],
        )
    }

    /// An extractor of water, free, built in a turn, after 5 water a turn.
    fn pump_template() -> BuildingTemplate {
        BuildingTemplate::new(
            SimulationID::new_abstract_id(PUMP),
            PUMP.to_string(),
            Some(Resource::Water),
            vec![crate::simulation::buildings::BuildingLevel {
                cost: Default::default(),
                turns: 1,
                maintenance: Default::default(),
                production: [(Resource::Water, 5)].into(),
                housing: 0,
                stores: Default::default(),
                outpost: None,
                sprite: String::new(),
            }],
        )
    }

    fn held(session: &GameSession, nation: NationId, resource: Resource) -> ResourceQuantity {
        session
            .world()
            .nations()
            .get(nation)
            .unwrap()
            .resources()
            .quantity_of(resource)
    }

    fn give(
        session: &mut GameSession,
        nation: NationId,
        resource: Resource,
        amount: ResourceQuantity,
    ) {
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .nation_mut(nation)
            .unwrap()
            .resources_mut()
            .replenish(resource, amount);
    }

    fn building(session: &GameSession, id: BuildingId) -> &Building {
        session.world().buildings().get(id).unwrap()
    }

    /// `builders_session`, with a workshop ordered on (2, 1).
    fn workshop_session(credits: ResourceQuantity) -> (GameSession, NationId, BuildingId) {
        let (mut session, first, ..) = builders_session(credits);
        session
            .world
            .register_building_template(workshop_template());
        construct(&mut session, WORKSHOP, 2, 1).expect("free, on own land");
        let workshop = building_at(&session, 2, 1);
        session.drain_events();
        (session, first, workshop)
    }

    #[test]
    fn test_a_building_works_from_the_turn_after_its_construction_completes() {
        let (mut session, first, workshop) = workshop_session(10);

        resolve_turn(&mut session);
        assert_eq!(building(&session, workshop).level(), 0);
        assert_eq!(
            building(&session, workshop)
                .works()
                .map(|works| works.turns_left()),
            Some(1)
        );

        resolve_turn(&mut session);
        assert_eq!(building(&session, workshop).level(), 1);
        assert!(
            session
                .drain_events()
                .contains(&GameEvent::BuildingCompleted {
                    nation: first,
                    building: workshop,
                    level: 1,
                })
        );
        // it was still being built when that turn settled it
        assert_eq!(held(&session, first, Resource::Food), 0);
        assert_eq!(held(&session, first, Resource::Credits), 10);

        resolve_turn(&mut session);
        assert_eq!(held(&session, first, Resource::Food), 3, "its production");
        assert_eq!(held(&session, first, Resource::Credits), 9, "its upkeep");
    }

    #[test]
    fn test_an_upgrading_building_works_at_its_level_until_the_upgrade_is_done() {
        let (mut session, first, workshop) = workshop_session(100);
        resolve_turn(&mut session);
        resolve_turn(&mut session);
        upgrade(&mut session, workshop).expect("level 1 stands");

        resolve_turn(&mut session);
        // settled at level 1, then raised: level 2's single turn is over
        assert_eq!(held(&session, first, Resource::Food), 3);
        assert_eq!(held(&session, first, Resource::Credits), 99);
        assert_eq!(building(&session, workshop).level(), 2);

        resolve_turn(&mut session);
        assert_eq!(held(&session, first, Resource::Food), 3 + 5);
        assert_eq!(held(&session, first, Resource::Credits), 99 - 2);
    }

    #[test]
    fn test_a_building_halts_while_its_upkeep_goes_unpaid() {
        let (mut session, first, workshop) = workshop_session(0);
        resolve_turn(&mut session);
        resolve_turn(&mut session);
        session.drain_events();

        resolve_turn(&mut session);
        assert!(building(&session, workshop).halted());
        assert_eq!(held(&session, first, Resource::Food), 0, "nothing made");
        let halted = |events: Vec<GameEvent>| {
            events
                .iter()
                .filter(|event| matches!(event, GameEvent::BuildingHalted { .. }))
                .count()
        };
        assert_eq!(halted(session.drain_events()), 1);

        resolve_turn(&mut session);
        assert_eq!(
            halted(session.drain_events()),
            0,
            "told the turn it stops, once"
        );

        give(&mut session, first, Resource::Credits, 5);
        resolve_turn(&mut session);
        assert!(
            !building(&session, workshop).halted(),
            "paid again, it works again"
        );
        assert_eq!(held(&session, first, Resource::Food), 3);
        assert_eq!(held(&session, first, Resource::Credits), 4);
    }

    #[test]
    fn test_when_upkeep_runs_short_the_earlier_building_is_the_one_paid() {
        let (mut session, first, earlier) = workshop_session(1);
        construct(&mut session, WORKSHOP, 1, 0).unwrap();
        let later = building_at(&session, 1, 0);
        resolve_turn(&mut session);
        resolve_turn(&mut session);

        resolve_turn(&mut session);
        assert!(!building(&session, earlier).halted());
        assert!(building(&session, later).halted());
        assert_eq!(
            held(&session, first, Resource::Food),
            3,
            "the one paid made its food"
        );
        assert_eq!(held(&session, first, Resource::Credits), 0);
    }

    #[test]
    fn test_an_extractor_draws_its_deposit_down_to_nothing() {
        let (mut session, first, ..) = builders_session(0);
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 10);
        let deposit = session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(1, 0),
            stock,
            600,
        ));
        construct(&mut session, DRILL, 1, 0).expect("on its deposit");
        resolve_turn(&mut session);
        session.drain_events();

        let left = |session: &GameSession| {
            let deposit = session.world().deposits().get(deposit).unwrap();
            (deposit.amount(), deposit.turns_left())
        };
        let mut exhausted = 0;
        for (metals, stock, turns_left) in [(4, 6, Some(1)), (8, 2, Some(0)), (10, 0, Some(0))] {
            resolve_turn(&mut session);
            assert_eq!(held(&session, first, Resource::Metals), metals);
            assert_eq!(left(&session), (stock, turns_left), "at {metals} metals");
            exhausted += session
                .drain_events()
                .iter()
                .filter(|event| {
                    **event
                        == GameEvent::DepositExhausted {
                            nation: first,
                            deposit,
                        }
                })
                .count();
        }
        assert_eq!(exhausted, 1, "the turn it ran dry");
        assert_eq!(session.world().deposits().get(deposit).unwrap().level(), 0);

        resolve_turn(&mut session);
        assert_eq!(
            held(&session, first, Resource::Metals),
            10,
            "nothing left to draw"
        );
        assert!(
            session
                .drain_events()
                .iter()
                .all(|event| !matches!(event, GameEvent::DepositExhausted { .. }))
        );
    }

    #[test]
    fn test_a_recharging_deposit_yields_up_to_its_recharge_and_never_runs_out() {
        let (mut session, first, ..) = builders_session(0);
        session.world.register_building_template(pump_template());
        let mut spring = ResourceDataStorage::new();
        spring.replenish(Resource::Water, 0);
        spring.set_income(Resource::Water, 3);
        let deposit = session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_water"),
            at(1, 0),
            spring,
            10,
        ));
        construct(&mut session, PUMP, 1, 0).expect("on its spring");
        resolve_turn(&mut session);

        for water in [3, 6, 9] {
            resolve_turn(&mut session);
            assert_eq!(
                held(&session, first, Resource::Water),
                water,
                "3 of the 5 it is after"
            );
        }
        let spring = session.world().deposits().get(deposit).unwrap();
        assert_eq!(
            (spring.amount(), spring.turns_left()),
            (3, None),
            "as it was"
        );
    }

    /// What `viewer` is shown of its stockpiles: quantity, and the change next turn, per resource.
    fn shown_stocks(
        session: &GameSession,
        viewer: NationId,
    ) -> std::collections::BTreeMap<Resource, (ResourceQuantity, i64)> {
        session
            .snapshot(viewer)
            .meta
            .nations
            .into_iter()
            .find(|nation| nation.id == viewer.raw())
            .expect("the viewer is a nation")
            .resources
            .into_iter()
            .map(|meta| {
                let change = i64::from(meta.income) - i64::from(meta.depletion);
                (meta.resource, (meta.quantity, change))
            })
            .collect()
    }

    #[test]
    fn test_the_change_a_stockpile_is_shown_is_the_change_the_turn_makes() {
        let (mut session, first, ..) = builders_session(2);
        session.world.register_building_template(pump_template());
        session
            .world
            .register_building_template(workshop_template());
        give(&mut session, first, Resource::Water, 0);
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .nation_mut(first)
            .unwrap()
            .resources_mut()
            .set_income(Resource::Water, 2);
        let mut spring = ResourceDataStorage::new();
        spring.replenish(Resource::Water, 0);
        spring.set_income(Resource::Water, 3);
        session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_water"),
            at(1, 0),
            spring,
            10,
        ));
        // a pump after 5 water from a spring of 3, a drill after 4 metals from a stock of 300, and
        // a workshop making 3 food for a credit a turn, out of 2 credits
        construct(&mut session, PUMP, 1, 0).unwrap();
        construct(&mut session, DRILL, 2, 2).unwrap();
        construct(&mut session, WORKSHOP, 2, 1).unwrap();

        let shown = shown_stocks(&session, first);
        assert_eq!(
            shown[&Resource::Water],
            (0, 2),
            "only its income: all still being built"
        );
        assert_eq!(shown[&Resource::Credits], (2, 0));
        resolve_turn(&mut session);
        resolve_turn(&mut session);

        let shown = shown_stocks(&session, first);
        assert_eq!(
            shown[&Resource::Water].1,
            2 + 3,
            "the pump, up to its spring"
        );
        assert_eq!(shown[&Resource::Metals].1, 4, "the drill");
        assert_eq!(shown[&Resource::Food].1, 3, "the workshop");
        assert_eq!(shown[&Resource::Credits].1, -1, "its upkeep");

        // turn over turn - the workshop working twice, then halted - what is shown is what comes
        let mut halted = false;
        for _ in 0..5 {
            let before = shown_stocks(&session, first);
            resolve_turn(&mut session);
            let after = shown_stocks(&session, first);
            for (resource, &(quantity, change)) in &before {
                let came = i64::from(after[resource].0) - i64::from(quantity);
                assert_eq!(came, change, "{resource:?}");
            }
            halted |= building(&session, building_at(&session, 2, 1)).halted();
        }
        assert!(halted, "out of credits, the workshop stopped");
        let shown = shown_stocks(&session, first);
        assert_eq!(
            shown[&Resource::Food],
            (6, 0),
            "a halted building makes nothing"
        );
        assert_eq!(shown[&Resource::Credits], (0, 0));
    }

    const SOLAR: &str = "solar";
    const MILL: &str = "mill";
    const LAMP: &str = "lamp";

    /// A free building of one level, a turn to build: it makes `supply` electricity for `upkeep`
    /// credits a turn, or draws `demand` of it to make a food.
    fn electric_template(
        name: &str,
        supply: ResourceQuantity,
        demand: ResourceQuantity,
        upkeep: ResourceQuantity,
    ) -> BuildingTemplate {
        let figures = |figures: [(Resource, ResourceQuantity); 2]| {
            figures.into_iter().filter(|&(_, n)| n > 0).collect()
        };
        BuildingTemplate::new(
            SimulationID::new_abstract_id(name),
            name.to_string(),
            None,
            vec![crate::simulation::buildings::BuildingLevel {
                cost: Default::default(),
                turns: 1,
                maintenance: figures([
                    (Resource::Credits, upkeep),
                    (Resource::Electricity, demand),
                ]),
                production: figures([
                    (Resource::Electricity, supply),
                    (Resource::Food, ResourceQuantity::from(demand > 0)),
                ]),
                housing: 0,
                stores: Default::default(),
                outpost: None,
                sprite: String::new(),
            }],
        )
    }

    /// `builders_session` with `base` electricity a turn, districts all around its settlement but on
    /// the water, and three buildings to stand on them: a solar plant making 3 for a credit, a mill
    /// drawing 2 and a lamp drawing 1.
    fn electric_session(
        credits: ResourceQuantity,
        base: ResourceQuantity,
    ) -> (GameSession, NationId, SettlementId) {
        let (mut session, first, _, settlement) = builders_session(credits);
        session
            .world
            .register_building_template(electric_template(SOLAR, 3, 0, 1));
        session
            .world
            .register_building_template(electric_template(MILL, 0, 2, 0));
        session
            .world
            .register_building_template(electric_template(LAMP, 0, 1, 0));
        for (col, row) in [(2, 0), (1, 2), (2, 2)] {
            laid_out(&mut session, settlement, col, row);
        }
        set_power_supply(&mut session, first, base);
        (session, first, settlement)
    }

    /// Footholds drawing `demand`, and nothing past them.
    fn footholds_draw(session: &mut GameSession, demand: ResourceQuantity) {
        session
            .world
            .set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                power_demand: demand,
                ..SettlementLevel::default()
            }]));
    }

    fn set_power_supply(session: &mut GameSession, nation: NationId, base: ResourceQuantity) {
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .nation_mut(nation)
            .unwrap()
            .set_power_supply(base);
    }

    /// Order `template` on the tile, and have it built.
    fn built(session: &mut GameSession, template: &str, col: i16, row: i16) -> BuildingId {
        construct(session, template, col, row).expect("a legal construction");
        let building = building_at(session, col, row);
        finish_works(session, building);
        building
    }

    fn grid(session: &GameSession, nation: NationId) -> Grid {
        economy::forecast(session.world(), nation).grid
    }

    fn switch(
        session: &mut GameSession,
        buildings: &[BuildingId],
        on: bool,
    ) -> Result<(), CommandRejection> {
        session.submit(GameCommand::SwitchBuildings {
            buildings: buildings.to_vec(),
            on,
        })
    }

    fn halts(session: &mut GameSession) -> Vec<(BuildingId, HaltCause)> {
        session
            .drain_events()
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::BuildingHalted {
                    building, cause, ..
                } => Some((building, cause)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn test_electricity_left_over_is_not_there_the_next_turn() {
        let (mut session, first, _) = electric_session(10, 4);
        built(&mut session, SOLAR, 2, 1);
        for _ in 0..3 {
            let shown = grid(&session, first);
            assert_eq!((shown.supply, shown.demand, shown.balance()), (7, 0, 7));
            assert!(
                !economy::forecast(session.world(), first)
                    .stocks
                    .contains_key(&Resource::Electricity),
                "it is no stockpile"
            );
            resolve_turn(&mut session);
            assert_eq!(held(&session, first, Resource::Electricity), 0);
        }
    }

    #[test]
    fn test_a_building_there_is_not_enough_electricity_for_halts_and_leaves_it_to_the_next() {
        let (mut session, first, _) = electric_session(0, 3);
        let mill = built(&mut session, MILL, 2, 1);
        let other = built(&mut session, MILL, 1, 0);
        let lamp = built(&mut session, LAMP, 2, 0);
        session.drain_events();

        let shown = grid(&session, first);
        assert_eq!((shown.supply, shown.demand, shown.balance()), (3, 5, -2));
        assert_eq!(shown.short, [other], "the mill took 2, the lamp the last");

        resolve_turn_unguarded(&mut session);
        assert_eq!(halts(&mut session), [(other, HaltCause::Unpowered)]);
        assert_eq!(held(&session, first, Resource::Food), 2);
        let halt = |session: &GameSession, id| building(session, id).halt();
        assert_eq!(halt(&session, other), Some(HaltCause::Unpowered));
        assert_eq!(halt(&session, mill), None);
        assert_eq!(halt(&session, lamp), None);

        resolve_turn_unguarded(&mut session);
        assert_eq!(halts(&mut session), [], "told once");
        set_power_supply(&mut session, first, 5);
        assert_eq!(grid(&session, first).short, [], "nothing left is enough");
        resolve_turn_unguarded(&mut session);
        assert_eq!(halt(&session, other), None, "back to work");
    }

    #[test]
    fn test_a_building_draws_from_the_turn_after_it_is_built() {
        let (mut session, first, _) = electric_session(10, 1);
        construct(&mut session, MILL, 2, 1).unwrap();
        construct(&mut session, SOLAR, 1, 0).unwrap();
        let mill = building_at(&session, 2, 1);
        let shown = grid(&session, first);
        assert_eq!((shown.supply, shown.demand), (1, 0));
        assert_eq!(shown.coming, 3 - 2, "both under way");

        let solar = building_at(&session, 1, 0);
        switch(&mut session, &[solar], false).unwrap();
        assert_eq!(grid(&session, first).coming, -2, "switched off, it is out");
        resolve_turn(&mut session);
        assert_eq!(halts(&mut session), []);
        let shown = grid(&session, first);
        assert_eq!((shown.supply, shown.demand, shown.coming), (1, 2, 0));
        assert_eq!(shown.short, [mill]);
    }

    #[test]
    fn test_plants_are_settled_before_what_draws_on_them() {
        let (mut session, first, _) = electric_session(1, 0);
        let mill = built(&mut session, MILL, 2, 1);
        built(&mut session, SOLAR, 1, 0);

        assert_eq!(grid(&session, first).short, [], "though the mill is older");
        resolve_turn_unguarded(&mut session);
        assert_eq!(held(&session, first, Resource::Food), 1);

        // the plant's credit is spent: unpaid, it makes nothing for the mill to draw
        let shown = grid(&session, first);
        assert_eq!((shown.supply, shown.short), (0, vec![mill]));
        session.drain_events();
        resolve_turn_unguarded(&mut session);
        assert_eq!(
            halts(&mut session),
            [
                (building_at(&session, 1, 0), HaltCause::Unpaid),
                (mill, HaltCause::Unpowered)
            ]
        );
        assert_eq!(held(&session, first, Resource::Food), 1);
    }

    #[test]
    fn test_settlements_draw_before_buildings_and_one_in_the_dark_lays_no_district_out() {
        let (mut session, first, landfall) = electric_session(100, 3);
        footholds_draw(&mut session, 2);
        session.world.set_district_rules(Box::new(Districts {
            credits: 0,
            step: 0,
            turns: 2,
            most: 9,
        }));
        let mill = built(&mut session, MILL, 2, 1);
        let lamp = built(&mut session, LAMP, 1, 0);
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes)
            .tile_mut(at(2, 2))
            .unwrap()
            .artificial_mut()
            .set_district(None);
        lay_out(&mut session, landfall, 2, 2).unwrap();
        let turns_left = |session: &GameSession| {
            district_at(session, 2, 2)
                .unwrap()
                .works()
                .map(|works| works.turns_left())
        };

        let shown = grid(&session, first);
        assert_eq!((shown.demand, shown.settlements), (5, 2));
        assert_eq!((shown.short, shown.dark), (vec![mill], vec![]));
        resolve_turn_unguarded(&mut session);
        assert_eq!(turns_left(&session), Some(1));

        // not even enough for the settlement: the lamp still takes what there is
        set_power_supply(&mut session, first, 1);
        let shown = grid(&session, first);
        assert_eq!((shown.short, shown.dark), (vec![mill], vec![landfall]));
        session.drain_events();
        let went_dark = GameEvent::SettlementDark {
            nation: first,
            settlement: landfall,
        };
        resolve_turn_unguarded(&mut session);
        assert!(session.drain_events().contains(&went_dark));
        assert_eq!(turns_left(&session), Some(1), "its works wait");
        assert!(!building(&session, lamp).halted());
        resolve_turn_unguarded(&mut session);
        assert!(!session.drain_events().contains(&went_dark), "told once");

        set_power_supply(&mut session, first, 2);
        resolve_turn_unguarded(&mut session);
        assert_eq!(turns_left(&session), None, "and end once it has light");
    }

    #[test]
    fn test_switching_off_what_goes_without_leaves_the_rest_as_it_was() {
        let (mut session, first, _) = electric_session(3, 1);
        built(&mut session, MILL, 2, 1);
        built(&mut session, SOLAR, 1, 0);
        built(&mut session, MILL, 2, 0);
        built(&mut session, MILL, 1, 2);
        built(&mut session, LAMP, 2, 2);
        let before = economy::forecast(session.world(), first);
        assert_eq!(before.grid.short.len(), 2, "4 made, 7 asked for");

        switch(&mut session, &before.grid.short, false).unwrap();
        let after = economy::forecast(session.world(), first);
        assert_eq!((after.grid.supply, after.grid.demand), (4, 4));
        assert_eq!(after.grid.short, []);
        assert_eq!(after.stocks, before.stocks);
        resolve_turn(&mut session);
        assert_eq!(halts(&mut session), []);
    }

    #[test]
    fn test_a_building_switched_off_neither_pays_makes_nor_draws_until_it_is_switched_on() {
        let (mut session, first, _) = electric_session(10, 0);
        let solar = built(&mut session, SOLAR, 2, 1);
        let mill = built(&mut session, MILL, 1, 0);
        construct(&mut session, LAMP, 2, 0).unwrap();
        let lamp = building_at(&session, 2, 0);

        switch(&mut session, &[solar, mill, lamp], false).expect("built or not");
        resolve_turn_unguarded(&mut session);
        assert_eq!(credits(&session, first), 10);
        assert_eq!(held(&session, first, Resource::Food), 0);
        assert_eq!(halts(&mut session), [], "it wants for nothing");
        assert_eq!(building(&session, lamp).level(), 1, "its works went on");

        switch(&mut session, &[mill], true).unwrap();
        resolve_turn_unguarded(&mut session);
        assert_eq!(halts(&mut session), [(mill, HaltCause::Unpowered)]);
        switch(&mut session, &[mill], false).unwrap();
        assert!(!building(&session, mill).halted(), "at once");

        switch(&mut session, &[solar, mill, lamp], true).unwrap();
        resolve_turn_unguarded(&mut session);
        assert_eq!(credits(&session, first), 9);
        assert_eq!(held(&session, first, Resource::Food), 2);
    }

    #[test]
    fn test_buildings_are_switched_all_or_none() {
        let (mut session, _, _) = electric_session(0, 9);
        let mill = built(&mut session, MILL, 2, 1);
        let mut changes = TurnChanges::new();
        let rivals =
            WorldMut::new(&mut session.world, &mut changes).insert_building(Building::order(
                SimulationID::new_abstract_id(MILL),
                NationId::from_index(1),
                SettlementId::from_index(0),
                at(8, 6),
                1,
            ));
        let nowhere = BuildingId::from_index(99);

        assert_eq!(
            switch(&mut session, &[mill, rivals], false),
            Err(CommandRejection::NotYours(EntityRef::Building(rivals)))
        );
        assert_eq!(
            switch(&mut session, &[mill, nowhere], false),
            Err(CommandRejection::UnknownEntity(EntityRef::Building(
                nowhere
            )))
        );
        assert!(!building(&session, mill).switched_off());
        assert!(!building(&session, rivals).switched_off());
    }

    #[test]
    fn test_what_a_short_grid_is_shown_to_come_to_is_what_the_turn_makes_of_it() {
        // credits for the plant to run twice and then stop, halfway through
        let (mut session, first, _) = electric_session(2, 2);
        footholds_draw(&mut session, 1);
        let buildings = [
            built(&mut session, MILL, 2, 1),
            built(&mut session, LAMP, 1, 0),
            built(&mut session, MILL, 2, 0),
            built(&mut session, SOLAR, 1, 2),
        ];
        let mut shortages = Vec::new();
        for _ in 0..4 {
            let expected = economy::forecast(session.world(), first);
            let before = shown_stocks(&session, first);
            resolve_turn_unguarded(&mut session);
            let went_without: Vec<BuildingId> = buildings
                .into_iter()
                .filter(|&id| building(&session, id).halt() == Some(HaltCause::Unpowered))
                .collect();
            assert_eq!(expected.grid.short, went_without);
            for (resource, (quantity, change)) in before {
                let came = i64::from(held(&session, first, resource)) - i64::from(quantity);
                assert_eq!(came, change, "{resource:?}");
            }
            shortages.push(went_without.len());
        }
        assert_eq!(shortages, [1, 1, 2, 2]);
    }

    /// More than 16 bits hold, from what is dug up to what the viewer is shown.
    #[test]
    fn test_a_nation_counts_in_millions() {
        const QUARRY: &str = "quarry";
        let (mut session, first, landfall) = electric_session(3_000_000_000, 4_000_000_000);
        footholds_draw(&mut session, 100_000);
        supply(&mut session, first, Resource::Food, 70_000, 2_500_000_000);
        session
            .world
            .register_building_template(BuildingTemplate::new(
                SimulationID::new_abstract_id(QUARRY),
                QUARRY.to_string(),
                Some(Resource::Metals),
                vec![level(1_000_000, 1, 80_000)],
            ));
        let mut vein = ResourceDataStorage::new();
        vein.replenish(Resource::Metals, 200_000);
        let vein = session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(1, 0),
            vein,
            2_000_000_000,
        ));
        construct(&mut session, QUARRY, 1, 0).unwrap();
        assert_eq!(credits(&session, first), 2_999_000_000);

        let mut left = Vec::new();
        for _ in 0..4 {
            let before = shown_stocks(&session, first);
            resolve_turn(&mut session);
            for (resource, (quantity, change)) in before {
                let came = i64::from(held(&session, first, resource)) - i64::from(quantity);
                let room = i64::from(ResourceQuantity::MAX - quantity);
                assert_eq!(came, change.min(room), "{resource:?}");
            }
            let deposits = session.snapshot(first).deposits;
            let at = deposits.ids.iter().position(|&id| id == vein.raw());
            left.push(deposits.quantities[at.expect("on its own land")]);
        }
        assert_eq!(left, [200_000, 120_000, 40_000, 0]);
        assert_eq!(held(&session, first, Resource::Metals), 200_000);
        assert_eq!(
            held(&session, first, Resource::Food),
            ResourceQuantity::MAX,
            "as much as there can be, and no wrapping"
        );

        let grid = grid(&session, first);
        assert_eq!((grid.supply, grid.demand), (4_000_000_000, 100_000));
        let holdings = session.snapshot(first).meta.settlements;
        let holdings = holdings.iter().find(|known| known.id == landfall.raw());
        let own = &holdings.unwrap().holdings.as_ref().unwrap().own;
        assert_eq!(own[&Resource::Electricity], -100_000);
    }

    #[test]
    fn test_what_a_settlement_is_shown_to_hold_adds_up_to_what_the_turn_changes() {
        // a mill switched off, a plant paid for a turn, a mill, a lamp left short, a mill rising
        let (mut session, first, landfall) = electric_session(1, 0);
        footholds_draw(&mut session, 1);
        let [off, solar, mill, lamp] = [(MILL, 2, 1), (SOLAR, 1, 0), (MILL, 1, 2), (LAMP, 2, 2)]
            .map(|(template, col, row)| {
                construct(&mut session, template, col, row).unwrap();
                building_at(&session, col, row)
            });
        switch(&mut session, &[off], false).unwrap();
        resolve_turn_unguarded(&mut session);
        construct(&mut session, MILL, 2, 0).unwrap();
        let rising = building_at(&session, 2, 0);

        // the nation has no income of its own: its settlement is all there is to its turn
        let holdings_adding_up = |session: &GameSession| {
            let settlements = session.snapshot(first).meta.settlements;
            assert_eq!(settlements.len(), 1);
            assert_eq!(settlements[0].id, landfall.raw());
            assert_eq!(settlements[0].name, "Landfall");
            let holdings = settlements[0].holdings.clone().expect("the viewer's own");
            let total = |resource| -> i64 {
                let shares = holdings.buildings.iter().map(|share| &share.changes);
                shares
                    .chain([&holdings.own, &holdings.people.changes])
                    .filter_map(|changes| changes.get(&resource))
                    .sum()
            };
            for (resource, (_, change)) in shown_stocks(session, first) {
                assert_eq!(total(resource), change, "{resource:?}");
            }
            let balance = grid(session, first).balance();
            assert_eq!(total(Resource::Electricity), balance);
            holdings
        };
        let share = |id: BuildingId, changes: &[(Resource, i64)]| BuildingShare {
            id: id.raw(),
            changes: changes.iter().copied().collect(),
            research: Default::default(),
        };
        let electricity = |change| (Resource::Electricity, change);

        let holdings = holdings_adding_up(&session);
        assert_eq!(holdings.districts.len(), 5, "all around but on the water");
        assert_eq!(holdings.own, [electricity(-1)].into());
        assert_eq!(
            holdings.buildings,
            [
                share(off, &[]),
                share(solar, &[(Resource::Credits, -1), electricity(3)]),
                share(mill, &[(Resource::Food, 1), electricity(-2)]),
                // nothing is left for it: it makes nothing, and still asks
                share(lamp, &[electricity(-1)]),
                share(rising, &[]),
            ]
        );
        assert_eq!(grid(&session, first).short, [lamp]);

        // its credit spent, the plant halts and takes everything else down with it
        resolve_turn_unguarded(&mut session);
        let holdings = holdings_adding_up(&session);
        assert_eq!(
            holdings.buildings,
            [
                share(off, &[]),
                share(solar, &[]),
                share(mill, &[electricity(-2)]),
                share(lamp, &[electricity(-1)]),
                share(rising, &[electricity(-2)]),
            ]
        );
    }

    #[test]
    fn test_a_rivals_settlement_is_named_once_explored_and_what_it_holds_never_shown() {
        let (mut session, first, second, landfall) = builders_session(0);
        let mut changes = TurnChanges::new();
        let rival = WorldMut::new(&mut session.world, &mut changes)
            .insert_settlement(Settlement::found("Meridian".to_string(), second, at(8, 2)));
        let named = |session: &GameSession, viewer| -> Vec<(u32, String, bool)> {
            session
                .snapshot(viewer)
                .meta
                .settlements
                .into_iter()
                .map(|settlement| {
                    (
                        settlement.id,
                        settlement.name,
                        settlement.holdings.is_some(),
                    )
                })
                .collect()
        };
        let own = (landfall.raw(), "Landfall".to_string(), true);
        assert_eq!(
            named(&session, first),
            std::slice::from_ref(&own),
            "never seen"
        );

        let index = session.world.tile_index(at(8, 2)).unwrap() as usize;
        WorldMut::new(&mut session.world, &mut changes)
            .fog_mut(first)
            .unwrap()
            .reveal(index);
        let shown = named(&session, first);
        assert_eq!(shown, [own, (rival.raw(), "Meridian".to_string(), false)]);
        let ids: Vec<u32> = shown.into_iter().map(|(id, ..)| id).collect();
        assert_eq!(ids, session.snapshot(first).settlement_ids);
    }

    fn demolish(session: &mut GameSession, building: BuildingId) -> Result<(), CommandRejection> {
        session.submit(GameCommand::DemolishBuilding { building })
    }

    #[test]
    fn test_a_building_demolished_leaves_its_district_free_and_the_client_told() {
        let (mut session, first, _) = electric_session(10, 9);
        let mill = built(&mut session, MILL, 2, 1);
        construct(&mut session, LAMP, 1, 0).unwrap();
        let lamp = building_at(&session, 1, 0);
        let version = session.version();
        session.drain_events();

        demolish(&mut session, mill).expect("standing");
        demolish(&mut session, lamp).expect("or still going up");
        assert_eq!(
            session.drain_events(),
            [mill, lamp].map(|building| GameEvent::BuildingDemolished {
                nation: first,
                building
            })
        );
        assert_eq!(credits(&session, first), 10, "for free");
        assert_eq!(grid(&session, first).demand, 0);
        assert!(district_at(&session, 2, 1).is_some_and(|district| district.is_laid_out()));
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a demolition must not cost a full snapshot");
        };
        assert_eq!(delta.building_ids, []);
        assert_eq!(delta.buildings_removed, [mill.raw(), lamp.raw()]);
        let index = session.world().tile_index(at(2, 1)).unwrap() as usize;
        let flags = session.snapshot(first).tile_flags[index];
        assert_eq!(flags & tile_flags::BUILDING, 0);
        assert_ne!(flags & tile_flags::DISTRICT, 0);

        // what is built next may well take the ID of what is gone: it is there, not gone with it
        construct(&mut session, MILL, 2, 1).expect("free again");
        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("nor must a construction");
        };
        let next = building_at(&session, 2, 1);
        assert_eq!(delta.building_ids, [next.raw()]);
        assert!(!delta.buildings_removed.contains(&next.raw()));
    }

    #[test]
    fn test_only_a_building_of_ones_own_is_demolished() {
        let (mut session, _, _) = electric_session(0, 0);
        let mut changes = TurnChanges::new();
        let rivals =
            WorldMut::new(&mut session.world, &mut changes).insert_building(Building::order(
                SimulationID::new_abstract_id(MILL),
                NationId::from_index(1),
                SettlementId::from_index(0),
                at(8, 6),
                1,
            ));
        assert_eq!(
            demolish(&mut session, rivals),
            Err(CommandRejection::NotYours(EntityRef::Building(rivals)))
        );
        let nowhere = BuildingId::from_index(99);
        assert_eq!(
            demolish(&mut session, nowhere),
            Err(CommandRejection::UnknownEntity(EntityRef::Building(
                nowhere
            )))
        );
        assert!(session.world().buildings().get(rivals).is_some());
    }

    #[test]
    fn test_what_is_removed_untouched_leaves_the_clients_map_all_the_same() {
        // like the unit that founds a settlement, which does nothing else first
        let (mut session, first, _, own, _) = two_nation_session();
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes).remove_unit(own);
        let delta = projection::delta(session.world(), first.into(), &changes);
        assert_eq!(delta.units_removed, [own.raw()]);
    }

    const HABITAT: &str = "habitat";
    const DISTILLERY: &str = "distillery";

    /// `electric_session`, its people eating a food per 100 and drinking a water per 200, paying a
    /// credit per 50, growing by 10% and leaving by 20%, at least 5 at a time. Its settlement houses
    /// 1,000 itself, 10 more on each of its 5 districts, and starts with `people`.
    ///
    /// Two buildings on top of its own, free and built in a turn: a habitat for 500 more, drawing 1
    /// electricity, and a distillery turning 2 water into a credit.
    fn people_session(people: u32) -> (GameSession, NationId, SettlementId) {
        let (mut session, first, landfall) = electric_session(0, 9);
        let template = |name: &str, housing, maintenance, production| {
            BuildingTemplate::new(
                SimulationID::new_abstract_id(name),
                name.to_string(),
                None,
                vec![crate::simulation::buildings::BuildingLevel {
                    cost: Default::default(),
                    turns: 1,
                    maintenance,
                    production,
                    housing,
                    stores: Default::default(),
                    outpost: None,
                    sprite: String::new(),
                }],
            )
        };
        session.world.register_building_template(template(
            HABITAT,
            500,
            [(Resource::Electricity, 1)].into(),
            Default::default(),
        ));
        session.world.register_building_template(template(
            DISTILLERY,
            0,
            [(Resource::Water, 2)].into(),
            [(Resource::Credits, 1)].into(),
        ));
        session.world.set_people_rules(PeopleRules {
            per_food: 100,
            per_water: 200,
            per_credit: 50,
            per_research: 0,
            growth: 10,
            leaving: 20,
            fewest: 5,
            district_housing: 10,
            founders: 30,
        });
        session
            .world
            .set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                housing: 1_000,
                power_demand: 1,
                ..SettlementLevel::default()
            }]));
        populate(&mut session, landfall, people);
        (session, first, landfall)
    }

    /// Have a nation hold `stock` of a resource, and make `income` of it every turn.
    fn supply(
        session: &mut GameSession,
        nation: NationId,
        resource: Resource,
        stock: ResourceQuantity,
        income: ResourceQuantity,
    ) {
        let mut changes = TurnChanges::new();
        let mut world = WorldMut::new(&mut session.world, &mut changes);
        let resources = world.nation_mut(nation).unwrap().resources_mut();
        let held = resources.quantity_of(resource);
        resources.consume(resource, held);
        resources.replenish(resource, stock);
        resources.set_income(resource, income);
    }

    fn people_of(session: &GameSession, settlement: SettlementId) -> u32 {
        let world = session.world();
        world.population_of(world.settlements().get(settlement).unwrap())
    }

    /// What becomes of a settlement's people next turn, and what they want for.
    fn outlook(session: &GameSession, settlement: SettlementId) -> (i32, Vec<Need>) {
        let owner = session
            .world()
            .settlements()
            .get(settlement)
            .unwrap()
            .owner();
        economy::forecast(session.world(), owner)
            .people
            .into_iter()
            .find(|outlook| outlook.settlement == settlement)
            .map(|outlook| (outlook.change, outlook.wants))
            .expect("its nation's")
    }

    #[test]
    fn test_people_grow_on_what_a_turn_makes_and_never_on_the_stock() {
        let (mut session, first, landfall) = people_session(200);
        supply(&mut session, first, Resource::Food, 9_000, 3);
        supply(&mut session, first, Resource::Water, 9_000, 9);

        let mut grown = vec![];
        for _ in 0..7 {
            grown.push(outlook(&session, landfall).0);
            resolve_turn(&mut session);
        }
        assert_eq!(
            grown,
            [20, 22, 24, 26, 8, 0, 0],
            "10% a turn, up to the 300 that 3 food a turn feeds"
        );
        assert_eq!(people_of(&session, landfall), 300);
        assert_eq!(outlook(&session, landfall), (0, vec![Need::Food]));
        assert_eq!(
            held(&session, first, Resource::Food),
            9_001,
            "the stock is as it was, but for what 200 left of the first turn's"
        );

        supply(&mut session, first, Resource::Food, 0, 4);
        assert_eq!(outlook(&session, landfall), (30, vec![]));
    }

    #[test]
    fn test_people_pay_and_eat_before_anything_else_takes_of_the_stock() {
        let (mut session, first, landfall) = people_session(400);
        supply(&mut session, first, Resource::Food, 4, 0);
        supply(&mut session, first, Resource::Water, 3, 0);
        let distillery = built(&mut session, DISTILLERY, 2, 1);

        resolve_turn(&mut session);
        assert_eq!(people_of(&session, landfall), 400, "all of them fed");
        assert_eq!(held(&session, first, Resource::Food), 0);
        assert_eq!(
            held(&session, first, Resource::Water),
            1,
            "2 drunk, and a single one left for the distillery"
        );
        assert_eq!(halts(&mut session), [(distillery, HaltCause::Unpaid)]);
        assert_eq!(credits(&session, first), 8, "their taxes alone");
    }

    #[test]
    fn test_unfed_people_leave_until_there_is_enough_for_the_rest() {
        let (mut session, first, landfall) = people_session(500);
        supply(&mut session, first, Resource::Food, 0, 3);
        supply(&mut session, first, Resource::Water, 100, 0);
        let famine = GameEvent::FamineStarted {
            nation: first,
            settlement: landfall,
        };
        session.drain_events();

        assert_eq!(outlook(&session, landfall), (-100, vec![Need::Food]));
        resolve_turn(&mut session);
        assert_eq!(people_of(&session, landfall), 400);
        assert!(session.drain_events().contains(&famine));
        assert_eq!(
            held(&session, first, Resource::Food),
            3,
            "too little for everyone is left alone"
        );

        // 6 food, 4 to eat: fed on the stock for a turn, which is nothing to grow on
        assert_eq!(
            outlook(&session, landfall),
            (0, vec![Need::Food, Need::Water])
        );
        resolve_turn(&mut session);
        let mut people = vec![people_of(&session, landfall)];
        for _ in 0..6 {
            resolve_turn(&mut session);
            people.push(people_of(&session, landfall));
        }
        assert_eq!(people, [400, 400, 400, 320, 320, 320, 320]);
        assert_eq!(
            session
                .drain_events()
                .into_iter()
                .filter(|event| *event == famine)
                .count(),
            1,
            "it had ended, and began again once"
        );
    }

    #[test]
    fn test_a_habitat_houses_people_only_while_it_works() {
        let (mut session, first, landfall) = people_session(1_000);
        for resource in [Resource::Food, Resource::Water] {
            supply(&mut session, first, resource, 0, 90);
        }
        assert_eq!(
            outlook(&session, landfall),
            (50, vec![Need::Housing]),
            "1,000 in the settlement, 50 on its districts"
        );
        construct(&mut session, HABITAT, 2, 1).unwrap();
        resolve_turn(&mut session);
        let habitat = building_at(&session, 2, 1);
        assert_eq!(people_of(&session, landfall), 1_050);
        assert_eq!(outlook(&session, landfall), (105, vec![]), "it stands");
        for _ in 0..5 {
            resolve_turn(&mut session);
        }
        assert_eq!(people_of(&session, landfall), 1_550);

        switch(&mut session, &[habitat], false).unwrap();
        let mut left = vec![];
        for _ in 0..4 {
            left.push(outlook(&session, landfall));
            resolve_turn(&mut session);
        }
        assert_eq!(
            left,
            [-310, -190, 0, 0].map(|change| (change, vec![Need::Housing])),
            "a fifth at a time, and no more than there is no room for"
        );
        assert_eq!(people_of(&session, landfall), 1_050);

        // demolished, it houses no one either
        demolish(&mut session, habitat).unwrap();
        assert_eq!(outlook(&session, landfall), (0, vec![Need::Housing]));
        construct(&mut session, HABITAT, 2, 1).unwrap();
        let habitat = building_at(&session, 2, 1);
        finish_works(&mut session, habitat);
        assert_eq!(outlook(&session, landfall), (105, vec![]));

        // without electricity, it is as good as switched off
        set_power_supply(&mut session, first, 1);
        assert_eq!(outlook(&session, landfall), (0, vec![Need::Housing]));
        set_power_supply(&mut session, first, 0);
        assert_eq!(
            outlook(&session, landfall),
            (0, vec![Need::Electricity, Need::Housing])
        );
    }

    #[test]
    fn test_a_settlement_does_not_grow_on_the_food_another_starves_for() {
        let (mut session, first, landfall) = people_session(100);
        let mut changes = TurnChanges::new();
        let second = WorldMut::new(&mut session.world, &mut changes)
            .insert_settlement(Settlement::found("Meridian".to_string(), first, at(8, 2)));
        populate(&mut session, second, 900);
        supply(&mut session, first, Resource::Food, 0, 6);
        supply(&mut session, first, Resource::Water, 0, 90);

        assert_eq!(outlook(&session, second), (-180, vec![Need::Food]));
        assert_eq!(
            outlook(&session, landfall),
            (0, vec![Need::Food]),
            "5 food left over, and 9 wanted for"
        );
    }

    #[test]
    fn test_a_settlement_is_founded_with_people() {
        let (mut session, first, _) = people_session(0);
        let mut changes = TurnChanges::new();
        let world = WorldMut::new(&mut session.world, &mut changes);
        let scout = Unit::recruit(
            world
                .world()
                .unit_template(&SimulationID::new_abstract_id(SCOUT))
                .unwrap(),
            first,
            at(5, 5),
        );
        drop(world);
        let founder = session.world.place_unit(scout);
        session
            .submit(GameCommand::FoundSettlement {
                founder,
                name: Some("Outreach".to_string()),
            })
            .unwrap();
        let founded = session.world().settlements().ids().last().unwrap();
        assert_eq!(people_of(&session, founded), 30);
    }

    #[test]
    fn test_what_people_are_shown_to_do_is_what_the_turn_has_them_do() {
        // fed on a stock that runs out, then growing back; a habitat paid for by their taxes
        let (mut session, first, landfall) = people_session(700);
        supply(&mut session, first, Resource::Food, 9, 5);
        supply(&mut session, first, Resource::Water, 0, 6);
        built(&mut session, HABITAT, 2, 1);
        built(&mut session, DISTILLERY, 1, 0);
        built(&mut session, MILL, 2, 0);
        built(&mut session, SOLAR, 1, 2);

        let mut changes = Vec::new();
        for _ in 0..12 {
            let expected = economy::forecast(session.world(), first).people.remove(0);
            let before = shown_stocks(&session, first);
            assert_eq!(expected.people, people_of(&session, landfall));

            // what its people take and give is told apart from what it draws itself
            let meta = session.snapshot(first).meta;
            let holdings = meta.settlements[0].holdings.clone().unwrap();
            assert!(holdings.own.keys().all(|&it| it == Resource::Electricity));
            let shown = holdings.people;
            assert_eq!(
                (shown.count, shown.change, &shown.wants, shown.starving),
                (
                    expected.people,
                    expected.change,
                    &expected.wants,
                    expected.starving
                )
            );
            let housed = shown.housed_by_level + shown.housed_by_districts;
            assert_eq!(housed + shown.housed_by_buildings, expected.housing);
            assert_eq!(shown.meals, expected.meals);
            let own = shown.changes;
            assert_eq!(
                own.get(&Resource::Credits).copied().unwrap_or(0),
                i64::from(expected.taxes)
            );
            let eaten = own.get(&Resource::Food).copied().unwrap_or(0);
            let meal = i64::from(expected.meals[&Resource::Food]);
            assert_eq!(eaten, if expected.starving { 0 } else { -meal });

            resolve_turn(&mut session);
            let came = i64::from(people_of(&session, landfall)) - i64::from(expected.people);
            assert_eq!(came, i64::from(expected.change));
            for (resource, (quantity, change)) in before {
                let came = i64::from(held(&session, first, resource)) - i64::from(quantity);
                assert_eq!(came, change, "{resource:?}");
            }
            changes.push(expected.change);
        }
        assert!(changes.iter().any(|&change| change < 0), "{changes:?}");
        assert!(changes.iter().any(|&change| change > 0), "{changes:?}");
    }

    #[test]
    fn test_a_turn_ends_with_every_last_unit_of_electricity_drawn() {
        let (mut session, first, _) = electric_session(0, 2);
        built(&mut session, MILL, 2, 1);
        assert_eq!(grid(&session, first).balance(), 0);
        assert_eq!(session.begin_turn(), Ok(()));
    }

    #[test]
    fn test_a_turn_does_not_end_while_a_building_would_go_without_electricity() {
        let (mut session, first, _) = electric_session(0, 3);
        let mill = built(&mut session, MILL, 2, 1);
        let other = built(&mut session, MILL, 1, 0);
        let (turn, version) = (session.turn(), session.version());

        let refusal = TurnRefusal::GridShort {
            buildings: vec![other],
        };
        assert_eq!(
            refusal.to_string(),
            "a building would go without electricity"
        );
        assert_eq!(session.begin_turn(), Err(refusal));
        assert!(!session.is_resolving());
        assert_eq!((session.turn(), session.version()), (turn, version));

        // either of the two will do: which one is the player's to choose
        switch(&mut session, &[mill], false).unwrap();
        assert_eq!(session.begin_turn(), Ok(()));
        finish_turn(&mut session);
        assert!(!building(&session, other).halted());
        assert_eq!(held(&session, first, Resource::Food), 1);
    }

    #[test]
    fn test_a_turn_ends_once_nothing_is_left_to_switch_off() {
        let (mut session, first, landfall) = electric_session(0, 0);
        footholds_draw(&mut session, 1);
        let mill = built(&mut session, MILL, 2, 1);
        assert!(session.begin_turn().is_err());

        switch(&mut session, &[mill], false).unwrap();
        let shown = grid(&session, first);
        assert_eq!((shown.balance(), shown.dark), (-1, vec![landfall]));
        assert_eq!(session.begin_turn(), Ok(()), "a settlement has no switch");
    }

    #[test]
    fn test_a_turn_interrupted_is_resumed_whatever_was_switched_on_meanwhile() {
        let (mut session, ..) = electric_session(0, 0);
        let mill = built(&mut session, MILL, 2, 1);
        switch(&mut session, &[mill], false).unwrap();
        let turn = session.turn();
        session.begin_turn().unwrap();
        session.step(StepBudget::default());

        // between two phases, before the economy's
        switch(&mut session, &[mill], true).unwrap();
        assert_eq!(session.begin_turn(), Ok(()), "it is under way");
        finish_turn(&mut session);
        assert_eq!(session.turn(), turn + 1);
        assert_eq!(
            building(&session, mill).halt(),
            Some(HaltCause::Unpowered),
            "it halts, like an AI's"
        );
        assert!(session.begin_turn().is_err(), "but the next is a new turn");
    }

    #[test]
    fn test_a_turn_is_never_refused_to_a_nation_left_to_a_controller() {
        let (mut session, first, _) = electric_session(0, 0);
        built(&mut session, MILL, 2, 1);
        assert!(session.begin_turn().is_err());
        session.set_controller(first, crate::game::ai::stub_ai_for(SEED, first));
        assert_eq!(session.begin_turn(), Ok(()));
    }

    /// What `viewer` is shown of a building: its state bits, turns left and total, and level.
    fn shown(session: &GameSession, viewer: NationId, id: BuildingId) -> (u8, u16, u16, u8) {
        let snapshot = session.snapshot(viewer);
        let at = snapshot
            .building_ids
            .iter()
            .position(|&shown| shown == id.raw())
            .expect("the viewer sees it");
        (
            snapshot.building_states[at],
            snapshot.building_turns_left[at],
            snapshot.building_turns_total[at],
            snapshot.building_levels[at],
        )
    }

    #[test]
    fn test_an_owner_is_shown_its_buildings_works_and_its_templates() {
        use crate::game::projection::building_states::{UNDER_CONSTRUCTION, UPGRADING};

        let (mut session, first, workshop) = workshop_session(100);
        let meta = session.snapshot(first).meta;
        let template = meta
            .building_templates
            .iter()
            .find(|template| template.r#type == WORKSHOP)
            .expect("in the meta");
        assert_eq!(template.id, WORKSHOP, "what a construct order names it by");
        assert_eq!(template.levels.len(), 2, "every level, for the panels");
        assert_eq!(template.levels[1].production, [(Resource::Food, 5)].into());
        assert_eq!(template.deposit, None);

        assert_eq!(
            shown(&session, first, workshop),
            (UNDER_CONSTRUCTION, 2, 2, 0)
        );
        resolve_turn(&mut session);
        assert_eq!(
            shown(&session, first, workshop),
            (UNDER_CONSTRUCTION, 1, 2, 0)
        );
        resolve_turn(&mut session);
        assert_eq!(shown(&session, first, workshop), (0, 0, 0, 1), "built");

        upgrade(&mut session, workshop).unwrap();
        assert_eq!(shown(&session, first, workshop), (UPGRADING, 1, 1, 1));
    }

    #[test]
    fn test_a_rival_sees_works_under_way_but_not_how_they_go_nor_a_halt() {
        use crate::game::projection::building_states::{HALTED, UNDER_CONSTRUCTION};

        let (mut session, first, workshop) = workshop_session(0);
        let second = NationId::from_index(1);
        // a scout of the other nation's, next to the works
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes).insert_unit(Unit::recruit(
            &scout_template(),
            second,
            at(3, 1),
        ));

        resolve_turn(&mut session);
        assert_eq!(
            shown(&session, first, workshop),
            (UNDER_CONSTRUCTION, 1, 2, 0)
        );
        assert_eq!(
            shown(&session, second, workshop),
            (UNDER_CONSTRUCTION, 0, 0, 0),
            "the scaffolding, not the turns"
        );

        // built, then unpaid: its owner has no credits
        resolve_turn(&mut session);
        resolve_turn(&mut session);
        assert_eq!(shown(&session, first, workshop), (HALTED, 0, 0, 1));
        assert_eq!(
            shown(&session, second, workshop),
            (0, 0, 0, 1),
            "a rival's upkeep is its own"
        );
    }

    #[test]
    fn test_only_its_owner_is_shown_what_a_building_goes_without_and_the_grid() {
        use crate::game::projection::building_states::{SWITCHED_OFF, UNPOWERED};

        let (mut session, first, _) = electric_session(0, 2);
        let second = NationId::from_index(1);
        let mill = built(&mut session, MILL, 2, 0);
        let lamp = built(&mut session, LAMP, 2, 1);
        // a scout of the other nation's, next to the lamp
        let mut changes = TurnChanges::new();
        WorldMut::new(&mut session.world, &mut changes).insert_unit(Unit::recruit(
            &scout_template(),
            second,
            at(3, 1),
        ));
        resolve_turn_unguarded(&mut session);
        assert_eq!(shown(&session, first, mill), (0, 0, 0, 1), "it runs");
        assert_eq!(shown(&session, first, lamp), (UNPOWERED, 0, 0, 1));
        assert_eq!(shown(&session, second, lamp), (0, 0, 0, 1));

        let forecast = grid(&session, first);
        assert_eq!(forecast.short, vec![lamp]);
        let grids = |viewer| {
            let nations = session.snapshot(viewer).meta.nations;
            nations.into_iter().map(|nation| nation.grid)
        };
        assert!(grids(first).eq([Some(forecast), None]));
        assert!(grids(second).eq([None, Some(Grid::default())]));

        // caught up with in the delta too: switching it off touches neither its tile nor its level
        let since = session.version();
        switch(&mut session, &[lamp], false).unwrap();
        assert_eq!(shown(&session, first, lamp), (SWITCHED_OFF, 0, 0, 1));
        assert_eq!(shown(&session, second, lamp), (0, 0, 0, 1));
        let Projection::Delta(delta) = session.project(first, since) else {
            panic!("a building is no reason to start over");
        };
        assert_eq!(delta.building_ids, vec![lamp.raw()]);
        assert_eq!(delta.building_states, vec![SWITCHED_OFF]);
    }

    #[test]
    fn test_a_deposit_drawn_on_is_caught_up_with_in_the_delta() {
        let (mut session, first, ..) = builders_session(0);
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 10);
        let deposit = session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(1, 0),
            stock,
            600,
        ));
        construct(&mut session, DRILL, 1, 0).unwrap();
        resolve_turn(&mut session);
        let version = session.version();

        resolve_turn(&mut session);

        let Projection::Delta(delta) = session.project(first, version) else {
            panic!("a turn must not cost a full snapshot");
        };
        let at = delta
            .deposits
            .ids
            .iter()
            .position(|&id| id == deposit.raw())
            .expect("the deposit it drew on");
        assert_eq!(delta.deposits.quantities[at], 6);
        assert_eq!(delta.deposits.turns_left[at], 1, "6 left, 4 a turn");
    }

    #[test]
    fn test_a_nation_view_knows_its_own_land_buildings_and_stockpile_and_deposits_it_saw() {
        let (mut session, first, second, ..) = builders_session(70);
        construct(&mut session, PLANT, 2, 1).unwrap();
        // a deposit far off in the other nation's corner, which the first has never explored
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 50);
        let unseen = session.world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at(8, 6),
            stock,
            600,
        ));

        let view = NationView::new(session.world(), first);
        let mut territory: Vec<CubeCoords> = view.territory().collect();
        territory.sort_by_key(|&coords| session.world().tile_index(coords));
        let mut ring: Vec<CubeCoords> = session
            .world()
            .tiles_within(at(1, 1), 1)
            .into_iter()
            .filter_map(|index| session.world().tile_coords(index))
            .collect();
        ring.sort_by_key(|&coords| session.world().tile_index(coords));
        assert_eq!(territory, ring, "the ring its settlement claimed");

        assert_eq!(view.own_buildings().count(), 1);
        assert_eq!(
            view.stockpile()
                .map(|held| held.quantity_of(Resource::Credits)),
            Some(30),
            "70, less the plant's 40"
        );
        let known: Vec<DepositId> = view.known_deposits().map(|(id, _)| id).collect();
        assert_eq!(known.len(), 3, "the three around its settlement");
        assert!(!known.contains(&unseen), "never explored");
        assert_eq!(
            view.building_templates().count(),
            3,
            "the rules, every nation's"
        );

        // and the other nation sees none of it
        let theirs = NationView::new(session.world(), second);
        assert_eq!(theirs.territory().count(), 0);
        assert_eq!(theirs.own_buildings().count(), 0);
        assert!(theirs.known_deposits().all(|(id, _)| id == unseen));
    }

    #[test]
    fn test_orders_are_only_taken_from_the_nation_being_played() {
        let (mut session, _, second, _, rival) = two_nation_session();
        session.set_controller(second, ControllerSlot::Human);
        // the active nation is the local player, so an order about another nation's unit is refused
        // as "not yours" rather than silently applied
        assert!(matches!(
            session.submit(GameCommand::FoundSettlement {
                founder: rival,
                name: Some("Nowhere".to_string()),
            }),
            Err(CommandRejection::NotYours(_))
        ));
    }
}

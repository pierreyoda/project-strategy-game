//! The game session, as the client holds it.
//!
//! The bridge owns a `GameSession` and nothing else: no reference into the world, no entity handle.
//! What crosses is commands in, events out, and buffers pulled on demand - never an object graph,
//! because a graph costs one JavaScript object per node and the map has up to a million tiles.
//!
//! The session is driven one `step` at a time by the worker on the other side. There is no progress
//! callback here, unlike `procgen_generate_planet`: that one call cannot be interrupted, so it has
//! to shout as it goes, while this one returns after every slice of work and lets its caller decide
//! what to do next.

use std::collections::{HashSet, VecDeque};

use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use asterra_core::{
    game::{
        ai::{ControllerSlot, NationView, stub_ai_for},
        events::GameEvent,
        genesis::{Homeland, WorldGenesis},
        journal::TurnChanges,
        projection::{Projection, Viewer, WorldDelta, WorldSnapshot},
        rng::{GameRng, GameSeed, RngPurpose},
        session::GameSession as CoreSession,
        state::{World, WorldMut},
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{HexMap, coordinates::CubeCoords, shape::RectangularHexMapShape},
    simulation::{
        buildings::BuildingTemplate,
        combat::{self, CombatRules},
        conquest,
        experience::Tiers,
        fog::TileVisibility,
        ids::{EntityIndex, NationId, SimulationID, UnitId},
        incidents::table::IncidentTable,
        logistics,
        market::MarketRules,
        military::{Unit, UnitTemplate},
        movement::{self, Reachable},
        nations::Nation,
        people::{mayors::MayorRules, names::Culture, rules::PeopleRules, traits::Trait},
        raiders::{self, RaiderRules},
        recruiting,
        research::Technologies,
        resources::{ResourceDataStorage, ResourceDataStore, ResourceDeposit},
        roads::planning::{GroundRefusal, RoadGround, RoadRules, RoadSurvey},
        settlements::{Settlement, SettlementLevels},
        storage::Storage,
    },
};
use asterra_procgen::{
    deposits::{self, DepositKind, DepositsGeneratorSettings, GeneratedDeposits},
    duel::{self, DuelSettings},
    forests::Forests,
    lairs::{self, GeneratedLair},
    map::{MAX_SEED, MapGenerator, MapGeneratorSettings},
    nations::{GeneratedNations, NationsGeneratorSettings, PlanetSurface},
};
use asterra_scripting::{
    AlertScripts, AlertsReport, NationSetup, ScriptEngine, ScriptSource, ScriptedConquestRules,
    ScriptedDistrictRules, ScriptedExperienceRules, ScriptedIncidentRules, ScriptedOutpostRules,
    ScriptedRaiderPace, StartingUnit,
};

use crate::wire::{
    CommandWire, EventWire, MapLayoutWire, MetaWire, NewGameSettings, PrizeWire, RejectionWire,
    RoadRouteWire, TargetWire, TurnRefusalWire, UnitOrdersWire, named,
};

/// Terrain of a tile the viewer has never explored.
///
/// Terrain is classified here rather than in `core`, so it is also filtered here: handing the
/// client the terrain of the whole map and covering it with fog on the other side would leak the
/// shape of the planet to anyone who opens the devtools.
const UNKNOWN_TERRAIN: u8 = 255;

/// Vegetation of a tile the viewer has never explored, for the same reason as `UNKNOWN_TERRAIN`.
const UNKNOWN_VEGETATION: u8 = 255;

/// What a planet's ground is, classified once when the game starts: neither the terrain nor the
/// vegetation changes during a game, so neither belongs in a delta - only what the viewer may know
/// of them does.
struct Ground {
    /// `TerrainKind` discriminants, row-major.
    terrain: Vec<u8>,
    /// `Vegetation` discriminants, row-major.
    vegetation: Vec<u8>,
}

impl Ground {
    /// What the viewer may know of the tile's terrain and vegetation, given its visibility - unless it is shown
    /// the whole map.
    fn seen(&self, index: usize, visibility: u8, whole_map: bool) -> (u8, u8) {
        if visibility == TileVisibility::Unexplored as u8 && !whole_map {
            return (UNKNOWN_TERRAIN, UNKNOWN_VEGETATION);
        }
        (
            self.terrain.get(index).copied().unwrap_or(UNKNOWN_TERRAIN),
            self.vegetation
                .get(index)
                .copied()
                .unwrap_or(UNKNOWN_VEGETATION),
        )
    }
}

/// What a game starts from: a planet, the nations on it and what lies in its ground.
struct GeneratedWorld {
    map: HexMap,
    surface: PlanetSurface,
    nations: GeneratedNations,
    deposits: GeneratedDeposits,
    deposit_settings: DepositsGeneratorSettings,
}

impl GeneratedWorld {
    /// The world these settings ask for, once they are known to be valid.
    fn generate(settings: &NewGameSettings) -> Self {
        let seed = settings.seed;
        match settings.layout {
            MapLayoutWire::Planet => {
                let map_settings = MapGeneratorSettings::new(seed, settings.columns, settings.rows)
                    .with_ocean_coverage(settings.ocean_coverage);
                let map = MapGenerator::from_settings(map_settings.clone()).generate(|_| {});
                let surface = PlanetSurface::classify(&map, &map_settings);
                let deposit_settings = DepositsGeneratorSettings::new(u64::from(seed));
                let (nations, deposits) = deposits::settle(
                    &surface,
                    &NationsGeneratorSettings::new(u64::from(seed), settings.nations),
                    &deposit_settings,
                );
                Self {
                    map,
                    surface,
                    nations,
                    deposits,
                    deposit_settings,
                }
            }
            MapLayoutWire::Duel => {
                let duel_settings = DuelSettings::new(seed, settings.columns, settings.rows)
                    .with_ocean_coverage(settings.ocean_coverage);
                let duel = duel::generate(&duel_settings, |_| {});
                Self {
                    map: duel.map,
                    surface: duel.surface,
                    nations: duel.settlement.nations,
                    deposits: duel.settlement.deposits,
                    // a draft changes their seed, and none of what is read of them from here
                    deposit_settings: duel_settings.deposits,
                }
            }
        }
    }
}

/// One playthrough, driven from the client's worker.
#[wasm_bindgen]
pub struct GameSession {
    inner: CoreSession,
    /// What the player is alerted to, as its scripts say. Outside of `core`, which knows nothing of
    /// alerts: they read the world and change none of it.
    alerts: AlertScripts,
    ground: Ground,
}

#[wasm_bindgen]
impl GameSession {
    /// Start a new game from `NewGameSettings` as JSON.
    ///
    /// Generating the planet happens here rather than in `core`: `procgen` depends on `core`, not
    /// the other way around.
    #[wasm_bindgen(js_name = newGame)]
    pub fn new_game(settings_json: &str) -> Result<GameSession, JsError> {
        let settings: NewGameSettings = serde_json::from_str(settings_json)
            .map_err(|error| JsError::new(&format!("invalid settings: {error}")))?;
        // `MapGeneratorSettings` panics on invalid settings, which is unrecoverable in WASM
        if settings.seed > MAX_SEED {
            return Err(JsError::new(&format!(
                "the seed must be at most {MAX_SEED}"
            )));
        }
        if settings.columns <= 0 || settings.rows <= 0 {
            return Err(JsError::new(
                "the map must have at least one column and one row",
            ));
        }
        if settings.nations == 0 {
            return Err(JsError::new("a game needs at least one nation"));
        }
        if let Some(reason) = settings.layout.refuses(settings.nations) {
            return Err(JsError::new(&reason));
        }
        if !(0.0..=1.0).contains(&settings.ocean_coverage) {
            return Err(JsError::new("the ocean coverage must be from 0 to 1"));
        }
        // scripts that do not load are a bug in the scripts, and no reason to generate a planet
        let sources: Vec<ScriptSource> = settings
            .scripts
            .iter()
            .cloned()
            .map(ScriptSource::from)
            .collect();
        let scripts =
            ScriptEngine::load(&sources).map_err(|error| JsError::new(&error.to_string()))?;
        let content = StartingContent::from_scripts(&scripts, settings.nations)
            .map_err(|error| JsError::new(&error))?;

        let shape = RectangularHexMapShape::new(settings.columns, settings.rows);
        let GeneratedWorld {
            map,
            surface,
            nations,
            deposits,
            deposit_settings,
        } = GeneratedWorld::generate(&settings);
        let terrain: Vec<u8> = surface.terrain().iter().map(|&kind| kind as u8).collect();
        let forests = Forests::grow(&surface);
        let vegetation = forests.vegetation();

        let mut world = World::new(shape, map);
        // the simulation reads the ground for its rules; the client gets the same kinds from `terrain`
        world.paint_terrain(surface.terrain());
        world.paint_vegetation(&vegetation);
        lay_deposits(&mut world, &deposits, &deposit_settings);
        let seed: GameSeed = settings.seed.into();
        let rules = content.raiders.as_ref().map(|(rules, _)| rules);
        let lairs =
            rules.map(|rules| lairs::place(&surface, &forests, &nations, &deposits, rules, seed));
        let capitals = set_up_world(&mut world, &nations, content, seed);
        place_starting_units(&mut world, &scripts, &capitals, seed)
            .map_err(|error| JsError::new(&error))?;
        // after them: a nation's units are numbered alike with raiders and without
        found_lairs(&mut world, &lairs.unwrap_or_default());

        let local_player = NationId::from_index(0);
        let mut inner = CoreSession::new(world, settings.seed as u64, local_player);
        for index in 1..settings.nations as usize {
            let nation = NationId::from_index(index);
            let controller = match scripts.controller_for(nation, inner.seed()) {
                Some(scripted) => ControllerSlot::Ai(Box::new(scripted)),
                None => stub_ai_for(inner.seed(), nation),
            };
            inner.set_controller(nation, controller);
        }
        let nations = inner.world().nations().iter();
        let raiders = nations.filter(|(_, nation)| nation.is_raiders());
        for raiders in raiders.map(|(id, _)| id).collect::<Vec<_>>() {
            let controller = match scripts.raiders_for(raiders, inner.seed()) {
                Some(scripted) => ControllerSlot::Ai(Box::new(scripted)),
                None => stub_ai_for(inner.seed(), raiders),
            };
            inner.set_controller(raiders, controller);
        }

        Ok(Self {
            inner,
            alerts: scripts.into_alerts(),
            ground: Ground {
                terrain,
                vegetation: vegetation.iter().map(|&grown| grown as u8).collect(),
            },
        })
    }

    /// The nation this client plays.
    #[wasm_bindgen(getter, js_name = localPlayer)]
    pub fn local_player(&self) -> u16 {
        self.inner.local_player().raw()
    }

    #[wasm_bindgen(getter)]
    pub fn turn(&self) -> u32 {
        self.inner.turn()
    }

    /// The world's current version, which the client passes back to `project`.
    #[wasm_bindgen(getter)]
    pub fn version(&self) -> f64 {
        self.inner.version() as f64
    }

    /// Send an order. `Ok(None)` means it was taken, `Ok(Some(json))` that it was refused
    /// (a `RejectionWire`), and `Err` that the JSON itself made no sense.
    ///
    /// The distinction matters: a refusal is gameplay and belongs in the UI, a parse error is a bug
    /// in the client.
    pub fn submit(&mut self, command_json: &str) -> Result<Option<String>, JsError> {
        let command: CommandWire = serde_json::from_str(command_json)
            .map_err(|error| JsError::new(&format!("invalid command: {error}")))?;
        match self.inner.submit(command.into()) {
            Ok(()) => Ok(None),
            Err(rejection) => {
                let wire = RejectionWire::from(&rejection);
                Ok(Some(serde_json::to_string(&wire).map_err(to_js_error)?))
            }
        }
    }

    /// Start resolving a turn. `Ok(None)` means it began, or that one was already being resolved,
    /// and `Ok(Some(json))` that the player has to settle something first (a `TurnRefusalWire`).
    #[wasm_bindgen(js_name = beginTurn)]
    pub fn begin_turn(&mut self) -> Result<Option<String>, JsError> {
        match self.inner.begin_turn() {
            Ok(()) => Ok(None),
            Err(refusal) => {
                let wire = TurnRefusalWire::from(&refusal);
                Ok(Some(serde_json::to_string(&wire).map_err(to_js_error)?))
            }
        }
    }

    /// Do one bounded slice of turn resolution, and report where it got to.
    pub fn step(&mut self) -> TurnStepView {
        TurnStepView::from(self.inner.step(StepBudget::default()))
    }

    /// Everything buffered since the last drain, as a JSON array of `EventWire`.
    #[wasm_bindgen(js_name = drainEvents)]
    pub fn drain_events(&mut self) -> Result<String, JsError> {
        let viewer = self.inner.local_player();
        // what a rival learns, and what happens to it, is its own to know: not even the client is told
        let is_told = |event: &&GameEvent| match event {
            GameEvent::TechnologyDiscovered { nation, .. }
            | GameEvent::TierReached { nation, .. }
            | GameEvent::IncidentRaised { nation, .. }
            | GameEvent::IncidentAnswered { nation, .. }
            | GameEvent::LairFounded { nation, .. }
            | GameEvent::LairCleared { nation, .. }
            | GameEvent::RaidGathering { nation, .. }
            | GameEvent::RaidOver { nation, .. }
            | GameEvent::SettlementSacked { nation, .. }
            | GameEvent::OutpostRazed { nation, .. } => *nation == viewer,
            _ => true,
        };
        let events = self.inner.drain_events();
        let events: Vec<EventWire> = events.iter().filter(is_told).map(EventWire::from).collect();
        serde_json::to_string(&events).map_err(to_js_error)
    }

    /// Where `viewer`'s `unit` can get to this turn, by the rules an order is judged by, or
    /// `undefined` for a unit the viewer does not own. See `simulation::movement::reachable`.
    pub fn reachable(&self, viewer: u16, unit: u32) -> Option<ReachableView> {
        movement::reachable(
            self.inner.world(),
            NationId::from_index(viewer as usize),
            UnitId::from_index(unit as usize),
        )
        .map(|inner| ReachableView { inner })
    }

    /// What `viewer`'s `unit` can be ordered besides going somewhere, as the JSON of a `UnitOrdersWire`: the
    /// enemies it can attack, with the forecast of each, and replacing a company it lost. `undefined` for a unit
    /// the viewer does not own.
    #[wasm_bindgen(js_name = unitOrders)]
    pub fn unit_orders(&self, viewer: u16, unit: u32) -> Result<Option<String>, JsError> {
        let world = self.inner.world();
        let viewer = NationId::from_index(viewer as usize);
        let id = UnitId::from_index(unit as usize);
        let Some(unit) = world.units().get(id).filter(|unit| unit.owner() == viewer) else {
            return Ok(None);
        };
        let orders = UnitOrdersWire {
            targets: combat::targets_of(world, viewer, id)
                .into_iter()
                .map(TargetWire::from)
                .collect(),
            prizes: conquest::prizes_of(world, viewer, id)
                .into_iter()
                .map(PrizeWire::from)
                .collect(),
            replacement: recruiting::replacement_for(world, unit).into(),
            returned: named(&recruiting::left_by(world, unit)),
        };
        serde_json::to_string(&orders)
            .map(Some)
            .map_err(to_js_error)
    }

    /// The tiles a node on `tile` carrying supply `range` points on would bring into supply for
    /// `viewer`, as far as it knows. See `simulation::logistics::supply_brought`.
    #[wasm_bindgen(js_name = supplyBrought)]
    pub fn supply_brought(&self, viewer: u16, tile: u32, range: u8) -> Vec<u32> {
        let viewer = NationId::from_index(viewer as usize);
        logistics::supply_brought(self.inner.world(), viewer, tile, range)
    }

    /// What each tile of the map is to a road of `viewer`'s, as far as it knows: see
    /// `road_ground_code`. Empty in a scenario without roads to lay.
    #[wasm_bindgen(js_name = roadGround)]
    pub fn road_ground(&self, viewer: u16) -> Vec<u8> {
        self.road_survey(viewer).map_or_else(Vec::new, |survey| {
            let ground = survey.ground().iter();
            ground.map(|&ground| road_ground_code(ground)).collect()
        })
    }

    /// The best road for `viewer` through some tiles, the first being where it starts, as the JSON of a
    /// `RoadRouteWire`; `undefined` in a scenario without roads to lay. See `RoadSurvey::route`.
    #[wasm_bindgen(js_name = roadRoute)]
    pub fn road_route(&self, viewer: u16, stops: Vec<u32>) -> Result<Option<String>, JsError> {
        self.road_survey(viewer)
            .map(|survey| {
                let route = RoadRouteWire::from(survey.route(&stops));
                serde_json::to_string(&route).map_err(to_js_error)
            })
            .transpose()
    }

    /// Everything the viewer can see, from scratch - or the whole map, for the debug menu (see
    /// `projection::Viewer`).
    pub fn snapshot(&self, viewer: u16, whole_map: bool) -> WorldSnapshotView {
        let nation = NationId::from_index(viewer as usize);
        WorldSnapshotView::build(
            self.inner.snapshot(Viewer { nation, whole_map }),
            &self.ground,
            self.alerts_of(nation),
        )
    }

    /// What the viewer has to be sent to catch up with `since`.
    ///
    /// Whether that is a delta or a whole new snapshot is `core`'s call, not the client's. `whole_map` has to be
    /// what the client was last sent: turning it on or off takes a snapshot.
    pub fn project(&self, viewer: u16, since: f64, whole_map: bool) -> WorldProjectionView {
        let nation = NationId::from_index(viewer as usize);
        let viewer = Viewer { nation, whole_map };
        match self.inner.project(viewer, since.max(0.0) as u64) {
            Projection::Delta(delta) => WorldProjectionView {
                full: None,
                delta: Some(WorldDeltaView::build(
                    delta,
                    &self.ground,
                    self.alerts_of(nation),
                )),
            },
            Projection::Full(snapshot) => WorldProjectionView {
                full: Some(WorldSnapshotView::build(
                    snapshot,
                    &self.ground,
                    self.alerts_of(nation),
                )),
                delta: None,
            },
        }
    }
}

/// A tile's code among those of `GameSession::road_ground`, which the client's `RoadGround` names.
fn road_ground_code(ground: RoadGround) -> u8 {
    match ground {
        RoadGround::Open => 0,
        RoadGround::Start => 1,
        RoadGround::Refused(GroundRefusal::Mountains) => 2,
        RoadGround::Refused(GroundRefusal::Water) => 3,
        RoadGround::Refused(GroundRefusal::RivalLand) => 4,
        RoadGround::Refused(GroundRefusal::Unexplored | GroundRefusal::OffMap) => 5,
    }
}

impl GameSession {
    /// The game itself, for the duels to be played without a client.
    #[cfg(test)]
    pub(crate) fn into_core(self) -> CoreSession {
        self.inner
    }

    fn road_survey(&self, viewer: u16) -> Option<RoadSurvey> {
        RoadSurvey::of(self.inner.world(), NationId::from_index(viewer as usize))
    }

    /// What there is to alert `viewer` to, as things stand. It goes with every projection: nothing the
    /// alerts are about changes without one.
    fn alerts_of(&self, viewer: NationId) -> AlertsReport {
        self.alerts
            .raise(&NationView::new(self.inner.world(), viewer))
    }
}

/// Where a `step` got to.
#[wasm_bindgen]
pub struct TurnStepView {
    phase: String,
    percent: u8,
    done: bool,
    idle: bool,
    turn: u32,
    version: f64,
}

#[wasm_bindgen]
impl TurnStepView {
    /// `TurnPhase::name`, or `"idle"` / `"done"`.
    #[wasm_bindgen(getter)]
    pub fn phase(&self) -> String {
        self.phase.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn percent(&self) -> u8 {
        self.percent
    }

    /// Whether the turn just finished: the client fetches its projection now.
    #[wasm_bindgen(getter)]
    pub fn done(&self) -> bool {
        self.done
    }

    /// Whether no turn was being resolved at all.
    #[wasm_bindgen(getter)]
    pub fn idle(&self) -> bool {
        self.idle
    }

    #[wasm_bindgen(getter)]
    pub fn turn(&self) -> u32 {
        self.turn
    }

    #[wasm_bindgen(getter)]
    pub fn version(&self) -> f64 {
        self.version
    }
}

impl From<TurnProgress> for TurnStepView {
    fn from(value: TurnProgress) -> Self {
        match value {
            TurnProgress::Idle => Self {
                phase: "idle".to_string(),
                percent: 0,
                done: false,
                idle: true,
                turn: 0,
                version: 0.0,
            },
            TurnProgress::Working { phase, percent } => Self {
                phase: phase.name().to_string(),
                percent,
                done: false,
                idle: false,
                turn: 0,
                version: 0.0,
            },
            TurnProgress::Done { turn, version } => Self {
                phase: "done".to_string(),
                percent: 100,
                done: true,
                idle: false,
                turn,
                version: version as f64,
            },
        }
    }
}

/// A full projection. Every getter copies into a typed array, so read each one once.
#[wasm_bindgen]
pub struct WorldSnapshotView {
    meta: String,
    columns: i16,
    rows: i16,
    terrain: Vec<u8>,
    vegetation: Vec<u8>,
    inner: WorldSnapshot,
}

#[wasm_bindgen]
impl WorldSnapshotView {
    /// `MetaWire` as JSON: turn, version, nations, stockpiles.
    #[wasm_bindgen(getter)]
    pub fn meta(&self) -> String {
        self.meta.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> i16 {
        self.columns
    }

    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> i16 {
        self.rows
    }

    /// `TerrainKind` discriminants, for the whole map.
    #[wasm_bindgen(getter)]
    pub fn terrain(&self) -> Vec<u8> {
        self.terrain.clone()
    }

    /// `Vegetation` discriminants, for the whole map, `UNKNOWN_VEGETATION` where never explored.
    #[wasm_bindgen(getter)]
    pub fn vegetation(&self) -> Vec<u8> {
        self.vegetation.clone()
    }

    /// In meters, zeroed on tiles the viewer has never explored.
    #[wasm_bindgen(getter)]
    pub fn elevations(&self) -> Vec<i16> {
        self.inner.elevations.clone()
    }

    /// `TileVisibility` discriminants.
    #[wasm_bindgen(getter)]
    pub fn visibility(&self) -> Vec<u8> {
        self.inner.visibility.clone()
    }

    /// Owning nation per tile, `0xFFFF` where none or unknown.
    #[wasm_bindgen(getter, js_name = tileOwner)]
    pub fn tile_owner(&self) -> Vec<u16> {
        self.inner.tile_owner.clone()
    }

    /// Nation whose sphere of influence holds each tile, `0xFFFF` where none or unknown: the
    /// viewer's own everywhere, a rival's only once the tile is explored.
    #[wasm_bindgen(getter, js_name = tileSphere)]
    pub fn tile_sphere(&self) -> Vec<u16> {
        self.inner.tile_sphere.clone()
    }

    #[wasm_bindgen(getter, js_name = tileFlags)]
    pub fn tile_flags(&self) -> Vec<u8> {
        self.inner.tile_flags.clone()
    }

    /// The edges a road leaves each tile by, streets included: see `simulation::roads::Exits`.
    #[wasm_bindgen(getter, js_name = tileRoads)]
    pub fn tile_roads(&self) -> Vec<u8> {
        self.inner.tile_roads.clone()
    }

    #[wasm_bindgen(getter, js_name = unitIds)]
    pub fn unit_ids(&self) -> Vec<u32> {
        self.inner.unit_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = unitTiles)]
    pub fn unit_tiles(&self) -> Vec<u32> {
        self.inner.unit_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = unitOwners)]
    pub fn unit_owners(&self) -> Vec<u16> {
        self.inner.unit_owners.clone()
    }

    /// Every company of each unit, whatever its state.
    #[wasm_bindgen(getter, js_name = unitCompanies)]
    pub fn unit_companies(&self) -> Vec<u8> {
        self.inner.unit_companies.clone()
    }

    #[wasm_bindgen(getter, js_name = unitSuppressed)]
    pub fn unit_suppressed(&self) -> Vec<u8> {
        self.inner.unit_suppressed.clone()
    }

    #[wasm_bindgen(getter, js_name = unitLost)]
    pub fn unit_lost(&self) -> Vec<u8> {
        self.inner.unit_lost.clone()
    }

    /// Indices into the meta's `unitTemplates`.
    #[wasm_bindgen(getter, js_name = unitKinds)]
    pub fn unit_kinds(&self) -> Vec<u8> {
        self.inner.unit_kinds.clone()
    }

    #[wasm_bindgen(getter, js_name = unitMovementLeft)]
    pub fn unit_movement_left(&self) -> Vec<u8> {
        self.inner.unit_movement_left.clone()
    }

    /// The turns each has gone without supply; zero for a rival's.
    #[wasm_bindgen(getter, js_name = unitTurnsUnsupplied)]
    pub fn unit_turns_unsupplied(&self) -> Vec<u8> {
        self.inner.unit_turns_unsupplied.clone()
    }

    /// The rank of each one's tier in the meta's `tiers`.
    #[wasm_bindgen(getter, js_name = unitTiers)]
    pub fn unit_tiers(&self) -> Vec<u8> {
        self.inner.unit_tiers.clone()
    }

    /// What each has learned; zero for a rival's.
    #[wasm_bindgen(getter, js_name = unitExperience)]
    pub fn unit_experience(&self) -> Vec<u32> {
        self.inner.unit_experience.clone()
    }

    /// `unit_states` bits: what each did.
    #[wasm_bindgen(getter, js_name = unitStates)]
    pub fn unit_states(&self) -> Vec<u8> {
        self.inner.unit_states.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementIds)]
    pub fn settlement_ids(&self) -> Vec<u32> {
        self.inner.settlement_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementTiles)]
    pub fn settlement_tiles(&self) -> Vec<u32> {
        self.inner.settlement_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementOwners)]
    pub fn settlement_owners(&self) -> Vec<u16> {
        self.inner.settlement_owners.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementStages)]
    pub fn settlement_stages(&self) -> Vec<u8> {
        self.inner.settlement_stages.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingIds)]
    pub fn building_ids(&self) -> Vec<u32> {
        self.inner.building_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingTiles)]
    pub fn building_tiles(&self) -> Vec<u32> {
        self.inner.building_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingOwners)]
    pub fn building_owners(&self) -> Vec<u16> {
        self.inner.building_owners.clone()
    }

    /// Indices into the meta's `buildingTemplates`.
    #[wasm_bindgen(getter, js_name = buildingKinds)]
    pub fn building_kinds(&self) -> Vec<u8> {
        self.inner.building_kinds.clone()
    }

    /// 0 while a building is first being built.
    #[wasm_bindgen(getter, js_name = buildingLevels)]
    pub fn building_levels(&self) -> Vec<u8> {
        self.inner.building_levels.clone()
    }

    /// `projection::building_states` bits; a rival's halted bit is never set.
    #[wasm_bindgen(getter, js_name = buildingStates)]
    pub fn building_states(&self) -> Vec<u8> {
        self.inner.building_states.clone()
    }

    /// Zero without works under way, and for a rival's building.
    #[wasm_bindgen(getter, js_name = buildingTurnsLeft)]
    pub fn building_turns_left(&self) -> Vec<u16> {
        self.inner.building_turns_left.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingTurnsTotal)]
    pub fn building_turns_total(&self) -> Vec<u16> {
        self.inner.building_turns_total.clone()
    }

    #[wasm_bindgen(getter, js_name = depositIds)]
    pub fn deposit_ids(&self) -> Vec<u32> {
        self.inner.deposits.ids.clone()
    }

    #[wasm_bindgen(getter, js_name = depositTiles)]
    pub fn deposit_tiles(&self) -> Vec<u32> {
        self.inner.deposits.tiles.clone()
    }

    /// `Resource` discriminants, in the order of the client's `RESOURCES`.
    #[wasm_bindgen(getter, js_name = depositResources)]
    pub fn deposit_resources(&self) -> Vec<u8> {
        self.inner.deposits.resources.clone()
    }

    /// 1 to 3, 0 once exhausted.
    #[wasm_bindgen(getter, js_name = depositLevels)]
    pub fn deposit_levels(&self) -> Vec<u8> {
        self.inner.deposits.levels.clone()
    }

    #[wasm_bindgen(getter, js_name = depositQuantities)]
    pub fn deposit_quantities(&self) -> Vec<u32> {
        self.inner.deposits.quantities.clone()
    }

    #[wasm_bindgen(getter, js_name = depositRecharges)]
    pub fn deposit_recharges(&self) -> Vec<u32> {
        self.inner.deposits.recharges.clone()
    }

    /// `0xFFFF` while nothing draws on the deposit.
    #[wasm_bindgen(getter, js_name = depositTurnsLeft)]
    pub fn deposit_turns_left(&self) -> Vec<u16> {
        self.inner.deposits.turns_left.clone()
    }
}

impl WorldSnapshotView {
    fn build(snapshot: WorldSnapshot, ground: &Ground, alerts: AlertsReport) -> Self {
        let whole_map = snapshot.meta.whole_map;
        let (terrain, vegetation) = snapshot
            .visibility
            .iter()
            .enumerate()
            .map(|(index, &visibility)| ground.seen(index, visibility, whole_map))
            .unzip();
        Self {
            meta: meta_json(&MetaWire::new(&snapshot.meta, alerts)),
            columns: snapshot.columns,
            rows: snapshot.rows,
            terrain,
            vegetation,
            inner: snapshot,
        }
    }
}

/// The tiles a unit can end its turn on: three parallel arrays, see `movement::Reachable`.
#[wasm_bindgen]
pub struct ReachableView {
    inner: Reachable,
}

#[wasm_bindgen]
impl ReachableView {
    /// Row-major indices, ascending, the unit's own tile included.
    #[wasm_bindgen(getter)]
    pub fn tiles(&self) -> Vec<u32> {
        self.inner.tiles.clone()
    }

    /// Half points spent to reach each tile.
    #[wasm_bindgen(getter)]
    pub fn costs(&self) -> Vec<u8> {
        self.inner.costs.clone()
    }

    /// The tile before each one on its cheapest path; the origin names itself.
    #[wasm_bindgen(getter)]
    pub fn parents(&self) -> Vec<u32> {
        self.inner.parents.clone()
    }
}

/// A catch-up. The tile arrays are parallel to `tileIndices`, not to the map.
#[wasm_bindgen]
pub struct WorldDeltaView {
    meta: String,
    terrain: Vec<u8>,
    vegetation: Vec<u8>,
    inner: WorldDelta,
}

#[wasm_bindgen]
impl WorldDeltaView {
    #[wasm_bindgen(getter)]
    pub fn meta(&self) -> String {
        self.meta.clone()
    }

    /// Row-major indices of the tiles that changed.
    #[wasm_bindgen(getter, js_name = tileIndices)]
    pub fn tile_indices(&self) -> Vec<u32> {
        self.inner.tile_indices.clone()
    }

    /// `TerrainKind` discriminants of those tiles.
    ///
    /// Terrain never changes, but what the viewer is allowed to know of it does: a tile explored
    /// this turn is where its terrain stops being `UNKNOWN_TERRAIN`.
    #[wasm_bindgen(getter)]
    pub fn terrain(&self) -> Vec<u8> {
        self.terrain.clone()
    }

    /// `Vegetation` discriminants of those tiles, like `terrain`.
    #[wasm_bindgen(getter)]
    pub fn vegetation(&self) -> Vec<u8> {
        self.vegetation.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn elevations(&self) -> Vec<i16> {
        self.inner.elevations.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn visibility(&self) -> Vec<u8> {
        self.inner.visibility.clone()
    }

    #[wasm_bindgen(getter, js_name = tileOwner)]
    pub fn tile_owner(&self) -> Vec<u16> {
        self.inner.tile_owner.clone()
    }

    #[wasm_bindgen(getter, js_name = tileSphere)]
    pub fn tile_sphere(&self) -> Vec<u16> {
        self.inner.tile_sphere.clone()
    }

    #[wasm_bindgen(getter, js_name = tileFlags)]
    pub fn tile_flags(&self) -> Vec<u8> {
        self.inner.tile_flags.clone()
    }

    /// The edges a road leaves each tile by, streets included: see `simulation::roads::Exits`.
    #[wasm_bindgen(getter, js_name = tileRoads)]
    pub fn tile_roads(&self) -> Vec<u8> {
        self.inner.tile_roads.clone()
    }

    #[wasm_bindgen(getter, js_name = unitIds)]
    pub fn unit_ids(&self) -> Vec<u32> {
        self.inner.unit_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = unitTiles)]
    pub fn unit_tiles(&self) -> Vec<u32> {
        self.inner.unit_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = unitOwners)]
    pub fn unit_owners(&self) -> Vec<u16> {
        self.inner.unit_owners.clone()
    }

    /// Every company of each unit, whatever its state.
    #[wasm_bindgen(getter, js_name = unitCompanies)]
    pub fn unit_companies(&self) -> Vec<u8> {
        self.inner.unit_companies.clone()
    }

    #[wasm_bindgen(getter, js_name = unitSuppressed)]
    pub fn unit_suppressed(&self) -> Vec<u8> {
        self.inner.unit_suppressed.clone()
    }

    #[wasm_bindgen(getter, js_name = unitLost)]
    pub fn unit_lost(&self) -> Vec<u8> {
        self.inner.unit_lost.clone()
    }

    /// Indices into the meta's `unitTemplates`.
    #[wasm_bindgen(getter, js_name = unitKinds)]
    pub fn unit_kinds(&self) -> Vec<u8> {
        self.inner.unit_kinds.clone()
    }

    #[wasm_bindgen(getter, js_name = unitMovementLeft)]
    pub fn unit_movement_left(&self) -> Vec<u8> {
        self.inner.unit_movement_left.clone()
    }

    /// The turns each has gone without supply; zero for a rival's.
    #[wasm_bindgen(getter, js_name = unitTurnsUnsupplied)]
    pub fn unit_turns_unsupplied(&self) -> Vec<u8> {
        self.inner.unit_turns_unsupplied.clone()
    }

    /// The rank of each one's tier in the meta's `tiers`.
    #[wasm_bindgen(getter, js_name = unitTiers)]
    pub fn unit_tiers(&self) -> Vec<u8> {
        self.inner.unit_tiers.clone()
    }

    /// What each has learned; zero for a rival's.
    #[wasm_bindgen(getter, js_name = unitExperience)]
    pub fn unit_experience(&self) -> Vec<u32> {
        self.inner.unit_experience.clone()
    }

    /// `unit_states` bits: what each did.
    #[wasm_bindgen(getter, js_name = unitStates)]
    pub fn unit_states(&self) -> Vec<u8> {
        self.inner.unit_states.clone()
    }

    /// Units the client must drop: destroyed, or simply no longer in sight.
    #[wasm_bindgen(getter, js_name = unitsRemoved)]
    pub fn units_removed(&self) -> Vec<u32> {
        self.inner.units_removed.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementIds)]
    pub fn settlement_ids(&self) -> Vec<u32> {
        self.inner.settlement_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementTiles)]
    pub fn settlement_tiles(&self) -> Vec<u32> {
        self.inner.settlement_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementOwners)]
    pub fn settlement_owners(&self) -> Vec<u16> {
        self.inner.settlement_owners.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementStages)]
    pub fn settlement_stages(&self) -> Vec<u8> {
        self.inner.settlement_stages.clone()
    }

    #[wasm_bindgen(getter, js_name = settlementsRemoved)]
    pub fn settlements_removed(&self) -> Vec<u32> {
        self.inner.settlements_removed.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingIds)]
    pub fn building_ids(&self) -> Vec<u32> {
        self.inner.building_ids.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingTiles)]
    pub fn building_tiles(&self) -> Vec<u32> {
        self.inner.building_tiles.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingOwners)]
    pub fn building_owners(&self) -> Vec<u16> {
        self.inner.building_owners.clone()
    }

    /// Indices into the meta's `buildingTemplates`.
    #[wasm_bindgen(getter, js_name = buildingKinds)]
    pub fn building_kinds(&self) -> Vec<u8> {
        self.inner.building_kinds.clone()
    }

    /// 0 while a building is first being built.
    #[wasm_bindgen(getter, js_name = buildingLevels)]
    pub fn building_levels(&self) -> Vec<u8> {
        self.inner.building_levels.clone()
    }

    /// `projection::building_states` bits; a rival's halted bit is never set.
    #[wasm_bindgen(getter, js_name = buildingStates)]
    pub fn building_states(&self) -> Vec<u8> {
        self.inner.building_states.clone()
    }

    /// Zero without works under way, and for a rival's building.
    #[wasm_bindgen(getter, js_name = buildingTurnsLeft)]
    pub fn building_turns_left(&self) -> Vec<u16> {
        self.inner.building_turns_left.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingTurnsTotal)]
    pub fn building_turns_total(&self) -> Vec<u16> {
        self.inner.building_turns_total.clone()
    }

    #[wasm_bindgen(getter, js_name = depositIds)]
    pub fn deposit_ids(&self) -> Vec<u32> {
        self.inner.deposits.ids.clone()
    }

    #[wasm_bindgen(getter, js_name = depositTiles)]
    pub fn deposit_tiles(&self) -> Vec<u32> {
        self.inner.deposits.tiles.clone()
    }

    /// `Resource` discriminants, in the order of the client's `RESOURCES`.
    #[wasm_bindgen(getter, js_name = depositResources)]
    pub fn deposit_resources(&self) -> Vec<u8> {
        self.inner.deposits.resources.clone()
    }

    /// 1 to 3, 0 once exhausted.
    #[wasm_bindgen(getter, js_name = depositLevels)]
    pub fn deposit_levels(&self) -> Vec<u8> {
        self.inner.deposits.levels.clone()
    }

    #[wasm_bindgen(getter, js_name = depositQuantities)]
    pub fn deposit_quantities(&self) -> Vec<u32> {
        self.inner.deposits.quantities.clone()
    }

    #[wasm_bindgen(getter, js_name = depositRecharges)]
    pub fn deposit_recharges(&self) -> Vec<u32> {
        self.inner.deposits.recharges.clone()
    }

    /// `0xFFFF` while nothing draws on the deposit.
    #[wasm_bindgen(getter, js_name = depositTurnsLeft)]
    pub fn deposit_turns_left(&self) -> Vec<u16> {
        self.inner.deposits.turns_left.clone()
    }

    #[wasm_bindgen(getter, js_name = buildingsRemoved)]
    pub fn buildings_removed(&self) -> Vec<u32> {
        self.inner.buildings_removed.clone()
    }
}

impl WorldDeltaView {
    fn build(delta: WorldDelta, ground: &Ground, alerts: AlertsReport) -> Self {
        let whole_map = delta.meta.whole_map;
        let (terrain, vegetation) = delta
            .tile_indices
            .iter()
            .zip(delta.visibility.iter())
            .map(|(&index, &visibility)| ground.seen(index as usize, visibility, whole_map))
            .unzip();
        Self {
            meta: meta_json(&MetaWire::new(&delta.meta, alerts)),
            terrain,
            vegetation,
            inner: delta,
        }
    }
}

/// Either a catch-up or a whole new snapshot, whichever `core` decided on.
#[wasm_bindgen]
pub struct WorldProjectionView {
    full: Option<WorldSnapshotView>,
    delta: Option<WorldDeltaView>,
}

#[wasm_bindgen]
impl WorldProjectionView {
    /// Whether the client has to replace everything it holds.
    #[wasm_bindgen(getter, js_name = isFull)]
    pub fn is_full(&self) -> bool {
        self.full.is_some()
    }

    /// Take the snapshot out, if this is one. Returns `undefined` the second time.
    #[wasm_bindgen(js_name = takeFull)]
    pub fn take_full(&mut self) -> Option<WorldSnapshotView> {
        self.full.take()
    }

    /// Take the delta out, if this is one. Returns `undefined` the second time.
    #[wasm_bindgen(js_name = takeDelta)]
    pub fn take_delta(&mut self) -> Option<WorldDeltaView> {
        self.delta.take()
    }
}

/// What a new game starts with, as its scenario script says it.
struct StartingContent {
    unit_templates: Vec<UnitTemplate>,
    building_templates: Vec<BuildingTemplate>,
    /// What a district costs; none, and the game has no districts.
    district_rules: Option<ScriptedDistrictRules>,
    /// How the price of outposts rises; none, and it does not.
    outpost_rules: Option<ScriptedOutpostRules>,
    /// What becomes of a settlement that is taken; none, and nothing ever is.
    conquest_rules: Option<ScriptedConquestRules>,
    /// What happens to nations by itself, and what it says of it; none, and nothing does.
    incidents: Option<(IncidentTable, ScriptedIncidentRules)>,
    /// What each level of a settlement takes and gives.
    settlement_levels: SettlementLevels,
    /// What people pay, eat and house themselves in.
    people_rules: PeopleRules,
    /// What laying roads asks; none, and none can be laid.
    road_rules: Option<RoadRules>,
    /// The most a nation holds of some resources, its buildings aside.
    storage: Storage,
    /// What the market trades; none, and there is no market.
    market_rules: Option<MarketRules>,
    /// What there is to research; none, and there is no research.
    technologies: Technologies,
    /// What fighting comes to; none, and nobody does.
    combat_rules: Option<CombatRules>,
    /// The tiers divisions go through, and what they learn; none, and they learn nothing.
    experience: Option<(Tiers, ScriptedExperienceRules)>,
    /// What the nations' settlements and leaders are named out of.
    cultures: Vec<Culture>,
    traits: Vec<Trait>,
    /// What mayors are made out of; none, and settlements run themselves.
    mayor_rules: Option<MayorRules>,
    /// One per nation, in `NationId` order.
    nations: Vec<NationSetup>,
    /// What it makes of raiders; none, and there are none.
    raiders: Option<(RaiderRules, ScriptedRaiderPace)>,
    /// The nations their sides are, which come after the others.
    raider_nations: Vec<Nation>,
}

impl StartingContent {
    /// Everything the game's scenario says, every slot asked for up front: a slot the script gets
    /// wrong is refused before a planet is generated for nothing.
    fn from_scripts(scripts: &ScriptEngine, nations: u16) -> Result<Self, String> {
        let scenario = scripts
            .scenario()
            .ok_or("a game needs a scenario script, to say what its nations start with")?;
        Ok(Self {
            unit_templates: scenario.unit_templates().collect(),
            building_templates: scenario.building_templates().collect(),
            district_rules: scenario.district_rules(),
            outpost_rules: scenario.outpost_rules(),
            conquest_rules: scenario.conquest_rules(),
            incidents: scenario.incidents(),
            settlement_levels: scenario.settlement_levels(),
            people_rules: scenario.people_rules(),
            road_rules: scenario.road_rules(),
            storage: scenario.storage(),
            market_rules: scenario.market_rules(),
            technologies: scenario.technologies(),
            combat_rules: scenario.combat_rules(),
            experience: scenario.experience(),
            cultures: scenario.cultures().cloned().collect(),
            traits: scenario.traits().cloned().collect(),
            mayor_rules: scenario.mayor_rules(),
            nations: (0..nations as usize)
                .map(|slot| scenario.nation(slot).map_err(|error| error.to_string()))
                .collect::<Result<_, _>>()?,
            raiders: scenario.raiders(),
            raider_nations: scenario.raider_nations(),
        })
    }
}

/// Write the starting content into the world, where the nations generator placed each nation: its
/// capital and its turn-1 territory. What a settlement is called, who runs it and what they are called in turn
/// is drawn from `seed`, the playthrough's. Returns each nation with where its capital is.
fn set_up_world(
    world: &mut World,
    generated: &GeneratedNations,
    content: StartingContent,
    seed: GameSeed,
) -> Vec<(NationId, CubeCoords)> {
    for template in content.unit_templates {
        world.register_unit_template(template);
    }
    for template in content.building_templates {
        world.register_building_template(template);
    }
    if let Some(rules) = content.district_rules {
        world.set_district_rules(Box::new(rules));
    }
    if let Some(rules) = content.outpost_rules {
        world.set_outpost_rules(Box::new(rules));
    }
    if let Some(rules) = content.conquest_rules {
        world.set_conquest_rules(Box::new(rules));
    }
    if let Some((table, rules)) = content.incidents {
        world.set_incident_rules(table, Box::new(rules), seed);
    }
    world.set_settlement_levels(content.settlement_levels);
    world.set_people_rules(content.people_rules);
    if let Some(rules) = content.road_rules {
        world.set_road_rules(rules);
    }
    world.set_storage(content.storage);
    if let Some(rules) = content.market_rules {
        world.set_market_rules(rules);
    }
    world.set_technologies(content.technologies);
    world.set_cultures(content.cultures, seed);
    for defined in content.traits {
        world.register_trait(defined);
    }
    if let Some(rules) = content.combat_rules {
        world.set_combat_rules(rules, seed);
    }
    if let Some((tiers, rules)) = content.experience {
        world.set_experience(tiers, Box::new(rules));
    }
    if let Some(rules) = content.mayor_rules {
        world.set_mayor_rules(rules, seed);
    }
    if let Some((rules, pace)) = content.raiders {
        world.set_raider_rules(rules, Box::new(pace), seed);
    }

    // where each nation was meant to grow, kept for the political map and the AI
    world.set_genesis(WorldGenesis::new(
        generated.spheres().owners().to_vec(),
        generated
            .nations()
            .iter()
            .map(|nation| Homeland::new(nation.id(), nation.capital(), nation.site_score()))
            .collect(),
    ));

    // the setup writes through the mutation gate like everything else, into changes nobody will
    // read: nothing has a version to catch up from yet
    let mut changes = TurnChanges::new();
    // the capitals the scenario names itself: no other is called the same, those founded before included
    let setups = content.nations.iter();
    let reserved: Vec<String> = setups.filter_map(|setup| setup.capital.clone()).collect();
    let mut capitals = Vec::new();
    for (index, setup) in content.nations.into_iter().enumerate() {
        let nation_name = setup.nation.name().to_string();
        let nation = world.register_nation(setup.nation);

        // the generator places the nations in this very order; one it found no room for starts
        // with nothing, like a nation on a planet with no land at all
        let Some(start) = generated.nations().get(index) else {
            continue;
        };
        debug_assert_eq!(start.id(), nation);
        let name = setup
            .capital
            .or_else(|| world.name_for_settlement(nation, start.capital(), &reserved))
            .unwrap_or_else(|| format!("{nation_name} capital"));
        let mut gate = WorldMut::new(world, &mut changes);
        let capital = gate.insert_settlement(Settlement::found(name, nation, start.capital()));
        gate.set_population(capital, setup.population);
        for &tile in start.territory() {
            if let Some(coords) = gate.world().tile_coords(tile)
                && let Some(tile) = gate.tile_mut(coords)
            {
                tile.artificial_mut().set_owner(Some(nation));
            }
        }
        capitals.push((nation, start.capital()));
    }
    for raiders in content.raider_nations {
        world.register_nation(raiders);
    }
    capitals
}

/// Found the lairs there are as a game starts, each side's for the nation it is.
fn found_lairs(world: &mut World, lairs: &[GeneratedLair]) {
    // like the capitals: nothing has a version to catch up from yet
    let mut changes = TurnChanges::new();
    for lair in lairs {
        let nations = world.nations().iter();
        let mut sides = nations.filter(|(_, nation)| *nation.definition() == lair.side);
        let side = sides.next().map(|(nation, _)| nation);
        drop(sides);
        if let Some(nation) = side
            && let Some(tile) = world.tile_coords(lair.tile)
        {
            raiders::lairs::found(
                &mut WorldMut::new(world, &mut changes),
                nation,
                tile,
                lair.level,
            );
        }
    }
}

/// Place the units each nation starts with, where the scenario has them, once every capital stands: no unit
/// starts on a rival's. What the scenario leaves to chance is drawn from `seed`, the playthrough's.
fn place_starting_units(
    world: &mut World,
    scripts: &ScriptEngine,
    capitals: &[(NationId, CubeCoords)],
    seed: GameSeed,
) -> Result<(), String> {
    let Some(scenario) = scripts.scenario() else {
        return Ok(());
    };
    for (slot, &(nation, capital)) in capitals.iter().enumerate() {
        let rng = GameRng::new(seed, RngPurpose::StartingUnits(nation));
        let roster = scenario
            .starting_units(slot, world, capital, rng)
            .map_err(|error| error.to_string())?;
        for (index, unit) in roster.iter().enumerate() {
            // the scenario only starts a nation with templates it defines
            let Some(template) = world.unit_template(&unit.template) else {
                continue;
            };
            let to_come = &roster[index + 1..];
            if let Some(site) = starting_site(world, capital, unit, template.climbs(), to_come) {
                let unit = Unit::recruit(template, nation, site);
                world.place_unit(unit);
            }
        }
    }
    Ok(())
}

/// Where a unit a nation starts with stands: where its scenario says, counted from the `capital`.
///
/// A scenario cannot know what the planet has there. On water, on a mountain it does not climb, across the
/// sea, or where something stands already, it starts on the nearest tile to it that is free and that it can
/// walk to from the capital - the closest to the capital of those as near. The tiles the units `to_come` ask
/// for are left to them. `None` when there is no room at all: a roster too long is cut short.
fn starting_site(
    world: &World,
    capital: CubeCoords,
    unit: &StartingUnit,
    climbs: bool,
    to_come: &[StartingUnit],
) -> Option<CubeCoords> {
    let shape = world.shape();
    let asked = |unit: &StartingUnit| {
        let coords = capital + unit.from_capital;
        // beyond the poles, there is no tile to bring it back to
        shape.wrap(coords).unwrap_or(coords)
    };
    let wanted = asked(unit);
    let seats = world.settlements().iter().map(|(_, seat)| seat.position());
    let taken: HashSet<CubeCoords> = to_come
        .iter()
        .map(asked)
        .filter(|&coords| coords != wanted)
        .chain(seats.filter(|&coords| coords != capital))
        .chain(world.units().iter().map(|(_, unit)| unit.position()))
        .collect();
    let is_open = |coords| {
        let ground = world.tile(coords).map(|tile| tile.natural().terrain());
        ground.is_some_and(|kind| movement::is_open_to(climbs, kind))
    };

    // everywhere it can walk to, spreading out from the capital, until where it is wanted is reached
    let mut nearest = None;
    let mut seen = HashSet::from([capital]);
    let mut frontier = VecDeque::from([capital]);
    while let Some(here) = frontier.pop_front() {
        if is_open(here) && !taken.contains(&here) {
            let index = world.tile_index(here);
            let far = (
                shape.distance(wanted, here),
                shape.distance(capital, here),
                index,
            );
            if nearest.is_none_or(|(nearest, _)| far < nearest) {
                nearest = Some((far, here));
            }
            if here == wanted {
                break;
            }
        }
        for next in shape.neighbors(here) {
            if is_open(next) && seen.insert(next) {
                frontier.push_back(next);
            }
        }
    }
    nearest.map(|(_, site)| site)
}

/// Write the generated deposits into the world, each on its tile.
///
/// A deposit's richness is its stock, except water's: water springs back, so its richness is what
/// it recharges per turn, an income on an empty stock rather than a quantity to run down. Its scale,
/// what its level is read against, is the richest its kind is generated at.
fn lay_deposits(
    world: &mut World,
    deposits: &GeneratedDeposits,
    settings: &DepositsGeneratorSettings,
) {
    for generated in deposits.deposits() {
        let Some(position) = world.tile_coords(generated.tile()) else {
            continue;
        };
        let kind = generated.kind();
        let resource = kind.resource();
        let mut held = ResourceDataStorage::new();
        if kind == DepositKind::Water {
            held.replenish(resource, 0);
            held.set_income(resource, generated.richness());
        } else {
            held.replenish(resource, generated.richness());
        }
        world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id(deposit_definition(kind)),
            position,
            held,
            settings.kind(kind).richness_max,
        ));
    }
}

/// The definition a deposit of this kind is recorded under. TODO: deposit definitions from scripts.
fn deposit_definition(kind: DepositKind) -> &'static str {
    match kind {
        DepositKind::Water => "deposit_water",
        DepositKind::Metals => "deposit_metals",
        DepositKind::Oil => "deposit_oil",
        DepositKind::Uranium => "deposit_uranium",
    }
}

/// The terrain of a tile, or `UNKNOWN_TERRAIN` while the viewer has never explored it.
fn meta_json(meta: &MetaWire) -> String {
    // a `MetaWire`'s only maps are keyed by resource names: it cannot fail to serialize
    serde_json::to_string(meta).unwrap_or_else(|_| "{}".to_string())
}

fn to_js_error(error: serde_json::Error) -> JsError {
    JsError::new(&error.to_string())
}

#[cfg(test)]
mod tests {
    use asterra_core::{
        game::{
            ai::ControllerSlot,
            journal::TurnChanges,
            projection::unit_states,
            rng::{GameRng, RngPurpose},
            session::{GameSession as CoreSession, LoggedCommand},
            state::{World, WorldMut},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
            vegetation::Vegetation,
        },
        simulation::{
            fog::TileVisibility,
            ids::{EntityIndex, NationId, SimulationID, UnitId, WithSimulationID},
            military::{Unit, UnitTemplate},
            movement,
            nations::Nation,
            raiders::lairs,
            resources::{Resource, ResourceDataStore},
            settlements::Settlement,
            strength::Recovery,
        },
    };
    use asterra_procgen::deposits::{DepositKind, DepositsGeneratorSettings};
    use asterra_scripting::{ScriptEngine, ScriptSource, StartingUnit};

    use crate::{
        default_scripts,
        wire::{MapLayoutWire, NewGameSettings},
    };

    use super::{
        GameSession, GeneratedWorld, Ground, StartingContent, UNKNOWN_TERRAIN, UNKNOWN_VEGETATION,
        starting_site,
    };

    /// A script, as the client sends it.
    fn script(name: &str, kind: &str, source: &str) -> serde_json::Value {
        serde_json::json!({ "name": name, "kind": kind, "source": source })
    }

    /// The nations that play to win, which raiders do not.
    fn contenders(world: &World) -> impl Iterator<Item = (NationId, &Nation)> {
        let nations = world.nations().iter();
        nations.filter(|(_, nation)| !nation.is_raiders())
    }

    /// Some scripts of a game's, along with the modules there are to import, as the client sends them.
    fn with_modules(scripts: impl IntoIterator<Item = serde_json::Value>) -> serde_json::Value {
        let modules = default_scripts::modules().into_iter();
        let modules = modules.map(|module| script(&module.name, "module", &module.source));
        modules.chain(scripts).collect()
    }

    /// The default scenario, as the client sends it.
    fn default_scenario() -> serde_json::Value {
        let name = default_scripts::DEFAULT_SCENARIO;
        script(name, "scenario", default_scripts::source_of(name))
    }

    /// The default scenario, but for what a nation starts with: three divisions, in its capital and beside
    /// it, however the default one is tuned.
    fn three_divisions_each() -> serde_json::Value {
        let name = default_scripts::DEFAULT_SCENARIO;
        let source = default_scripts::source_of(name);
        let (before, _) = source
            .split_once("fn starting_units(")
            .expect("the last of its functions");
        let source = format!(
            r#"{before}fn starting_units(slot, view, rng) {{
                [
                    #{{ unit: "infantry_division", at: axial(0, 0) }},
                    #{{ unit: "motorized_division", at: axial(1, 0) }},
                    #{{ unit: "light_tank_division", at: axial(1, -1) }}
                ]
            }}"#
        );
        script(name, "scenario", &source)
    }

    /// The units the default scenario starts the local player with, on flat land.
    fn default_roster() -> Vec<StartingUnit> {
        let settings: NewGameSettings =
            serde_json::from_str(&settings(serde_json::json!({}))).expect("valid settings");
        let sources = settings.scripts.into_iter().map(ScriptSource::from);
        let scripts = ScriptEngine::load(&sources.collect::<Vec<_>>()).expect("the scripts load");
        let world = drawn(&["......"; 5], [(1, 2), (4, 2)]);
        let capital = OffsetCoords::new(1, 2).into();
        let rng = GameRng::new(7, RngPurpose::StartingUnits(NationId::from_index(0)));
        let scenario = scripts.scenario().expect("a scenario");
        let roster = scenario.starting_units(0, &world, capital, rng);
        roster.expect("the scenario answers")
    }

    /// A new game's settings: a map small enough to assert over, big enough to have land and
    /// unexplored corners, the default scenario - and whatever `overrides` replaces of those.
    fn settings(overrides: serde_json::Value) -> String {
        let mut settings = serde_json::json!({
            "seed": 7,
            "columns": 24,
            "rows": 16,
            "nations": 2,
            "scripts": with_modules([default_scenario()]),
        });
        let (Some(settings_map), Some(overrides)) =
            (settings.as_object_mut(), overrides.as_object())
        else {
            panic!("settings are objects");
        };
        settings_map.extend(overrides.clone());
        settings.to_string()
    }

    fn start_game() -> GameSession {
        GameSession::new_game(&settings(serde_json::json!({}))).expect("the settings are valid")
    }

    fn resolve_turn(session: &mut GameSession) {
        assert_eq!(session.begin_turn().ok(), Some(None), "nothing in the way");
        for _ in 0..256 {
            if session.step().done() {
                return;
            }
        }
        panic!("the turn never finished");
    }

    /// The default AI, as the client sends it.
    fn default_ai() -> serde_json::Value {
        let name = default_scripts::DEFAULT_AI;
        script(name, "ai", default_scripts::source_of(name))
    }

    /// The default alerts, as the client sends them.
    fn default_alerts() -> serde_json::Value {
        let name = default_scripts::DEFAULT_ALERTS;
        script(name, "alerts", default_scripts::source_of(name))
    }

    /// A game on `seed` with the client's default scripts, played for `turns` turns by its AI
    /// nations alone: every order they gave, and where every unit ended up. The player is shown the
    /// world after each, alerts and all, which must weigh on nothing.
    fn scripted_game(seed: u32, turns: usize) -> (Vec<LoggedCommand>, String) {
        let mut session = GameSession::new_game(&settings(serde_json::json!({
            "seed": seed,
            "nations": 3,
            "scripts": with_modules([three_divisions_each(), default_ai(), default_alerts()]),
        })))
        .expect("the settings are valid");
        for _ in 0..turns {
            resolve_turn(&mut session);
            let meta = meta_of(&session.snapshot(0, false).meta());
            assert_eq!(meta["alertsLog"], serde_json::json!([]));
        }
        let world = session.inner.world();
        (
            session.inner.command_log().to_vec(),
            format!("{:?}", world.units()),
        )
    }

    /// The amounts are the planet generator's and the rates the scenario's: only here do they meet.
    #[test]
    fn test_even_the_poorest_deposit_lasts_150_turns_under_the_best_extractor() {
        let session = start_game();
        let settings = DepositsGeneratorSettings::default();
        let mut dug_up = Vec::new();
        for (_, template) in session.inner.world().building_templates() {
            let Some(resource) = template.deposit().filter(|&held| held != Resource::Water) else {
                continue;
            };
            let kind = DepositKind::ALL
                .into_iter()
                .find(|kind| kind.resource() == resource)
                .expect("a deposit of what it extracts");
            let best = template
                .levels()
                .iter()
                .map(|level| level.production[&resource])
                .max()
                .expect("a level");
            let poorest = settings.kind(kind).richness_min;
            assert!(
                poorest >= 150 * best,
                "{resource:?}: {poorest}, {best} a turn"
            );
            dug_up.push(kind);
        }
        dug_up.sort();
        assert_eq!(
            dug_up,
            [DepositKind::Metals, DepositKind::Oil, DepositKind::Uranium]
        );
    }

    /// `seed + scripts + command log` must replay a game exactly: the scripts draw their numbers
    /// from their nation's own stream, read no clock, and iterate nothing in an unstable order.
    ///
    /// Also run in WASM, by `wasm-pack test --node wasm_bridge`: the client only ever runs there.
    #[cfg_attr(not(target_arch = "wasm32"), test)]
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
    fn test_a_scripted_game_replays_from_its_seed_and_its_scripts() {
        let (orders, units) = scripted_game(7, 5);
        // two scripted nations of three units each, five turns: enough for a divergence to show
        assert!(orders.len() >= 20, "only {} orders", orders.len());

        let (replayed_orders, replayed_units) = scripted_game(7, 5);
        assert_eq!(
            replayed_orders, orders,
            "same seed, same scripts: same orders"
        );
        assert_eq!(replayed_units, units, "and the same world after them");

        let (other_orders, _) = scripted_game(8, 5);
        assert_ne!(other_orders, orders, "another seed is another game");
    }

    fn meta_of(json: &str) -> serde_json::Value {
        serde_json::from_str(json).expect("the metadata is JSON")
    }

    #[test]
    fn test_every_projection_carries_the_viewers_alerts() {
        let source = r#"
            fn alerts(view, alerts) {
                let home = view.settlements[0];
                alerts.raise(#{
                    id: "home", level: "notice", icon: "settlement", title: "Home",
                    figure: `turn ${view.turn}`,
                    rows: [
                        #{ settlement: home.id, value: home.people, of: home.housing },
                        #{ label: "Electricity", note: "next turn", change: -view.power.balance }
                    ],
                    opens: [#{ panel: "electricity" }, #{ settlement: home.id, page: "people" }]
                });
                throw "and then it failed";
            }
        "#;
        let mut session = GameSession::new_game(&settings(serde_json::json!({
            "scripts": with_modules([
                default_scenario(),
                script("probe", "alerts", source),
            ]),
        })))
        .expect("the settings are valid");
        let home = session
            .inner
            .world()
            .settlements()
            .iter()
            .find(|(_, settlement)| settlement.owner() == NationId::from_index(0))
            .map(|(id, _)| id.raw())
            .expect("the player's capital");

        let meta = meta_of(&session.snapshot(0, false).meta());
        assert_eq!(
            meta["alerts"],
            serde_json::json!([{
                "id": "probe/home",
                "level": "notice",
                "icon": "settlement",
                "title": "Home",
                "figure": "turn 1",
                "text": null,
                "rows": [
                    {
                        "subject": { "type": "settlement", "settlement": home },
                        "note": null,
                        "figure": { "type": "amount", "value": 800, "of": 1500 },
                    },
                    {
                        "subject": { "type": "text", "text": "Electricity" },
                        "note": "next turn",
                        "figure": { "type": "change", "change": -3 },
                    },
                ],
                "opens": [
                    { "type": "panel", "panel": "electricity" },
                    { "type": "settlement", "settlement": home, "page": "people" },
                ],
            }])
        );
        let log = meta["alertsLog"].as_array().expect("a list");
        assert_eq!(log.len(), 1);
        assert!(log[0].as_str().unwrap().contains("and then it failed"));

        // a rival is told of its own home, not of the player's
        let rival = meta_of(&session.snapshot(1, false).meta());
        assert_ne!(
            rival["alerts"][0]["opens"][1]["settlement"],
            serde_json::json!(home)
        );

        let since = session.version();
        resolve_turn(&mut session);
        let mut projection = session.project(0, since, false);
        let meta = projection.take_delta().map_or_else(
            || projection.take_full().expect("one or the other").meta(),
            |delta| delta.meta(),
        );
        assert_eq!(meta_of(&meta)["alerts"][0]["figure"], "turn 2");
    }

    #[test]
    fn test_a_game_sent_no_scenario_is_refused() {
        use asterra_scripting::ScriptEngine;

        let error = super::StartingContent::from_scripts(&ScriptEngine::load(&[]).unwrap(), 2)
            .err()
            .expect("no scenario, no game");
        assert!(error.contains("scenario"), "{error}");
    }

    #[test]
    fn test_raiders_and_their_lairs_come_after_the_nations() {
        use asterra_core::{
            game::{
                events::GameEvent,
                turn::{StepBudget, TurnProgress},
            },
            simulation::ids::{EntityIndex, NationId},
        };

        let plan = r#"fn plan(view, orders, rng) {
            if view.turn == 1 { print(`${view.side}: ${view.lairs.len()} lairs`); }
        }"#;
        let with = |scenario: serde_json::Value| {
            let raiders = script("ai/raiders/plan", "raiders", plan);
            let settings = settings(serde_json::json!({
                "layout": "duel",
                "columns": 46,
                "rows": 32,
                "scripts": with_modules([scenario, raiders]),
            }));
            GameSession::new_game(&settings).expect("the settings are valid")
        };
        let raided = with(default_scenario());
        let world = raided.inner.world();
        let nations = world.nations().iter();
        let raiders: Vec<bool> = nations.map(|(_, nation)| nation.is_raiders()).collect();
        assert_eq!(raiders, [false, false, true, true]);
        let buildings = world.buildings().iter();
        let camps = buildings.filter(|(_, building)| building.as_lair().is_some());
        let camps: Vec<_> = camps.collect();
        assert_eq!(camps.len(), 5, "two by each nation, and one between them");
        // on each, someone no scout gets past
        for &(id, camp) in &camps {
            let mut raiders = lairs::raiders_of(world, id);
            let on_it = raiders.find(|(_, unit)| unit.position() == camp.position());
            let guard = on_it.map(|(_, unit)| unit.template().name().to_string());
            let guard = guard.expect("someone guards it from the start");
            assert!(["bandit_gun_trucks", "alien_brute"].contains(&&guard[..]));
        }

        // the rest of the map is as it is without them
        let without = default_scripts::scenario_without_raiders();
        let without = with(script(&without.name, "scenario", &without.source));
        let spared = without.inner.world();
        assert_eq!(spared.nations().iter().count(), 2);
        assert_eq!(
            spared.deposits().iter().count(),
            world.deposits().iter().count()
        );
        for index in 0..2 {
            let capital = |world: &World| {
                let nation = world.nations().get(NationId::from_index(index))?;
                let capital = world.settlements().get(nation.capital()?)?;
                Some((capital.position(), capital.name().to_string()))
            };
            assert_eq!(capital(spared), capital(world));
        }

        let mut raided = raided;
        let mut said = Vec::new();
        raided.inner.begin_turn().unwrap();
        while !matches!(
            raided.inner.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        for event in raided.inner.drain_events() {
            if let GameEvent::ControllerLog { message, .. } = event {
                said.push(message);
            }
        }
        said.sort();
        assert_eq!(said, ["aliens: 3 lairs", "bandits: 2 lairs"]);

        // on its map, the player has those it knows of: none yet, unless it asks for all of it
        let lairs = |whole_map| {
            let meta = raided.snapshot(0, whole_map).meta();
            let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
            assert_eq!(meta["nations"][2]["raiders"], "bandits");
            assert_eq!(meta["nations"][0]["raids"], serde_json::json!([]));
            meta["lairs"].as_array().unwrap().clone()
        };
        assert!(lairs(false).is_empty());
        let lairs = lairs(true);
        assert_eq!(lairs.len(), 5);
        let camps = lairs.iter().filter(|lair| lair["sends"] == 3);
        let mut camps = camps.filter(|lair| lair["seen"]["keeps"] == 300);
        let camp = camps.next().expect("a camp of the first level");
        assert_eq!(camp["seen"]["risesIn"], 34);
        let found = |index: usize| &camp["finds"][index];
        assert_eq!(
            [&found(0)["resource"], &found(0)["amount"]],
            [&serde_json::json!("credits"), &serde_json::json!(200)]
        );
        assert_eq!(found(1)["resource"], "metals");
    }

    #[test]
    fn test_a_game_sent_an_ai_script_has_its_nations_played_by_it() {
        use asterra_core::{
            game::commands::GameCommand,
            simulation::ids::{EntityIndex, NationId},
        };

        let settings = settings(serde_json::json!({
            "scripts": with_modules([default_scenario(), default_ai()]),
        }));
        let mut session = GameSession::new_game(&settings).expect("the settings are valid");
        let ai = NationId::from_index(1);
        assert_eq!(
            session.inner.controller(ai).map(|slot| slot.name()),
            Some(default_scripts::DEFAULT_AI)
        );

        resolve_turn(&mut session);

        let moves = session
            .inner
            .command_log()
            .iter()
            .filter(|logged| logged.nation == ai)
            .filter(|logged| matches!(logged.command, GameCommand::MoveUnit { .. }))
            .count();
        assert!(moves > 0, "the scripted nation never moved");
        let events = session.drain_events().expect("events");
        assert!(!events.contains(r#""type":"commandRejected""#), "{events}");
    }

    #[test]
    fn test_a_new_game_remembers_its_genesis_and_shows_the_viewer_their_sphere() {
        let session = start_game();
        let world = session.inner.world();
        let genesis = world.genesis();
        assert_eq!(genesis.tiles_count(), world.tiles_count());
        assert_eq!(genesis.homelands().len(), 2);
        for (id, nation) in contenders(world) {
            let homeland = genesis.homeland(id).expect("a homeland");
            let capital = world
                .settlements()
                .get(nation.capital().expect("a capital"))
                .expect("the capital exists");
            assert_eq!(homeland.capital(), capital.position());
        }

        let snapshot = session.snapshot(0, false);
        let sphere = snapshot.tile_sphere();
        assert_eq!(sphere.len(), world.tiles_count());
        let own = sphere.iter().filter(|&&nation| nation == 0).count();
        assert!(own > 0, "the viewer's own sphere is shown");
        // nothing of the rival's sphere on a tile never explored
        for (index, &nation) in sphere.iter().enumerate() {
            if nation == 1 {
                assert_ne!(
                    snapshot.visibility()[index],
                    TileVisibility::Unexplored as u8,
                    "tile {index}"
                );
            }
        }
    }

    #[test]
    fn test_a_new_game_takes_an_ocean_coverage() {
        let session = GameSession::new_game(&settings(serde_json::json!({"oceanCoverage": 0.5})))
            .expect("the settings are valid");
        let world = session.inner.world();
        let land = world
            .shape()
            .coords()
            .filter(|&coords| world.tile(coords).unwrap().elevation() >= 0)
            .count();
        assert!(
            (land as f64 / world.tiles_count() as f64 - 0.5).abs() < 0.02,
            "{land} land tiles"
        );
    }

    #[test]
    fn test_a_new_game_starts_each_nation_with_a_capital_on_its_own_land() {
        let session = start_game();
        let world = session.inner.world();
        assert_eq!(contenders(world).count(), 2);
        assert_eq!(world.settlements().len(), 2, "one capital each");
        for (id, nation) in contenders(world) {
            let capital = nation.capital().expect("a capital");
            let settlement = world
                .settlements()
                .get(capital)
                .expect("the capital exists");
            assert_eq!(settlement.owner(), id);
            let tile = world.tile(settlement.position()).expect("on the map");
            assert_eq!(tile.artificial().settlement(), Some(capital));
            assert_eq!(tile.artificial().owner(), Some(id));
            // the whole roster, none sharing a tile, all on land
            let positions: Vec<_> = world
                .units()
                .iter()
                .filter(|(_, unit)| unit.owner() == id)
                .map(|(_, unit)| unit.position())
                .collect();
            assert_eq!(positions.len(), default_roster().len());
            for (index, position) in positions.iter().enumerate() {
                assert!(!positions[..index].contains(position), "one unit per tile");
                let tile = world.tile(*position).expect("on the map");
                assert!(!tile.natural().terrain().is_water(), "a division on land");
            }
        }
        // the territory around the capitals is owned, the open sea is not
        let owned = world
            .shape()
            .coords()
            .filter(|&coords| world.tile(coords).unwrap().artificial().owner().is_some())
            .count();
        assert!(owned > 2, "{owned} owned tiles");
        assert!(owned < world.tiles_count() / 2, "{owned} owned tiles");
    }

    /// A world drawn with a character a tile - `.` flat, `~` water, `^` mountains - with capitals of two
    /// nations: the first's, which the tests start units from, and its rival's.
    fn drawn(rows: &[&str], capitals: [(i16, i16); 2]) -> World {
        let shape = RectangularHexMapShape::new(rows[0].len() as i16, rows.len() as i16);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let kinds = rows.iter().flat_map(|row| row.chars());
        let kinds = kinds.map(|drawn| match drawn {
            '~' => TerrainKind::ShallowWater,
            '^' => TerrainKind::Mountains,
            _ => TerrainKind::Flat,
        });
        world.paint_terrain(&kinds.collect::<Vec<_>>());
        for (index, (col, row)) in capitals.into_iter().enumerate() {
            let id = SimulationID::new_abstract_id(&format!("nation_{index}"));
            let nation = world.register_nation(Nation::new(id, format!("Nation {index}")));
            let seat = Settlement::found(
                format!("Capital {index}"),
                nation,
                OffsetCoords::new(col, row).into(),
            );
            WorldMut::new(&mut world, &mut TurnChanges::new()).insert_settlement(seat);
        }
        world
    }

    #[test]
    fn test_a_unit_starts_where_it_is_asked_or_as_near_as_it_can_walk_to() {
        let at = |(col, row)| CubeCoords::from(OffsetCoords::new(col, row));
        let capital = (3, 2);
        let asking = |site| StartingUnit {
            template: SimulationID::new_abstract_id("scout"),
            from_capital: at(site) - at(capital),
        };
        let mut world = drawn(
            &[
                "......~..~",
                "......~..~",
                ".....^~..~",
                "......~..~",
                "......~..~",
            ],
            [capital, (1, 2)],
        );
        let site = |world: &World, asked, climbs, to_come: &[(i16, i16)]| {
            let to_come: Vec<_> = to_come.iter().map(|&site| asking(site)).collect();
            starting_site(world, at(capital), &asking(asked), climbs, &to_come)
                .map(OffsetCoords::from)
                .map(|site| (site.col(), site.row()))
        };
        for (asked, climbs, to_come, expected, why) in [
            (capital, false, &[][..], capital, "on its capital"),
            ((1, 4), false, &[], (1, 4), "anywhere it can walk to"),
            (
                (5, 2),
                true,
                &[],
                (5, 2),
                "on a mountain, for one that climbs",
            ),
            (
                (5, 2),
                false,
                &[],
                (4, 2),
                "beside it for any other, on the capital's side",
            ),
            (
                (5, 2),
                false,
                &[(4, 2)],
                (4, 1),
                "a tile asked for later is left",
            ),
            (
                (4, 2),
                false,
                &[(4, 2)],
                (4, 2),
                "but for whoever asks first",
            ),
            (
                (8, 2),
                false,
                &[],
                (0, 2),
                "never across water, the map being round",
            ),
            ((3, -3), false, &[], (2, 0), "nor beyond the pole"),
            ((1, 2), false, &[], (2, 2), "nor in a rival's capital"),
        ] {
            assert_eq!(
                site(&world, asked, climbs, to_come),
                Some(expected),
                "{why}"
            );
        }

        let template = UnitTemplate::new(
            SimulationID::new_abstract_id("scout"),
            "scout".to_string(),
            2,
            2,
            3,
            Recovery::All,
        );
        let owner = world.nations().iter().next().unwrap().0;
        world.place_unit(Unit::recruit(&template, owner, at(capital)));
        assert_eq!(
            site(&world, capital, false, &[]),
            Some((2, 1)),
            "one unit a tile: the next stands beside it"
        );

        let mut islet = drawn(&["~~~~~~", "~~~.~~", "~.~~~~"], [(3, 1), (1, 2)]);
        let from = at((3, 1));
        assert_eq!(
            starting_site(&islet, from, &asking((5, 2)), false, &[]),
            Some(from)
        );
        islet.place_unit(Unit::recruit(&template, owner, from));
        assert_eq!(
            starting_site(&islet, from, &asking((5, 2)), false, &[]),
            None,
            "no room left"
        );
    }

    #[test]
    fn test_a_new_game_places_its_units_from_each_capital() {
        let source = r#"
            scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
            fn nation(slot) { #{ definition: `nation_${slot}`, name: `Nation ${slot}` } }
            fn starting_units(slot, view, rng) {
                [
                    #{ unit: "scout", at: axial(0, 0) },
                    #{ unit: "scout", at: axial(2, -1) },
                    #{ unit: "scout", at: axial(-3 - slot, 2) }
                ]
            }
        "#;
        let (mut there, mut moved) = (0, 0);
        for seed in 0..12 {
            let session = GameSession::new_game(&settings(serde_json::json!({
                "seed": seed,
                "scripts": [script("scouts", "scenario", source)],
            })))
            .expect("the settings are valid");
            let world = session.inner.world();
            let shape = world.shape();
            let is_open = |coords| {
                let ground = world.tile(coords).map(|tile| tile.natural().terrain());
                ground.is_some_and(|kind| movement::is_open_to(false, kind))
            };
            for (slot, (id, _)) in world.nations().iter().enumerate() {
                let mut seats = world.settlements().iter();
                let own = seats.find(|(_, seat)| seat.owner() == id);
                let seat = own.expect("a capital").1.position();
                let units = world.units().iter().filter(|(_, unit)| unit.owner() == id);
                let units: Vec<_> = units.map(|(_, unit)| unit.position()).collect();
                assert_eq!(units.len(), 3, "seed {seed}: room for all");
                // the ground it can walk to, found the slow way
                let mut land = std::collections::HashSet::from([seat]);
                loop {
                    let around = land.iter().flat_map(|&tile| shape.neighbors(tile));
                    let more: Vec<_> = around.filter(|&tile| is_open(tile)).collect();
                    let before = land.len();
                    land.extend(more);
                    if land.len() == before {
                        break;
                    }
                }
                for (unit, (q, r)) in
                    units
                        .into_iter()
                        .zip([(0, 0), (2, -1), (-3 - slot as i16, 2)])
                {
                    assert!(land.contains(&unit), "seed {seed}: {unit:?}");
                    let wanted = seat + CubeCoords::from_axial_coords(q, r);
                    let wanted = shape.wrap(wanted).filter(|tile| land.contains(tile));
                    match wanted {
                        Some(wanted) => assert_eq!(unit, wanted, "seed {seed}, slot {slot}"),
                        None => moved += 1,
                    }
                    there += u32::from(wanted.is_some());
                }
            }
        }
        assert!(
            there > 0 && moved > 0,
            "or it checked nothing: {there}, {moved}"
        );
        println!("PLACED {there} exact, {moved} moved");
    }

    #[test]
    fn test_an_ai_script_imports_the_same_module_as_the_scenario() {
        let source = r#"
            import "common/map" as map;
            fn plan(view, orders, rng) {
                for unit in view.units {
                    let next = map::random_neighbor(view, unit.tile, rng, |tile| {
                        view.entry_cost(tile) != () && view.terrain(tile) != "mountains"
                    });
                    if next != () {
                        orders.move_unit(unit.id, [next]);
                    }
                }
            }
        "#;
        let mut session = GameSession::new_game(&settings(serde_json::json!({
            "scripts": with_modules([
                default_scenario(),
                script("strolling", "ai", source),
            ]),
        })))
        .expect("the settings are valid");
        let places = |session: &GameSession| -> Vec<_> {
            let units = session.inner.world().units().iter();
            let rivals = units.filter(|(_, unit)| unit.owner() == NationId::from_index(1));
            rivals.map(|(_, unit)| unit.position()).collect()
        };
        let before = places(&session);
        resolve_turn(&mut session);
        let after = places(&session);
        assert!(!before.is_empty() && before.len() == after.len());
        let shape = session.inner.world().shape();
        for (from, to) in before.into_iter().zip(after) {
            assert_eq!(shape.distance(from, to), 1, "one step each");
        }
    }

    #[test]
    fn test_no_division_starts_on_a_mountain_next_to_its_capital() {
        let mut beside_mountains = 0;
        for seed in 0..12 {
            let session = GameSession::new_game(&settings(serde_json::json!({ "seed": seed })))
                .expect("the settings are valid");
            let world = session.inner.world();
            let kind = |coords| world.tile(coords).unwrap().natural().terrain();
            for (_, seat) in world.settlements().iter() {
                let shape = world.shape();
                let mut around = shape.neighbors(seat.position());
                let peak = around.any(|coords| kind(coords) == TerrainKind::Mountains);
                beside_mountains += u32::from(peak);
            }
            for (_, unit) in world.units().iter() {
                let kind = kind(unit.position());
                assert!(movement::is_open_to(false, kind), "seed {seed}: {kind:?}");
            }
            let nations = world.units().iter().filter(|(_, it)| it.home().is_none());
            let both = 2 * default_roster().len();
            assert_eq!(nations.count(), both, "seed {seed}: room for all");
        }
        assert!(beside_mountains > 0, "or it checked nothing");
    }

    #[test]
    fn test_a_new_games_meta_carries_the_scenarios_building_templates() {
        let snapshot = start_game().snapshot(0, false);
        let meta: serde_json::Value = serde_json::from_str(&snapshot.meta()).unwrap();
        let templates = meta["buildingTemplates"].as_array().expect("in the meta");
        let mine = templates
            .iter()
            .find(|template| template["type"] == "mine")
            .expect("the default scenario's mine");

        assert_eq!(mine["id"], "mine", "what a construct order names it by");
        assert_eq!(mine["deposit"], "metals");
        let levels = mine["levels"].as_array().unwrap();
        assert_eq!(levels.len(), 3);
        for (index, level) in levels.iter().enumerate() {
            assert_eq!(level["sprite"], format!("mine_{}", index + 1));
            assert!(level["turns"].as_u64().is_some_and(|turns| turns >= 1));
            // resources by the names the client knows them by, as objects
            for figures in ["cost", "maintenance", "production"] {
                let figures = level[figures].as_object().expect("an object");
                assert!(figures.values().all(serde_json::Value::is_u64));
            }
            assert!(
                level["production"]["metals"]
                    .as_u64()
                    .is_some_and(|metals| metals > 0)
            );
        }
        let solar = templates
            .iter()
            .find(|template| template["type"] == "solar_plant")
            .unwrap();
        assert!(solar["deposit"].is_null(), "it extracts nothing");
    }

    #[test]
    fn test_a_new_game_prices_districts_by_its_scenario() {
        use asterra_core::simulation::{
            districts::DistrictTerms,
            ids::{EntityIndex, NationId},
            resources::Resource,
        };

        let session = start_game();
        let world = session.inner.world();
        let capital = world
            .nations()
            .get(NationId::from_index(0))
            .and_then(|nation| nation.capital())
            .expect("the player starts with a capital");
        assert_eq!(
            world.district_terms(capital),
            Ok(DistrictTerms {
                cost: [(Resource::Credits, 100), (Resource::Metals, 40)].into(),
                turns: 2,
            }),
            "the default scenario's first district"
        );

        // on the land next to it, all of it free yet
        let seat = world.settlements().get(capital).unwrap().position();
        let mut next_to_it: Vec<u32> = world
            .shape()
            .neighbors(seat)
            .filter(|&coords| !world.tile(coords).unwrap().natural().terrain().is_water())
            .filter_map(|coords| world.tile_index(coords))
            .collect();
        next_to_it.sort();

        // and the viewer is told of it, but nothing of what its rival's would ask
        let meta: serde_json::Value =
            serde_json::from_str(&session.snapshot(0, false).meta()).unwrap();
        assert_eq!(
            meta["nations"][0]["districtOffers"],
            serde_json::json!([{
                "settlement": capital.index(),
                "terms": { "cost": { "credits": 100, "metals": 40 }, "turns": 2 },
                "housing": 500,
                "refusal": null,
                "sites": next_to_it,
                "rings": 1,
            }])
        );
        assert_eq!(meta["nations"][1]["districtOffers"], serde_json::json!([]));
    }

    /// The offsets of a land tile out of the ring next to a nation's capital, and its row-major index: in
    /// supply from the start, and in sight of the units that land there.
    fn beyond_the_capital(session: &GameSession, viewer: u16) -> (serde_json::Value, u32) {
        use asterra_core::{hex_map::coordinates::OffsetCoords, simulation::outposts};

        let nation = NationId::from_index(viewer as usize);
        let world = session.inner.world();
        let capital = world.nations().get(nation).unwrap().capital().unwrap();
        let seat = world.settlements().get(capital).unwrap().position();
        let site = world
            .tiles_within(seat, 5)
            .into_iter()
            .filter_map(|index| world.tile_coords(index))
            .find(|&coords| outposts::site_refusal(world, nation, coords).is_none())
            .expect("some free land beyond the capital's own");
        assert!(world.shape().distance(seat, site) >= 2);
        let offset = OffsetCoords::from(site);
        (
            serde_json::json!({ "col": offset.col(), "row": offset.row() }),
            world.tile_index(site).unwrap(),
        )
    }

    #[test]
    fn test_the_client_builds_an_outpost_and_is_told_what_the_next_one_costs() {
        let mut session = start_game();
        let outposts = |session: &GameSession, viewer: u16| -> Vec<serde_json::Value> {
            let meta: serde_json::Value =
                serde_json::from_str(&session.snapshot(viewer, false).meta()).unwrap();
            let nations = meta["nations"].as_array().unwrap();
            nations
                .iter()
                .filter(|nation| nation["raiders"].is_null())
                .map(|nation| {
                    let mut shown = nation["outposts"].clone();
                    if let Some(shown) = shown.as_object_mut() {
                        let figures = shown
                            .remove("buildingFigures")
                            .expect("each comes to something");
                        assert_eq!(figures["fort"][0]["outpost"]["stopsRivals"], true);
                    }
                    shown
                })
                .collect()
        };
        assert_eq!(
            outposts(&session, 0),
            [
                serde_json::json!({
                    "surcharge": { "credits": 0, "metals": 0 }, "refusal": null,
                    "buildings": [], "hosts": {}, "cutOff": [],
                }),
                serde_json::Value::Null,
            ]
        );

        let (tile, index) = beyond_the_capital(&session, 0);
        order(
            &mut session,
            serde_json::json!({ "type": "buildOutpost", "template": "fort", "tile": tile }),
        );
        let snapshot = session.snapshot(0, false);
        assert!(snapshot.building_tiles().contains(&index));
        let own = outposts(&session, 0).swap_remove(0);
        assert_eq!(
            own["surcharge"],
            serde_json::json!({ "credits": 25, "metals": 10 })
        );
        assert_eq!(own["buildings"].as_array().unwrap().len(), 1);
        // and its rival is told nothing of it
        let shown = outposts(&session, 1);
        assert!(shown[0].is_null());
        assert_eq!(shown[1]["buildings"], serde_json::json!([]));

        // the same tile again is a refusal, not an error
        let again = serde_json::json!({ "type": "buildOutpost", "template": "fort", "tile": tile });
        let refusal = session.submit(&again.to_string()).ok().flatten();
        assert!(refusal.is_some_and(|refusal| refusal.contains("illegalPlacement")));
    }

    #[test]
    fn test_the_client_asks_the_way_of_a_road_and_lays_what_it_was_shown() {
        use asterra_core::hex_map::coordinates::OffsetCoords;

        let mut session = start_game();
        let roads = |session: &GameSession, viewer: u16, of: usize| -> serde_json::Value {
            meta_of(&session.snapshot(viewer, false).meta())["nations"][of]["roads"].clone()
        };
        assert_eq!(
            roads(&session, 0, 0),
            serde_json::json!({
                "cost": { "credits": 20, "metals": 10 }, "rough": 2, "tilesPerTurn": 1, "works": [],
            })
        );

        let route = |session: &GameSession, stops: Vec<u32>| -> serde_json::Value {
            let answer = session.road_route(0, stops).ok().flatten();
            serde_json::from_str(&answer.expect("the scenario has roads")).unwrap()
        };
        let ground = session.road_ground(0);
        let snapshot = session.snapshot(0, false);
        let seat = snapshot
            .settlement_owners()
            .iter()
            .position(|&owner| owner == 0)
            .map(|index| snapshot.settlement_tiles()[index])
            .unwrap();
        assert_eq!(ground.len(), snapshot.terrain().len());
        assert_eq!(ground[seat as usize], 1, "a road starts from its capital");
        for (index, &terrain) in snapshot.terrain().iter().enumerate() {
            let hidden = terrain == UNKNOWN_TERRAIN;
            assert_eq!(hidden, ground[index] == 5, "tile {index}");
            if hidden {
                let refused = route(&session, vec![seat, index as u32]);
                assert_eq!(refused["kind"], "refused");
                assert_eq!(refused["tile"], index);
                assert_eq!(refused["reason"], "a road cannot go over unexplored ground");
            }
        }

        let plan = (0..ground.len() as u32)
            .filter(|&tile| ground[tile as usize] == 0)
            .map(|tile| route(&session, vec![seat, tile]))
            .find(|route| route["kind"] == "plan" && route["tiles"] == 2)
            .expect("open ground two tiles away");
        assert_eq!(plan["turns"], 2);
        assert_eq!(plan["walkAfter"], 2, "in halves");
        let steps = plan["path"].as_array().unwrap();
        assert_eq!(steps[0], seat);
        let path: Vec<serde_json::Value> = steps
            .iter()
            .map(|step| {
                let tile = step.as_u64().unwrap() as u32;
                let offset = OffsetCoords::from(session.inner.world().tile_coords(tile).unwrap());
                serde_json::json!({ "col": offset.col(), "row": offset.row() })
            })
            .collect();
        order(
            &mut session,
            serde_json::json!({ "type": "layRoad", "path": path }),
        );
        assert_eq!(
            roads(&session, 0, 0)["works"],
            serde_json::json!([{
                "path": plan["path"], "front": steps[1], "turnsLeft": 2, "turnsTotal": 2,
            }])
        );
        assert!(roads(&session, 1, 0).is_null() && roads(&session, 0, 1).is_null());

        resolve_turn(&mut session);
        let laid = session.snapshot(0, false).tile_roads();
        assert_ne!(laid[steps[1].as_u64().unwrap() as usize], 0);
        assert_eq!(laid[steps[2].as_u64().unwrap() as usize], 0);
    }

    /// The cases are the client's too, which works a deal out as it is made up: see `state/market.test.ts`.
    #[test]
    fn test_a_trade_comes_to_what_the_client_makes_it() {
        use asterra_core::simulation::{
            market::{Good, Lots, MarketRules, Prices, Rate},
            resources::ResourceQuantity,
        };

        let shared: serde_json::Value =
            serde_json::from_str(include_str!("../tests/market_quotes.json")).unwrap();
        let figure = |of: &serde_json::Value, key: &str| -> ResourceQuantity {
            of[key].as_u64().unwrap().try_into().unwrap()
        };
        let market = &shared["market"];
        let goods = market["goods"].as_array().unwrap().iter().map(|good| {
            let resource = Resource::named(good["resource"].as_str().unwrap()).unwrap();
            let [lot, buy, sell] = ["lot", "buy", "sell"].map(|key| figure(good, key));
            (resource, Good { lot, buy, sell })
        });
        let rate = |key| Rate::from_thousandths(figure(market, key) as u16);
        let rules = MarketRules {
            goods: goods.collect(),
            step: rate("step"),
            recovery: 5,
            lowest: rate("lowest"),
            highest: rate("highest"),
        };
        assert_eq!(
            Some(&rules),
            start_game().inner.world().market_rules(),
            "the default scenario's"
        );

        let by_resource = |figures: &serde_json::Value| -> Lots {
            let figures = figures.as_object().unwrap().iter();
            figures
                .map(|(name, figure)| (Resource::named(name).unwrap(), figure.as_i64().unwrap()))
                .collect()
        };
        for case in shared["cases"].as_array().unwrap() {
            let rates = by_resource(&case["rates"]).into_iter();
            let rates = rates.map(|(good, rate)| (good, Rate::from_thousandths(rate as u16)));
            let quote = rules
                .quote(&Prices::at(rates), &by_resource(&case["lots"]))
                .unwrap();
            assert_eq!(quote.cost, case["cost"].as_i64().unwrap(), "{case}");
            let after = quote.rates.into_iter();
            let after = after.map(|(good, rate)| (good, i64::from(rate.thousandths())));
            assert_eq!(
                after.collect::<Lots>(),
                by_resource(&case["after"]),
                "{case}"
            );
        }
    }

    #[test]
    fn test_a_viewer_trades_at_its_own_market_and_is_shown_no_other() {
        let mut session = start_game();
        let market = |session: &GameSession, viewer: u16, of: usize| -> serde_json::Value {
            meta_of(&session.snapshot(viewer, false).meta())["nations"][of]["market"].clone()
        };
        let shown = market(&session, 0, 0);
        let bounds = ["step", "lowest", "highest"].map(|key| shown[key].as_u64());
        assert_eq!(bounds, [Some(20), Some(200), Some(3000)]);
        assert_eq!(
            shown["goods"][1],
            serde_json::json!({
                "resource": "oil", "lot": 5, "buy": 40, "sell": 10, "rate": 1000, "past": [], "room": 100,
            })
        );
        assert!(market(&session, 1, 0).is_null() && market(&session, 0, 1).is_null());

        let trade = |lots: serde_json::Value| serde_json::json!({ "type": "trade", "lots": lots });
        order(&mut session, trade(serde_json::json!({ "oil": 4 })));
        let oil = market(&session, 0, 0)["goods"][1].clone();
        assert_eq!((&oil["rate"], &oil["room"]), (&1080.into(), &80.into()));
        resolve_turn(&mut session);
        let oil = market(&session, 0, 0)["goods"][1].clone();
        assert_eq!(oil["rate"], 1076);
        assert_eq!(oil["past"], serde_json::json!([1080]));

        let too_much = trade(serde_json::json!({ "oil": 40 })).to_string();
        let refusal = session.submit(&too_much).ok().flatten().expect("refused");
        let refusal: serde_json::Value = serde_json::from_str(&refusal).unwrap();
        assert_eq!(refusal["kind"], "tradeRefused");
    }

    /// A game with a lab and two technologies, on 800 people a capital.
    fn start_learned_game() -> GameSession {
        let source = r#"
            scenario.define_population(#{ per_research: 1000 });
            scenario.define_building_template(#{ id: "lab", levels: [
                #{ turns: 1, production: #{ research: 5 } },
                #{ turns: 1, production: #{ research: 10 } }
            ] });
            scenario.define_outpost_template(#{ id: "post", levels: [#{ turns: 1, sight: 1, supply: 2 }] });
            scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 1,
                effects: #{ sight: 1, production: #{ research: percent(10) } }
            });
            scenario.define_technology(#{
                id: "review", name: "Peer review", tier: 2, cost: 20, needs: ["drill"],
                unlocks: #{ buildings: #{ lab: 2 } }
            });
            fn district(settlement) { #{ turns: 1 } }
            fn nation(slot) {
                #{ definition: `nation_${slot}`, name: `Nation ${slot}`, population: 800 }
            }
            fn starting_units(slot, view, rng) { [] }
        "#;
        let rival = r#"
            fn plan(view, orders, rng) {
                if view.turn == 1 { orders.research(view.research_route("review")); }
            }
        "#;
        GameSession::new_game(&settings(serde_json::json!({
            "scripts": [script("learned", "scenario", source), script("rival", "ai", rival)],
        })))
        .expect("the settings are valid")
    }

    #[test]
    fn test_a_viewer_is_shown_its_own_research_and_no_other() {
        let mut session = start_learned_game();
        let shown = |session: &GameSession, viewer: u16| -> serde_json::Value {
            meta_of(&session.snapshot(viewer, false).meta())
        };
        let meta = shown(&session, 0);
        assert_eq!(
            meta["technologies"],
            serde_json::json!([
                {
                    "id": "drill", "name": "Drill", "tier": 1, "needs": [], "cost": 1, "unlocks": [],
                    "effects": [
                        { "figure": "production", "of": "research", "percent": 10, "units": 0 },
                        { "figure": "sight", "of": null, "percent": 0, "units": 1 }
                    ]
                },
                {
                    "id": "review", "name": "Peer review", "tier": 2, "needs": ["drill"], "cost": 20,
                    "unlocks": [{ "type": "building", "template": "lab", "level": 2 }], "effects": []
                }
            ])
        );
        let research =
            |meta: &serde_json::Value, of: usize| meta["nations"][of]["research"].clone();
        assert_eq!(
            research(&meta, 0),
            serde_json::json!({ "points": 0.8, "known": [], "progress": {}, "queue": [], "lost": 0.0 })
        );
        let people = &meta["settlements"][0]["holdings"]["people"];
        assert_eq!(people["changes"]["research"], 0.8);
        let sight = |meta: &serde_json::Value| {
            let figures = &meta["nations"][0]["outposts"]["buildingFigures"]["post"][0];
            figures["outpost"]["sight"].clone()
        };
        assert_eq!(sight(&meta), 1);

        // what a rival learns is not told: neither what it knows, nor that it did
        let queue = serde_json::json!({ "type": "research", "queue": ["drill", "review"] });
        order(&mut session, queue);
        for _ in 0..2 {
            resolve_turn(&mut session);
        }
        let events = session.drain_events().expect("they are written");
        let told = events.matches("technologyDiscovered").count();
        assert_eq!(told, 1, "its own alone: {events}");
        for viewer in 0..2 {
            let meta = shown(&session, viewer);
            let (own, other) = (usize::from(viewer), usize::from(1 - viewer));
            assert!(research(&meta, other).is_null(), "{viewer}");
            let own = research(&meta, own);
            assert_eq!(own["known"], serde_json::json!(["drill"]));
            assert_eq!(own["queue"], serde_json::json!(["review"]));
            // two turns of 0.8, one of which the first took
            assert_eq!(own["progress"], serde_json::json!({ "review": 0.6 }));
        }
        let meta = shown(&session, 0);
        assert_eq!(sight(&meta), 2, "its outposts see further");
        let labs = &meta["settlements"][0]["holdings"]["buildingFigures"]["lab"];
        assert_eq!(labs[0]["production"]["research"], 5.5);

        // what cannot be researched is refused, and says so
        let refused = serde_json::json!({ "type": "research", "queue": ["drill"] }).to_string();
        let refusal = session.submit(&refused).ok().flatten().expect("refused");
        assert_eq!(meta_of(&refusal)["kind"], "researchRefused");
    }

    #[test]
    fn test_a_scenario_without_roads_has_none_to_ask_about() {
        let session = start_dim_game();
        assert!(session.road_ground(0).is_empty());
        assert_eq!(session.road_route(0, vec![0, 1]).ok(), Some(None));
        let meta = meta_of(&session.snapshot(0, false).meta());
        assert!(meta["nations"][0]["roads"].is_null());
    }

    #[test]
    fn test_a_viewer_is_shown_its_own_supply_and_never_a_rivals() {
        use asterra_core::game::projection::tile_flags;

        let session = start_game();
        for viewer in [0, 1] {
            let snapshot = session.snapshot(viewer, false);
            let world = session.inner.world();
            let area = world.supply_of(NationId::from_index(viewer as usize));
            let area = area.expect("the nation's supply");
            let mut supplied = 0;
            for (index, flags) in snapshot.tile_flags().into_iter().enumerate() {
                let shown = flags & tile_flags::SUPPLIED != 0;
                let explored = snapshot.visibility()[index] != TileVisibility::Unexplored as u8;
                assert_eq!(shown, explored && area.contains(index), "tile {index}");
                supplied += usize::from(shown);
            }
            assert!(supplied > 0);
        }
    }

    #[test]
    fn test_the_supply_a_node_would_bring_is_told_of_explored_ground_alone() {
        let session = start_game();
        let (_, tile) = beyond_the_capital(&session, 0);
        let brought = session.supply_brought(0, tile, 5);
        let snapshot = session.snapshot(0, false);
        let world = session.inner.world();
        for &index in &brought {
            assert_ne!(
                snapshot.visibility()[index as usize],
                TileVisibility::Unexplored as u8
            );
            let coords = world.tile_coords(index).unwrap();
            assert!(!world.supplies(NationId::from_index(0), coords));
        }
        // nothing for a tile off the map
        assert!(session.supply_brought(0, u32::MAX, 5).is_empty());
    }

    /// A game where each nation has 2 electricity a turn, its capital draws 1, and a lamp, free and
    /// built in a turn on a district as free, draws 1 more.
    fn start_dim_game() -> GameSession {
        let source = r#"
            scenario.define_building_template(#{
                id: "lamp", levels: [#{ turns: 1, maintenance: #{ electricity: 1 } }]
            });
            scenario.define_settlement_levels(#{
                foothold: #{ electricity: 1 },
                colony: #{ people: 100, turns: 1, electricity: 1 },
                town: #{ people: 200, turns: 1, electricity: 1 },
                city: #{ people: 300, turns: 1, electricity: 1 }
            });
            fn district(settlement) { #{ turns: 1 } }
            fn nation(slot) {
                #{ definition: `nation_${slot}`, name: `Nation ${slot}`, income: #{ electricity: 2 } }
            }
            fn starting_units(slot, view, rng) { [] }
        "#;
        let settings = settings(serde_json::json!({
            "scripts": [script("dim", "scenario", source)],
        }));
        GameSession::new_game(&settings).expect("the settings are valid")
    }

    /// Order something as the client does, and expect it to be taken.
    fn order(session: &mut GameSession, command: serde_json::Value) {
        assert_eq!(
            session.submit(&command.to_string()).ok(),
            Some(None),
            "{command}"
        );
    }

    /// Lay `lamps` districts out around the player's capital, and have a lamp built on each.
    fn light_lamps(session: &mut GameSession, lamps: usize) {
        use asterra_core::{
            hex_map::coordinates::OffsetCoords,
            simulation::ids::{EntityIndex, NationId},
        };

        let player = NationId::from_index(0);
        let world = session.inner.world();
        let capital = world.nations().get(player).unwrap().capital().unwrap();
        let seat = world.settlements().get(capital).unwrap().position();
        let sites: Vec<serde_json::Value> = world
            .shape()
            .neighbors(seat)
            .filter(|&coords| {
                let tile = world.tile(coords).unwrap();
                tile.artificial().owner() == Some(player) && !tile.natural().terrain().is_water()
            })
            .take(lamps)
            .map(|coords| {
                let offset = OffsetCoords::from(coords);
                serde_json::json!({ "col": offset.col(), "row": offset.row() })
            })
            .collect();
        assert_eq!(sites.len(), lamps, "land enough around the capital");
        for tile in &sites {
            order(
                session,
                serde_json::json!({
                    "type": "layOutDistrict", "settlement": capital.index(), "tile": tile,
                }),
            );
        }
        resolve_turn(session);
        for tile in &sites {
            order(
                session,
                serde_json::json!({ "type": "constructBuilding", "template": "lamp", "tile": tile }),
            );
        }
        resolve_turn(session);
    }

    #[test]
    fn test_a_viewer_is_only_shown_its_own_grid() {
        let mut session = start_dim_game();
        light_lamps(&mut session, 2);
        let grids = |viewer| -> Vec<serde_json::Value> {
            let meta: serde_json::Value =
                serde_json::from_str(&session.snapshot(viewer, false).meta()).unwrap();
            let nations = meta["nations"].as_array().unwrap();
            nations
                .iter()
                .map(|nation| nation["grid"].clone())
                .collect()
        };
        assert_eq!(
            grids(0),
            [
                serde_json::json!({
                    "supply": 2, "demand": 3, "settlements": 1, "coming": 0,
                    "short": [1], "dark": [],
                }),
                serde_json::Value::Null,
            ]
        );
        assert_eq!(
            grids(1),
            [
                serde_json::Value::Null,
                serde_json::json!({
                    "supply": 2, "demand": 1, "settlements": 1, "coming": 0,
                    "short": [], "dark": [],
                }),
            ]
        );
    }

    #[test]
    fn test_a_viewer_is_told_what_its_settlements_hold_and_who_they_are_for_all_it_knows() {
        let mut session = start_dim_game();
        light_lamps(&mut session, 2);
        let meta: serde_json::Value =
            serde_json::from_str(&session.snapshot(0, false).meta()).unwrap();
        let settlements = meta["settlements"].as_array().unwrap();
        let own = settlements
            .iter()
            .find(|settlement| !settlement["holdings"].is_null())
            .expect("its own");
        assert_eq!(own["name"], "Nation 0 capital");
        assert_eq!(meta["nations"][0]["capital"], own["id"]);
        assert_eq!(own["holdings"]["districts"].as_array().unwrap().len(), 2);
        assert_eq!(
            own["holdings"]["own"],
            serde_json::json!({ "electricity": -1 })
        );
        assert_eq!(
            own["holdings"]["buildings"],
            serde_json::json!([
                { "id": 0, "changes": { "electricity": -1 } },
                { "id": 1, "changes": { "electricity": -1 } },
            ]),
            "the second goes without, and is counted as asking"
        );
    }

    #[test]
    fn test_a_viewer_is_told_of_its_own_people_and_never_of_a_rivals() {
        use asterra_core::{game::projection::SettlementMeta, simulation::resources::Resource};

        let session = start_game();
        let meta: serde_json::Value =
            serde_json::from_str(&session.snapshot(0, false).meta()).unwrap();
        let landfall = &meta["settlements"][0]["holdings"];
        assert_eq!(landfall["people"]["count"], 800);
        assert_eq!(landfall["people"]["starving"], false);
        // whoever runs it
        let world = session.inner.world();
        let (id, _) = world.settlements().iter().next().unwrap();
        let level = world.settlement_level(id).unwrap();
        let taxes = world.people_rules().taxes(800, &world.effects_on(id));
        assert_eq!(landfall["people"]["housing"]["level"], level.housing);
        assert_eq!(landfall["people"]["meals"]["food"], 1);
        assert_eq!(landfall["people"]["changes"]["credits"], taxes);
        assert_eq!(landfall["level"]["stage"], 0);
        assert_eq!(
            landfall["level"]["districts"],
            serde_json::json!({ "from": 1, "to": 2, "per": 500 })
        );
        // its 800 people make it two, and more takes its next level
        assert_eq!(landfall["mostDistricts"], 2);
        assert_eq!(landfall["moreDistrictsAt"], serde_json::Value::Null);
        assert_eq!(landfall["nextLevel"]["stage"], 1);
        assert_eq!(landfall["nextLevel"]["people"], 1_000);
        let (_, next) = world.next_settlement_level(id).unwrap();
        assert_eq!(
            landfall["nextLevel"]["cost"]["credits"],
            next.cost[&Resource::Credits]
        );

        // every nation is told of one settlement's people, its own
        for viewer in 0..2 {
            let text = session.snapshot(viewer, false).meta();
            assert_eq!(text.matches("\"people\":{").count(), 1, "{viewer}");
        }
        // and a rival's settlement, once found, is a name and nothing more
        let rival = crate::wire::SettlementWire::from(&SettlementMeta {
            id: 1,
            name: "Meridian".to_string(),
            holdings: None,
        });
        assert_eq!(
            serde_json::to_value(rival).unwrap(),
            serde_json::json!({ "id": 1, "name": "Meridian", "holdings": null })
        );
    }

    #[test]
    fn test_a_viewer_is_told_what_its_divisions_ask_and_never_of_a_rivals() {
        // 800 people in each capital, 100 of which stay; nobody is paid from the second turn on
        let source = r#"
            scenario.define_unit_template(#{
                id: "guard", movement: 2, sight: 1, companies: 3, upkeep: #{ credits: 4 },
                raised: #{ cost: #{ credits: 30 }, people: 250, turns: 5 },
                disbanded: #{ small_arms: 20 }
            });
            scenario.define_storage(#{ oil: 100 });
            scenario.define_settlement_levels(#{
                foothold: #{ recruits_above: 100 }, colony: #{ people: 5000, turns: 1 },
                town: #{ people: 6000, turns: 1 }, city: #{ people: 7000, turns: 1 }
            });
            fn nation(slot) {
                #{
                    definition: `nation_${slot}`, name: `Nation ${slot}`,
                    population: 800, stockpile: #{ credits: 34 }
                }
            }
            fn starting_units(slot, view, rng) { [#{ unit: "guard", at: axial(0, 0) }] }
        "#;
        let settings = settings(serde_json::json!({
            "scripts": [script("guards", "scenario", source)],
        }));
        let mut session = GameSession::new_game(&settings).expect("the settings are valid");
        let of = |session: &GameSession, viewer: usize| {
            let meta = meta_of(&session.snapshot(viewer as u16, false).meta());
            let nation = meta["nations"][viewer].clone();
            let known = meta["settlements"].as_array().unwrap().iter();
            let mut own = known.map(|known| known["holdings"].clone());
            let own = own.find(|holdings| !holdings.is_null()).expect("its own");
            (meta, nation, own)
        };

        let (meta, nation, own) = of(&session, 0);
        assert_eq!(meta["unitTemplates"][0]["id"], "guard");
        assert_eq!(
            meta["unitTemplates"][0]["upkeep"],
            serde_json::json!({ "credits": 4 })
        );
        assert_eq!(
            meta["unitTemplates"][0]["recruitment"],
            serde_json::json!({ "cost": { "credits": 30 }, "people": 250, "turns": 5 })
        );
        assert_eq!(
            nation["payroll"],
            serde_json::json!({ "paid": { "credits": 4 }, "unpaid": [], "short": [] })
        );
        let limit_of = |resource: &str| {
            let mut stocks = nation["resources"].as_array().unwrap().iter();
            let stock = stocks.find(|stock| stock["resource"] == resource);
            stock.map(|stock| stock["limit"].clone())
        };
        assert_eq!(limit_of("credits"), Some(serde_json::Value::Null));
        assert_eq!(limit_of("oil"), Some(serde_json::json!(100)));
        assert_eq!(own["level"]["recruitsAbove"], 100);
        assert_eq!(own["recruits"], 700);
        assert_eq!(own["raising"], serde_json::Value::Null);

        order(
            &mut session,
            serde_json::json!({ "type": "raiseUnit", "settlement": 0, "template": "guard" }),
        );
        let (_, nation, own) = of(&session, 0);
        assert_eq!(own["recruits"], 450, "they left it at once");
        assert_eq!(
            own["raising"],
            serde_json::json!({ "kind": 0, "turnsLeft": 5, "turnsTotal": 5 })
        );
        assert_eq!(nation["payroll"]["short"], serde_json::json!([]));
        resolve_turn(&mut session);
        let (_, nation, _) = of(&session, 0);
        let guard = nation["payroll"]["short"].clone();
        assert_eq!(guard.as_array().map(Vec::len), Some(1), "nothing is left");
        resolve_turn(&mut session);
        let (_, nation, _) = of(&session, 0);
        assert_eq!(nation["payroll"]["unpaid"], guard);
        assert_eq!(nation["payroll"]["paid"], serde_json::json!({}));

        // its rival is told that there is a nation, and nothing of what it raises or pays
        let (meta, _, own) = of(&session, 1);
        assert_eq!(meta["nations"][0]["payroll"], serde_json::Value::Null);
        assert_eq!(own["raising"], serde_json::Value::Null);
        let text = meta.to_string();
        assert_eq!(text.matches("\"raising\":").count(), 1, "its own");
        assert_eq!(text.matches("\"payroll\":{").count(), 1, "its own");
    }

    #[test]
    fn test_a_viewer_is_told_who_runs_its_settlement_and_what_they_change() {
        let source = r#"
            scenario.define_building_template(#{
                id: "forge",
                levels: [#{ cost: #{ credits: 45 }, turns: 1, production: #{ metals: 5 } }]
            });
            scenario.define_trait(#{
                id: "smith", name: "Smith", kind: "ability",
                effects: #{ production: #{ metals: percent(10) }, cost: #{ buildings: -5 }, growth: 1 }
            });
            scenario.define_culture(#{
                id: "settlers", places: ["Landfall"],
                leaders: #{ women: ["Ada"], men: ["Ada"], last: ["Reyes"] }
            });
            scenario.define_mayors(#{ traits: [["ability"]] });
            fn nation(slot) { #{ definition: `nation_${slot}`, name: `Nation ${slot}` } }
            fn starting_units(slot, view, rng) { [] }
        "#;
        let settings = settings(serde_json::json!({
            "scripts": [script("forge", "scenario", source)],
        }));
        let session = GameSession::new_game(&settings).expect("the settings are valid");
        for viewer in 0..2 {
            let text = session.snapshot(viewer, false).meta();
            // its own mayor, and never a rival's
            assert_eq!(text.matches("Ada Reyes").count(), 1);
            let meta: serde_json::Value = serde_json::from_str(&text).unwrap();
            let settlements = meta["settlements"].as_array().unwrap().iter();
            let mut own = settlements.map(|known| &known["holdings"]);
            let own = own.find(|holdings| !holdings.is_null()).expect("its own");
            let gender = own["mayor"]["gender"].clone();
            assert!(
                ["woman", "man"]
                    .map(serde_json::Value::from)
                    .contains(&gender)
            );
            assert_eq!(
                own["mayor"],
                serde_json::json!({
                    // the capitals are founded in the order of the nations
                    "number": viewer,
                    "name": "Ada Reyes",
                    "gender": gender,
                    "traits": [{
                        "id": "smith", "name": "Smith", "kind": "ability",
                        "effects": [
                            { "figure": "production", "of": "metals", "percent": 10, "units": 0 },
                            { "figure": "cost", "of": "buildings", "percent": 0, "units": -5 },
                            { "figure": "growth", "of": null, "percent": 0, "units": 1 },
                        ],
                    }],
                })
            );
            assert_eq!(
                own["buildingFigures"],
                serde_json::json!({ "forge": [{
                    "cost": { "credits": 40 }, "turns": 1, "maintenance": {},
                    "production": { "metals": 5.5 }, "housing": 0,
                }] })
            );
            let defined = &meta["buildingTemplates"][0]["levels"][0];
            assert_eq!(defined["production"]["metals"], 5, "as the scenario has it");
        }
    }

    /// What each nation's capital is called, as its own player is told.
    fn capitals(settings: &str, nations: u16) -> Vec<String> {
        let session = GameSession::new_game(settings).expect("the settings are valid");
        let own = |viewer| {
            let meta = session.snapshot(viewer, false).meta();
            let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
            let mut settlements = meta["settlements"].as_array().unwrap().iter();
            let own = settlements.find(|known| !known["holdings"].is_null());
            own.expect("its own")["name"].as_str().unwrap().to_string()
        };
        (0..nations).map(own).collect()
    }

    #[test]
    fn test_a_duel_is_played_on_its_own_map() {
        let parse = |json: &str| serde_json::from_str::<NewGameSettings>(json).unwrap();
        let planet = parse(&settings(serde_json::json!({})));
        assert_eq!(planet.layout, MapLayoutWire::Planet, "unless asked");
        let json = settings(serde_json::json!({ "layout": "duel", "columns": 40, "rows": 26 }));
        let duel = GeneratedWorld::generate(&parse(&json));
        let [first, second] = duel.nations.nations() else {
            panic!("two nations");
        };
        assert_eq!(first.landmass(), second.landmass());

        // the game itself: its capitals stand where the generator put them
        let session = GameSession::new_game(&json).expect("the settings are valid");
        let settlements = session.inner.world().settlements();
        let mut seats: Vec<CubeCoords> = settlements
            .iter()
            .map(|(_, seat)| seat.position())
            .collect();
        for nation in [first, second] {
            seats.retain(|seat| *seat != nation.capital());
        }
        assert_eq!((settlements.len(), seats.len()), (2, 0), "off {seats:?}");
    }

    #[test]
    fn test_a_duel_takes_two_nations_and_no_other_number() {
        assert_eq!(MapLayoutWire::Duel.refuses(2), None);
        assert!(MapLayoutWire::Duel.refuses(1).is_some());
        assert!(MapLayoutWire::Duel.refuses(3).is_some());
        assert_eq!(MapLayoutWire::Planet.refuses(3), None);
    }

    #[test]
    fn test_the_seed_names_the_capitals_of_the_default_scenario() {
        let of = |seed: u64| capitals(&settings(serde_json::json!({ "seed": seed })), 2);
        let first = of(7);
        assert_ne!(first[0], first[1]);
        assert_eq!(of(7), first, "the same seed, the same names");
        assert!(
            (8..14).any(|seed| of(seed)[0] != first[0]),
            "always {}",
            first[0]
        );
    }

    #[test]
    fn test_a_settlement_founded_mid_game_has_a_name_and_a_mayor_of_its_own() {
        let scripts = with_modules([three_divisions_each()]);
        let settings = settings(serde_json::json!({ "scripts": scripts }));
        let mut session = GameSession::new_game(&settings).expect("the settings are valid");
        // the second of the player's divisions, which starts next to the capital
        order(
            &mut session,
            serde_json::json!({ "type": "foundSettlement", "founder": 1, "name": null }),
        );
        let meta = session.snapshot(0, false).meta();
        let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
        let settlements = meta["settlements"].as_array().unwrap().iter();
        let own: Vec<_> = settlements
            .filter(|known| !known["holdings"].is_null())
            .collect();
        assert_eq!(own.len(), 2);
        assert_ne!(own[0]["name"], own[1]["name"]);
        let mayor = |index: usize| &own[index]["holdings"]["mayor"];
        assert_ne!(mayor(0)["number"], mayor(1)["number"]);
        let last_name = |index: usize| {
            let name = mayor(index)["name"].as_str().unwrap();
            name.split_once(' ').unwrap().1.to_string()
        };
        assert_ne!(last_name(0), last_name(1));
    }

    #[test]
    fn test_a_capital_goes_by_the_name_the_scenario_gives_it_and_no_other_does() {
        let named = |culture: &str| {
            let source = format!(
                r#"
                {culture}
                fn nation(slot) {{
                    let nation = #{{ definition: `nation_${{slot}}`, name: `Nation ${{slot}}` }};
                    // the last, for the first to be named before it
                    if slot == 1 {{ nation.capital = "Landfall"; }}
                    nation
                }}
                fn starting_units(slot, view, rng) {{ [] }}
                "#
            );
            let scenario = script("named", "scenario", &source);
            capitals(&settings(serde_json::json!({ "scripts": [scenario] })), 2)
        };
        let settlers = r#"scenario.define_culture(#{
            id: "settlers", places: ["Landfall"],
            leaders: #{ women: ["Ada"], men: ["Bo"], last: ["Reyes"] }
        });"#;
        assert_eq!(named(settlers), ["New Landfall", "Landfall"]);
        assert_eq!(
            named(""),
            ["Nation 0 capital", "Landfall"],
            "of no culture, it goes by its nation"
        );
    }

    #[test]
    fn test_a_turn_refused_names_the_buildings_that_switched_off_let_it_begin() {
        let mut session = start_dim_game();
        light_lamps(&mut session, 2);

        let refusal = session.begin_turn().ok().flatten().expect("refused");
        let refusal: serde_json::Value = serde_json::from_str(&refusal).unwrap();
        assert_eq!(
            refusal,
            serde_json::json!({
                "kind": "gridShort",
                "buildings": [1],
                "message": "a building would go without electricity",
            }),
            "the capital and the first lamp take the 2 there are"
        );
        order(
            &mut session,
            serde_json::json!({
                "type": "switchBuildings", "buildings": refusal["buildings"], "on": false,
            }),
        );
        resolve_turn(&mut session);
    }

    #[test]
    fn test_an_event_reaches_the_client_as_it_will_be_answered_and_keeps_its_secrets() {
        let source = r#"
            scenario.define_event(#{
                id: "knock", about: "settlement", icon: "elevation", title: "A knock",
                text: |view, city| `Under ${city.name}.`,
                trigger: |view, city| now(),
                options: [
                    #{ id: "dig", text: "Dig", cost: #{ credits: 30 }, effect: |view, city, it| {
                        it.remember("dug", true);
                        it.effects(city, 2, #{ taxes: percent(-25) });
                        it.chance(100, |it| it.gain(#{ credits: 5 }));
                        it.follow("answer", 4);
                    } },
                    #{ id: "ask", text: "Ask", when: |view, city| "Nobody to ask" },
                    #{ id: "wait", text: "Wait",
                       effect: |view, city, it| it.unknown(|it| it.lose(#{ credits: 50 })) }
                ]
            });
            scenario.define_event(#{
                id: "answer", about: "settlement", title: "An answer", text: "Nothing.",
                options: [#{ id: "fine", text: "Fine" }]
            });
            fn nation(slot) {
                #{ definition: `nation_${slot}`, name: `Nation ${slot}`, stockpile: #{ credits: 100 } }
            }
            fn starting_units(slot, view, rng) { [] }
        "#;
        let settings = settings(serde_json::json!({
            "scripts": [script("knocking", "scenario", source)],
        }));
        let mut session = GameSession::new_game(&settings).expect("the settings are valid");
        resolve_turn(&mut session);

        let meta = meta_of(&session.snapshot(0, false).meta());
        let capital = meta["nations"][0]["capital"].clone();
        let waiting = &meta["nations"][0]["waiting"];
        let taxes = serde_json::json!([
            { "figure": "taxes", "of": null, "percent": -25, "units": 0 }
        ]);
        let does = serde_json::json!([
            { "type": "lasting", "settlement": capital, "turns": 2, "effects": taxes },
            {
                "type": "chance", "percent": 100,
                "then": [{ "type": "gain", "resource": "credits", "amount": 5, "lost": 0 }],
                "otherwise": [{ "type": "nothing" }],
            },
            { "type": "follow", "turns": 4 },
        ]);
        let nothing = serde_json::json!([{ "type": "nothing" }]);
        let name = meta["settlements"][0]["name"].as_str().unwrap();
        assert_eq!(
            waiting,
            &serde_json::json!([{
                "number": 1, "icon": "elevation", "settlement": capital, "unit": null,
                "title": "A knock", "text": format!("Under {name}."),
                "options": [
                    { "id": "dig", "text": "Dig", "cost": { "credits": 30 }, "closed": null, "does": does },
                    { "id": "ask", "text": "Ask", "cost": {}, "closed": "Nobody to ask", "does": nothing },
                    { "id": "wait", "text": "Wait", "cost": {}, "closed": null, "does": [{ "type": "unknown" }] },
                ],
            }])
        );
        assert_eq!(
            meta["nations"][1]["waiting"],
            serde_json::json!([]),
            "a rival's are its own to know"
        );
        let refusal = session.begin_turn().ok().flatten().expect("refused");
        let refusal: serde_json::Value = serde_json::from_str(&refusal).unwrap();
        assert_eq!(
            (&refusal["kind"], &refusal["events"]),
            (&"eventsWaiting".into(), &serde_json::json!([1]))
        );

        let drained = |session: &mut GameSession| -> Vec<serde_json::Value> {
            serde_json::from_str(&session.drain_events().ok().unwrap()).unwrap()
        };
        let raised = drained(&mut session).into_iter();
        let raised: Vec<_> = raised.filter(|it| it["type"] == "incidentRaised").collect();
        assert_eq!(raised.len(), 1, "nor is the client told of a rival's");
        order(
            &mut session,
            serde_json::json!({ "type": "answerEvent", "event": 1, "option": "dig" }),
        );
        let gained =
            serde_json::json!({ "type": "gain", "resource": "credits", "amount": 5, "lost": 0 });
        assert_eq!(
            drained(&mut session),
            [serde_json::json!({
                "type": "incidentAnswered", "nation": 0, "number": 1, "title": "A knock", "option": "Dig",
                "came": [does[0], gained, does[2]],
            })]
        );

        let lasting = |session: &GameSession| {
            let meta = meta_of(&session.snapshot(0, false).meta());
            meta["nations"][0]["lasting"].clone()
        };
        let left = |turns: u32| {
            serde_json::json!([
                { "title": "A knock", "settlement": capital, "turns": turns, "effects": taxes }
            ])
        };
        assert_eq!(lasting(&session), left(2));
        resolve_turn(&mut session);
        assert_eq!(lasting(&session), left(1));
        resolve_turn(&mut session);
        assert_eq!(lasting(&session), serde_json::json!([]));
    }

    #[test]
    fn test_the_client_lays_a_district_out_next_to_its_capital() {
        use asterra_core::{
            game::projection::tile_flags,
            hex_map::coordinates::OffsetCoords,
            simulation::ids::{EntityIndex, NationId},
        };

        let mut session = start_game();
        let (capital, site) = {
            let world = session.inner.world();
            let capital = world
                .nations()
                .get(NationId::from_index(0))
                .and_then(|nation| nation.capital())
                .expect("the player starts with a capital");
            let seat = world.settlements().get(capital).unwrap().position();
            let site = world
                .shape()
                .neighbors(seat)
                .find(|&coords| {
                    let tile = world.tile(coords).unwrap();
                    tile.artificial().owner() == Some(NationId::from_index(0))
                        && !tile.natural().terrain().is_water()
                })
                .expect("some land next to the capital");
            (capital, site)
        };
        let offset = OffsetCoords::from(site);
        let order = serde_json::json!({
            "type": "layOutDistrict",
            "settlement": capital.index(),
            "tile": { "col": offset.col(), "row": offset.row() },
        })
        .to_string();

        assert_eq!(session.submit(&order).ok(), Some(None), "taken");
        let index = session.inner.world().tile_index(site).unwrap() as usize;
        let flags = session.snapshot(0, false).tile_flags()[index];
        assert_ne!(flags & tile_flags::DISTRICT_WORKS, 0, "under way");

        // the same tile again is a refusal, not an error
        let refusal = session.submit(&order).ok().flatten().expect("refused");
        assert!(refusal.contains("illegalPlacement"), "{refusal}");
    }

    #[test]
    fn test_a_new_games_snapshot_names_the_units_and_their_points() {
        let session = start_game();
        let snapshot = session.snapshot(0, false);
        let meta: serde_json::Value = serde_json::from_str(&snapshot.meta()).unwrap();
        let templates = meta["unitTemplates"]
            .as_array()
            .expect("unit templates in the meta");
        let types: Vec<&str> = templates
            .iter()
            .map(|t| t["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            types,
            [
                "alien_brute",
                "alien_swarm",
                "bandit_band",
                "bandit_gun_trucks",
                "heavy_tank_division",
                "infantry_division",
                "light_tank_division",
                "motorized_division",
                "mountaineer_division",
                "recon_division"
            ]
        );
        // its own, as the scenario lists them, each with a fresh turn's points
        let kinds = snapshot.unit_kinds();
        let left = snapshot.unit_movement_left();
        let named = |kind: &u8| templates[*kind as usize]["id"].as_str().unwrap();
        let own: Vec<&str> = kinds.iter().map(named).collect();
        let roster = default_roster();
        let roster: Vec<&str> = roster.iter().map(|unit| unit.template.name()).collect();
        assert_eq!(own, roster);
        for (kind, points) in kinds.iter().zip(left) {
            assert_eq!(
                u64::from(points / movement::POINT),
                templates[*kind as usize]["movement"].as_u64().unwrap()
            );
        }
        // and at the full strength of their template
        let (companies, suppressed, lost) = (
            snapshot.unit_companies(),
            snapshot.unit_suppressed(),
            snapshot.unit_lost(),
        );
        for (index, kind) in kinds.iter().enumerate() {
            assert_eq!(
                u64::from(companies[index]),
                templates[*kind as usize]["companies"].as_u64().unwrap()
            );
            assert_eq!((suppressed[index], lost[index]), (0, 0));
        }
        let infantry = templates.iter().find(|t| t["type"] == "infantry_division");
        assert_eq!(infantry.unwrap()["companies"].as_u64(), Some(8));
    }

    #[test]
    fn test_reachability_is_answered_for_the_viewers_own_units_only() {
        let session = start_game();
        let snapshot = session.snapshot(0, false);
        for (unit, tile) in snapshot.unit_ids().into_iter().zip(snapshot.unit_tiles()) {
            let reach = session.reachable(0, unit).expect("the viewer's own unit");
            assert!(reach.tiles().contains(&tile), "its own tile is in");
            assert_eq!(reach.tiles().len(), reach.costs().len());
            assert_eq!(reach.tiles().len(), reach.parents().len());
            // and the other nation gets nothing about it
            assert!(session.reachable(1, unit).is_none());
        }
    }

    /// Two nations on a plain, by the default scenario's rules: the player's infantry and tanks next to a
    /// rival's infantry, each in supply. The rival attacks whatever it can.
    fn battle() -> (GameSession, [u32; 3]) {
        battle_between([0; 3])
    }

    /// `battle`, each of its units having learned so much.
    fn battle_between(learned: [u32; 3]) -> (GameSession, [u32; 3]) {
        let source = r#"
            fn plan(view, orders, rng) {
                for unit in view.units {
                    for enemy in view.foreign_units {
                        if view.forecast(unit.id, enemy.id) != () {
                            orders.attack(unit.id, enemy.id);
                            return;
                        }
                    }
                }
            }
        "#;
        let settings: NewGameSettings = serde_json::from_str(&settings(serde_json::json!({
            "scripts": with_modules([
                default_scenario(),
                default_alerts(),
                script("rival", "ai", source),
            ]),
        })))
        .expect("the settings are valid");
        let sources: Vec<ScriptSource> = settings
            .scripts
            .into_iter()
            .map(ScriptSource::from)
            .collect();
        let scripts = ScriptEngine::load(&sources).expect("the scripts load");
        let content = StartingContent::from_scripts(&scripts, 2).expect("the scenario answers");

        let shape = RectangularHexMapShape::new(12, 9);
        let at = |col, row| CubeCoords::from(OffsetCoords::new(col, row));
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let recruit = |id: &str, owner, col, row| {
            let mut templates = content.unit_templates.iter();
            let id = SimulationID::new_abstract_id(id);
            let template = templates.find(|template| *template.id() == id);
            Unit::recruit(
                template.expect("the scenario defines it"),
                owner,
                at(col, row),
            )
        };
        let nations = [0, 1].map(|slot| {
            let setup = &content.nations[slot];
            let mut nation = Nation::new(
                setup.nation.definition().clone(),
                setup.nation.name().to_string(),
            );
            for resource in [Resource::Credits, Resource::SmallArms, Resource::Vehicles] {
                nation.resources_mut().replenish(resource, 1_000);
            }
            nation.set_power_supply(10);
            world.register_nation(nation)
        });
        let [us, them] = nations;
        let units = [
            recruit("infantry_division", us, 4, 4),
            recruit("light_tank_division", us, 4, 3),
            recruit("infantry_division", them, 5, 4),
        ];
        let units = std::array::from_fn(|index| {
            let mut unit = units[index].clone();
            unit.set_experience(learned[index]);
            world.place_unit(unit).raw()
        });
        world.set_settlement_levels(content.settlement_levels);
        world.set_combat_rules(content.combat_rules.expect("it has combat"), 7);
        let (tiers, rules) = content.experience.expect("it has experience");
        world.set_experience(tiers, Box::new(rules));
        world.set_conquest_rules(Box::new(content.conquest_rules.expect("it has capture")));
        for template in content.unit_templates {
            world.register_unit_template(template);
        }
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        for (nation, col) in [(us, 2), (them, 8)] {
            let mut town = Settlement::found("Town".to_string(), nation, at(col, 4));
            // large enough to raise divisions
            town.start_upgrade(1);
            town.advance_works();
            let town = gate.insert_settlement(town);
            gate.set_population(town, 1_200);
        }

        let mut inner = CoreSession::new(world, 7, us);
        let rival = scripts.controller_for(them, 7).expect("an AI script");
        inner.set_controller(them, ControllerSlot::Ai(Box::new(rival)));
        inner.drain_events();
        let tiles_count = shape.tiles_count();
        let session = GameSession {
            inner,
            alerts: scripts.into_alerts(),
            ground: Ground {
                terrain: vec![0; tiles_count],
                vegetation: vec![0; tiles_count],
            },
        };
        (session, units)
    }

    fn orders_of(session: &GameSession, unit: u32) -> serde_json::Value {
        let orders = session.unit_orders(0, unit).ok().flatten();
        serde_json::from_str(&orders.expect("the viewer's own")).unwrap()
    }

    #[test]
    fn test_the_client_takes_a_settlement_wins_and_is_told_so() {
        let (mut session, [_, tanks, _]) = battle();
        assert_eq!(
            meta_of(&session.snapshot(0, false).meta())["outcome"],
            serde_json::Value::Null
        );
        session.drain_events().ok();
        let prizes = |session: &GameSession| orders_of(session, tanks)["prizes"].clone();
        assert_eq!(prizes(&session), serde_json::json!([]), "out of reach");
        let mut offered = Vec::new();
        // the tanks go as near as they can, turn after turn, around the rival's division
        let (us, tanks) = (NationId::from_index(0), UnitId::from_index(tanks as usize));
        let town = CubeCoords::from(OffsetCoords::new(8, 4));
        for _ in 0..6 {
            let world = session.inner.world();
            let shape = world.shape();
            let reach = movement::reachable(world, us, tanks).expect("they are ours");
            let left = |&tile: &u32| shape.distance(world.tile_coords(tile).unwrap(), town);
            let nearest = *reach.tiles.iter().min_by_key(|&tile| left(tile)).unwrap();
            let path: Vec<_> = reach
                .path_to(nearest)
                .unwrap()
                .into_iter()
                .map(|tile| OffsetCoords::from(world.tile_coords(tile).unwrap()))
                .map(|tile| serde_json::json!({ "col": tile.col(), "row": tile.row() }))
                .collect();
            offered.extend(
                orders_of(&session, tanks.raw())["prizes"]
                    .as_array()
                    .cloned(),
            );
            order(
                &mut session,
                serde_json::json!({ "type": "moveUnit", "unit": tanks.raw(), "path": path }),
            );
            if session.inner.outcome().is_some() {
                break;
            }
            resolve_turn(&mut session);
        }
        let meta = meta_of(&session.snapshot(0, false).meta());
        assert_eq!(meta["outcome"]["winner"], 0);
        assert_eq!(meta["outcome"]["turn"], meta["turn"]);
        let prize = serde_json::json!({
            "tile": 4 * 12 + 8, "settlement": 1, "outpost": null, "lair": null,
            "aftermath": { "leaving": 30, "razed": false }, "refusal": null,
        });
        assert_eq!(offered.concat(), [prize]);
        let fallen = serde_json::json!({ "turn": meta["turn"], "seat": "Town", "by": 0 });
        assert_eq!(meta["nations"][1]["fallen"], fallen);
        assert_eq!(meta["nations"][0]["fallen"], serde_json::Value::Null);
        let events = session.drain_events().ok().unwrap();
        for told in ["settlementTaken", "nationFell", "gameWon"] {
            assert!(events.contains(&format!(r#""type":"{told}""#)), "{events}");
        }
        assert_eq!(
            session.begin_turn().ok(),
            Some(Some(
                r#"{"kind":"gameOver","message":"the game is over"}"#.to_string()
            ))
        );
        let late = serde_json::json!({ "type": "disbandUnit", "unit": tanks.raw() }).to_string();
        assert_eq!(
            session.submit(&late).ok(),
            Some(Some(
                r#"{"kind":"gameOver","message":"the game is over"}"#.to_string()
            ))
        );
    }

    #[test]
    fn test_a_viewer_is_told_what_its_units_learned_and_the_tier_alone_of_a_rivals() {
        // one short of the next tier each, but for the tanks
        let (mut session, [infantry, _, rival]) = battle_between([29, 160, 79]);
        let since = session.version();
        let snapshot = session.snapshot(0, false);
        let meta = meta_of(&snapshot.meta());
        let tiers = meta["tiers"].as_array().expect("there are some");
        let names: Vec<_> = tiers.iter().map(|tier| &tier["id"]).collect();
        assert_eq!(names, ["green", "hardened", "veteran", "elite"]);
        assert_eq!(
            tiers[3],
            serde_json::json!({
                "id": "elite", "name": "Elite", "from": 160, "chevrons": 3,
                "bonuses": {
                    "attack": 3, "defence": 1, "recovery": 1, "movement": 1, "sight": 0, "overruns": 30,
                    "digsInAtOnce": true, "noAttack": 1, "suppressed": 1, "losing": 0,
                },
            })
        );
        assert_eq!(snapshot.unit_tiers(), [0, 3, 1]);
        assert_eq!(snapshot.unit_experience(), [29, 160, 0]);
        // the tanks dig in as soon as they stop
        assert_eq!(snapshot.unit_states(), [0, unit_states::DUG_IN, 0]);

        let attack = serde_json::json!({ "type": "attackUnit", "unit": infantry, "target": rival });
        order(&mut session, attack);
        let events: serde_json::Value =
            serde_json::from_str(&session.drain_events().ok().unwrap()).unwrap();
        let reached: Vec<_> = events.as_array().unwrap().iter().collect();
        let reached: Vec<_> = reached
            .iter()
            .filter(|event| event["type"] == "tierReached")
            .collect();
        assert_eq!(
            serde_json::json!(reached),
            serde_json::json!([{
                "type": "tierReached", "nation": 0, "unit": infantry, "tile": 52, "tier": "hardened", "rose": true,
            }]),
            "the rival's is its own to know"
        );
        let delta = session.project(0, since, true).take_delta();
        let delta = delta.expect("the same turn");
        assert_eq!(delta.unit_tiers(), [1, 2]);
        let learned = delta.unit_experience();
        assert!(learned[0] > 29 && learned[1] == 0, "{learned:?}");
        // one of its companies replaced takes some of it away
        let left = &orders_of(&session, infantry)["replacement"]["experience"];
        assert!(left.as_u64().expect("a figure") < u64::from(learned[0]));
    }

    /// The same in every build: this runs in WASM too, and the fights are written down.
    #[test]
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
    fn test_the_client_forecasts_an_attack_makes_it_and_is_told_of_the_answer() {
        let (mut session, [infantry, tanks, rival]) = battle();
        assert_eq!(
            session.unit_orders(0, rival).ok(),
            Some(None),
            "not the viewer's"
        );

        let told = |session: &mut GameSession| -> serde_json::Value {
            serde_json::from_str(&session.drain_events().ok().unwrap()).unwrap()
        };
        let side = |unit: u32, tile: u32, lost: u8, suppressed: u8| {
            serde_json::json!({
                "unit": unit, "nation": u8::from(unit == rival), "tile": tile,
                "lost": lost, "suppressed": suppressed, "destroyed": false,
            })
        };

        // 8 companies of 2 against as many, and what the default scenario makes of it
        let chance = |companies: u8, percent: u8| serde_json::json!({ "companies": companies, "percent": percent });
        assert_eq!(
            orders_of(&session, infantry),
            serde_json::json!({
                "prizes": [],
                "replacement": { "type": "noneLost" },
                "returned": { "small_arms": 1_500 },
                "targets": [{
                    "unit": rival,
                    "refusal": null,
                    "forecast": {
                        "odds": 0,
                        "factors": [{ "factor": "strength", "shift": 0 }],
                        "attack": 16,
                        "defence": 16,
                        "attackerLoses": [chance(1, 70), chance(2, 24), chance(3, 6)],
                        "defenderLoses": [chance(0, 30), chance(1, 70)],
                        "destroyed": 0,
                        "fallsBack": 4,
                        "overruns": 0,
                        "worn": 0,
                        "cornered": false,
                    },
                }],
            })
        );
        let attack = serde_json::json!({ "type": "attackUnit", "unit": infantry, "target": rival });
        order(&mut session, attack.clone());
        assert_eq!(
            told(&mut session),
            serde_json::json!([{
                "type": "unitAttacked", "odds": 0,
                "attacker": side(infantry, 52, 2, 0), "defender": side(rival, 53, 0, 3),
                "fellBack": null, "cornered": false, "again": false,
            }])
        );
        assert_eq!(
            session.snapshot(0, false).unit_states(),
            [unit_states::HAS_ATTACKED, 0, 0]
        );

        // once a turn; one company is replaced, for an eighth of a division; the tanks would do better
        let refusal = session.submit(&attack.to_string()).ok().flatten();
        assert!(refusal.expect("refused").contains("attackRefused"));
        let orders = orders_of(&session, infantry);
        assert_eq!(
            orders["targets"][0]["refusal"],
            "the unit has attacked already this turn"
        );
        assert_eq!(
            orders["replacement"],
            serde_json::json!({
                "type": "offered",
                "cost": { "credits": 15, "small_arms": 375 },
                "people": 125,
                "settlement": 0,
                "experience": 9,
            })
        );
        assert_eq!(
            orders["returned"],
            serde_json::json!({ "small_arms": 1_125 }),
            "less for the two companies it lost"
        );
        let forecast = &orders_of(&session, tanks)["targets"][0]["forecast"];
        assert_eq!(
            [&forecast["odds"], &forecast["fallsBack"], &forecast["worn"]],
            [5, 99, 3]
        );
        assert_eq!(
            forecast["factors"],
            serde_json::json!([
                { "factor": "strength", "shift": 3 },
                { "factor": "armor", "shift": 2 },
            ])
        );

        // the rival's turn: it hits back, and the player is alerted to it
        resolve_turn(&mut session);
        assert_eq!(
            told(&mut session),
            serde_json::json!([
                {
                    "type": "unitAttacked", "odds": 1,
                    "attacker": side(rival, 53, 1, 0), "defender": side(infantry, 52, 0, 3),
                    "fellBack": null, "cornered": false, "again": false,
                },
                { "type": "turnStarted", "turn": 2 },
            ])
        );
        let snapshot = session.snapshot(0, false);
        assert_eq!(snapshot.unit_states(), [0, unit_states::DUG_IN, 0]);
        let meta = meta_of(&snapshot.meta());
        assert_eq!(
            meta["alerts"],
            serde_json::json!([{
                "id": "alerts/default/alerts/attacked",
                "level": "critical",
                "icon": "attack",
                "title": "Division attacked",
                "figure": "1",
                "text": null,
                "rows": [{
                    "subject": {
                        "type": "division", "division": "infantry_division", "col": 4, "row": 4,
                    },
                    "note": "3 suppressed, held",
                    "figure": null,
                }],
                "opens": [{ "type": "unit", "unit": infantry }],
            }])
        );
        assert_eq!(
            meta["combat"],
            serde_json::json!({
                "zoneCompanies": 3, "noAttack": 2, "suppressed": 3, "losing": 4, "loses": 2,
            })
        );
        let figures = |r#type: &str| {
            let mut templates = meta["unitTemplates"].as_array().unwrap().iter();
            let template = templates.find(|template| template["type"] == r#type);
            ["attack", "defence", "armored", "climbs"]
                .map(|key| template.expect("the scenario has it")[key].to_string())
        };
        assert_eq!(figures("light_tank_division"), ["5", "3", "true", "false"]);
        assert_eq!(figures("mountaineer_division"), ["3", "2", "false", "true"]);
    }

    #[test]
    fn test_a_new_game_lays_the_generated_deposits_on_their_tiles() {
        let session = start_game();
        let world = session.inner.world();
        assert!(
            !world.deposits().is_empty(),
            "a planet with land has deposits"
        );
        let mut kinds = std::collections::BTreeSet::new();
        for (id, deposit) in world.deposits().iter() {
            let tile = world.tile(deposit.position()).expect("on the map");
            assert!(
                tile.natural().deposits().contains(&id),
                "{id} is listed on its tile"
            );
            assert!(!tile.natural().terrain().is_water(), "{id} is on land");
            // one resource each, and something of it: a stock, or water's recharge
            let held: Vec<_> = deposit.resources().iter().collect();
            assert_eq!(held.len(), 1, "{id} holds one resource");
            let (resource, data) = held[0];
            assert!(data.quantity() > 0 || data.income().is_some_and(|recharge| recharge > 0));
            kinds.insert(*resource);
        }
        // every nation is guaranteed water and metals, so both are always there
        assert!(kinds.contains(&asterra_core::simulation::resources::Resource::Water));
        assert!(kinds.contains(&asterra_core::simulation::resources::Resource::Metals));

        // and the viewer's tile flags say so wherever it has looked
        let snapshot = session.snapshot(0, false);
        let (flags, visibility) = (snapshot.tile_flags(), snapshot.visibility());
        for (index, coords) in world.shape().coords().enumerate() {
            let has = !world.tile(coords).unwrap().natural().deposits().is_empty();
            let seen = visibility[index] != TileVisibility::Unexplored as u8;
            let flagged = flags[index] & asterra_core::game::projection::tile_flags::DEPOSIT != 0;
            assert_eq!(flagged, has && seen, "tile {index}");
        }
    }

    #[test]
    fn test_a_new_games_snapshot_carries_the_deposits_the_viewer_has_explored() {
        use asterra_core::simulation::resources::Resource;

        let session = start_game();
        let world = session.inner.world();
        let snapshot = session.snapshot(0, false);
        let (ids, tiles, resources, levels) = (
            snapshot.deposit_ids(),
            snapshot.deposit_tiles(),
            snapshot.deposit_resources(),
            snapshot.deposit_levels(),
        );
        let (quantities, recharges) = (snapshot.deposit_quantities(), snapshot.deposit_recharges());
        let visibility = snapshot.visibility();
        let explored = world
            .deposits()
            .iter()
            .filter(|(_, deposit)| {
                let index = world.tile_index(deposit.position()).unwrap() as usize;
                visibility[index] != TileVisibility::Unexplored as u8
            })
            .count();
        assert_eq!(
            ids.len(),
            explored,
            "every deposit the viewer has explored, and only those"
        );
        assert!(
            explored > 0,
            "a capital's surroundings are guaranteed water and metals"
        );
        for (k, &tile) in tiles.iter().enumerate() {
            assert!(
                (1..=3).contains(&levels[k]),
                "a fresh deposit is not exhausted"
            );
            assert_ne!(visibility[tile as usize], TileVisibility::Unexplored as u8);
            // water springs back: no stock, a recharge; every other kind the reverse
            if resources[k] == Resource::Water as u8 {
                assert_eq!(quantities[k], 0);
                assert!(recharges[k] > 0);
            } else {
                assert!(quantities[k] > 0);
                assert_eq!(recharges[k], 0);
            }
        }
        assert!(
            snapshot
                .deposit_turns_left()
                .iter()
                .all(|&left| left == u16::MAX)
        );
    }

    #[test]
    fn test_the_world_knows_the_terrain_of_its_tiles() {
        let session = start_game();
        let world = session.inner.world();
        // every tile carries the kind the client is shown, so the rules and the map agree
        for (index, coords) in world.shape().coords().enumerate() {
            let kind = world.tile(coords).expect("on the map").natural().terrain();
            assert_eq!(kind as u8, session.ground.terrain[index], "tile {index}");
            let grown = world.tile(coords).unwrap().natural().vegetation();
            assert_eq!(
                grown as u8, session.ground.vegetation[index],
                "tile {index}"
            );
        }
        assert!(
            world.shape().coords().any(|coords| world
                .tile(coords)
                .unwrap()
                .natural()
                .terrain()
                .is_water()),
            "a planet with 70% ocean has water tiles"
        );
    }

    #[test]
    fn test_a_snapshot_hides_the_terrain_of_what_was_never_explored() {
        let session = start_game();
        let snapshot = session.snapshot(0, false);
        let (terrain, visibility) = (snapshot.terrain(), snapshot.visibility());
        assert_eq!(terrain.len(), visibility.len());

        // the scout sees its surroundings, and nothing else of the planet has travelled
        assert!(terrain.iter().any(|&kind| kind != UNKNOWN_TERRAIN));
        assert!(terrain.iter().any(|&kind| kind == UNKNOWN_TERRAIN));
        for (index, (&kind, &seen)) in terrain.iter().zip(visibility.iter()).enumerate() {
            assert_eq!(kind == UNKNOWN_TERRAIN, seen == 0, "tile {index}");
        }
        // nor its forests
        let vegetation = snapshot.vegetation();
        assert_eq!(vegetation.len(), visibility.len());
        for (index, (&grown, &seen)) in vegetation.iter().zip(visibility.iter()).enumerate() {
            assert_eq!(grown == UNKNOWN_VEGETATION, seen == 0, "tile {index}");
        }
        assert!(
            session
                .ground
                .vegetation
                .contains(&(Vegetation::Forest as u8)),
            "the planet grows forests"
        );
        // and neither has its elevation
        for (index, (&elevation, &seen)) in snapshot
            .elevations()
            .iter()
            .zip(visibility.iter())
            .enumerate()
        {
            if seen == 0 {
                assert_eq!(elevation, 0, "tile {index}");
            }
        }
    }

    #[test]
    fn test_the_debug_menu_is_sent_the_whole_planet() {
        let mut session = start_game();
        let since = session.version();
        let whole = session.snapshot(0, true);
        assert_eq!(whole.terrain(), session.ground.terrain);
        assert_eq!(whole.vegetation(), session.ground.vegetation);
        assert_eq!(meta_of(&whole.meta())["wholeMap"], true);
        // what the viewer has explored has not changed
        assert_eq!(
            whole.visibility(),
            session.snapshot(0, false).visibility(),
            "still what it really sees"
        );

        resolve_turn(&mut session);
        let delta = session.project(0, since, true).take_delta();
        let delta = delta.expect("one turn is caught up with a delta");
        assert!(!delta.terrain().contains(&UNKNOWN_TERRAIN));
    }

    #[test]
    fn test_a_resolved_turn_is_caught_up_with_a_delta() {
        let mut session = start_game();
        let since = session.version();
        resolve_turn(&mut session);
        assert!(session.version() > since);

        let mut projection = session.project(0, since, false);
        assert!(
            !projection.is_full(),
            "one turn must not cost a full snapshot"
        );
        let delta = projection.take_delta().expect("a delta");

        // the tile arrays are parallel to the indices, and sorted so the renderer can paint a row once
        let indices = delta.tile_indices();
        assert_eq!(delta.terrain().len(), indices.len());
        assert_eq!(delta.vegetation().len(), indices.len());
        assert_eq!(delta.visibility().len(), indices.len());
        assert_eq!(delta.elevations().len(), indices.len());
        assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));

        for (index, (&kind, &seen)) in delta
            .terrain()
            .iter()
            .zip(delta.visibility().iter())
            .enumerate()
        {
            assert_eq!(kind == UNKNOWN_TERRAIN, seen == 0, "entry {index}");
        }
    }

    #[test]
    fn test_a_viewer_is_only_shown_its_own_stockpiles() {
        let session = start_game();
        let meta = session.snapshot(0, false).meta();
        // the viewer's nation carries its resources, the other one's are not public knowledge
        assert!(meta.contains(r#""id":0"#) && meta.contains(r#""resource":"credits""#));
        assert!(
            !meta.contains(r#""resource":"electricity""#),
            "which is no stockpile: see the grid"
        );
        assert!(
            meta.contains(
                r#""id":1,"name":"Nation 2","raiders":null,"capital":null,"fallen":null,"resources":[]"#
            ),
            "{meta}"
        );
    }
}

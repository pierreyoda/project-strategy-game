//! The wire format between the WASM bridge and the client.
//!
//! It lives here, not in `core`: the schema the TypeScript side reads is a boundary concern, and
//! keeping it out of the simulation lets `core` stay free of dependencies and of any notion that a
//! client exists at all. Everything in this module is a DTO, never a simulation type.
//!
//! Commands and events travel as JSON because they are low-frequency and shape-heavy, so typed
//! bindings would cost more boilerplate than they save. The map does **not**: a million tiles
//! through `JSON.parse` is a non-starter, which is why the projections travel as typed arrays.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, de::Error};

use asterra_core::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        projection::{
            BuildingShare, BuildingTemplateMeta, DistrictOfferMeta, LairMeta, LeaderMeta,
            NationMeta, OutpostsMeta, PeopleMeta, RaidMeta, ResearchMeta, ResourceMeta, RoadsMeta,
            SettlementHoldings, SettlementLevelMeta, SettlementMeta, SnapshotMeta,
        },
        session::TurnRefusal,
    },
    hex_map::coordinates::{CubeCoords, OffsetCoords},
    simulation::{
        buildings::{BuildingFigures, HaltCause},
        combat::{AttackRefusal, Chance, CombatRules, Forecast, Side},
        conquest::{BuildingsFate, Prize, PrizeOf},
        effects::{Effects, Figure, Flow},
        experience::Tier,
        ids::{BuildingId, EntityIndex, SettlementId, SimulationID, UnitId},
        incidents::{
            Subject, Waiting,
            consequences::{self, Consequence},
        },
        market::{Lots, Market, Rate},
        outposts::OutpostLevel,
        people::{rules::Need, traits::Trait},
        power::Grid,
        recruiting::{ReplaceRefusal, Replacement},
        research::{Technology, Unlock},
        resources::{Resource, ResourceQuantity},
        roads::planning::{RoadPlan, RoadRefusal},
    },
};
use asterra_procgen::{
    duel::{DUELISTS, Duel, Theme},
    nations::GenerationReport,
};
use asterra_scripting::{
    Alert, AlertFigure, AlertLevel, AlertPanel, AlertPlace, AlertRow, AlertSubject, AlertsReport,
    ScriptKind, ScriptSource, SettlementPage,
};

/// Offset coordinates, the way the client thinks of the map.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct OffsetCoordsWire {
    pub col: i16,
    pub row: i16,
}

impl From<OffsetCoordsWire> for CubeCoords {
    fn from(value: OffsetCoordsWire) -> Self {
        OffsetCoords::new(value.col, value.row).into()
    }
}

/// How a new game starts.
///
/// TODO: scenarios and nation rosters belong to scripts; this is the scaffold's stand-in.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGameSettings {
    pub seed: u32,
    pub columns: i16,
    pub rows: i16,
    /// How many nations play, the local player included. At least one.
    #[serde(default = "default_nations")]
    pub nations: u16,
    /// Share of the map covered by the seas, from 0.0 to 1.0.
    #[serde(default = "default_ocean_coverage")]
    pub ocean_coverage: f64,
    /// What kind of map it is played on.
    #[serde(default)]
    pub layout: MapLayoutWire,
    /// The scripts the game runs: one scenario, which a game cannot start without, at most one AI
    /// script, and any number of alerts scripts. For now the AI script plays every nation but the local
    /// player's - the stub does without one - and nothing yet hands part of the player's nation to a
    /// script.
    #[serde(default)]
    pub scripts: Vec<ScriptSourceWire>,
}

/// The kinds of map there are to generate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MapLayoutWire {
    /// A few continents, for any number of nations.
    #[default]
    Planet,
    /// One against one: a single large continent, a nation towards either end of it and small islands
    /// around. For two nations and no other number.
    Duel,
}

impl MapLayoutWire {
    /// Why this many nations cannot play on such a map, if they cannot.
    pub fn refuses(self, nations: u16) -> Option<String> {
        (self == Self::Duel && nations != DUELISTS)
            .then(|| format!("a duel is fought by {DUELISTS} nations, not {nations}"))
    }
}

/// A script, sent by the client: the bridge compiles what it is handed and embeds nothing.
#[derive(Clone, Debug, Deserialize)]
pub struct ScriptSourceWire {
    pub name: String,
    pub kind: ScriptKindWire,
    pub source: String,
}

/// Like `ScriptKind` in the `scripting` crate.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptKindWire {
    Ai,
    Raiders,
    Scenario,
    Alerts,
    Module,
}

impl From<ScriptSourceWire> for ScriptSource {
    fn from(value: ScriptSourceWire) -> Self {
        let kind = match value.kind {
            ScriptKindWire::Ai => ScriptKind::Ai,
            ScriptKindWire::Raiders => ScriptKind::Raiders,
            ScriptKindWire::Scenario => ScriptKind::Scenario,
            ScriptKindWire::Alerts => ScriptKind::Alerts,
            ScriptKindWire::Module => ScriptKind::Module,
        };
        Self::new(value.name, kind, value.source)
    }
}

fn default_nations() -> u16 {
    2
}

/// Like `ocean_coverage` in `MapGeneratorSettings::default`.
fn default_ocean_coverage() -> f64 {
    0.575
}

/// How the siting of the nations went, like `GenerationReport` in the `procgen` crate.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NationsReportWire {
    pub spacing_requested: u32,
    pub spacing_final: u32,
    pub relaxations: u32,
    pub unplaced: u16,
    pub unclaimed_land: u32,
}

impl From<&GenerationReport> for NationsReportWire {
    fn from(report: &GenerationReport) -> Self {
        Self {
            spacing_requested: report.siting.spacing_requested,
            spacing_final: report.siting.spacing_final,
            relaxations: report.siting.relaxations,
            unplaced: report.siting.unplaced,
            // a map has at most 1024 * 1024 tiles
            unclaimed_land: report.unclaimed_land as u32,
        }
    }
}

/// How good a map is to fight a duel on, like `DuelSurvey` in the `procgen` crate.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelReportWire {
    /// From 0.0 to 1.0.
    pub score: f64,
    /// Planets drawn before this one was settled for.
    pub drafts: u32,
    pub themes: Vec<DuelThemeWire>,
}

/// What a duel's criteria say of one side of it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelThemeWire {
    pub name: String,
    pub score: f64,
    /// The criteria off their target, in words, the mandatory ones among them marked.
    pub misses: Vec<String>,
}

impl From<&Duel> for DuelReportWire {
    fn from(duel: &Duel) -> Self {
        let survey = &duel.settlement.survey;
        let judged = survey.judged();
        let themes = Theme::ALL
            .iter()
            .map(|&theme| DuelThemeWire {
                name: theme.name().to_owned(),
                score: survey.theme_score(theme),
                misses: judged
                    .iter()
                    .filter(|judged| judged.theme == theme && judged.grade() < 1.0)
                    .map(|judged| judged.criterion.to_string())
                    .collect(),
            })
            .collect();
        Self {
            score: survey.score(),
            drafts: duel.drafts,
            themes,
        }
    }
}

/// A command, as the client sends it.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CommandWire {
    #[serde(rename_all = "camelCase")]
    MoveUnit {
        unit: u32,
        path: Vec<OffsetCoordsWire>,
    },
    #[serde(rename_all = "camelCase")]
    AttackUnit { unit: u32, target: u32 },
    #[serde(rename_all = "camelCase")]
    FoundSettlement {
        founder: u32,
        /// `null` for a name out of its nation's culture.
        name: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    ConstructBuilding {
        template: String,
        tile: OffsetCoordsWire,
    },
    #[serde(rename_all = "camelCase")]
    BuildOutpost {
        template: String,
        tile: OffsetCoordsWire,
    },
    #[serde(rename_all = "camelCase")]
    UpgradeBuilding { building: u32 },
    #[serde(rename_all = "camelCase")]
    LayOutDistrict {
        settlement: u32,
        tile: OffsetCoordsWire,
    },
    /// From the tile it starts from, included.
    #[serde(rename_all = "camelCase")]
    LayRoad { path: Vec<OffsetCoordsWire> },
    #[serde(rename_all = "camelCase")]
    DemolishBuilding { building: u32 },
    #[serde(rename_all = "camelCase")]
    UpgradeSettlement { settlement: u32 },
    #[serde(rename_all = "camelCase")]
    RaiseUnit { settlement: u32, template: String },
    #[serde(rename_all = "camelCase")]
    ReplaceCompany { unit: u32 },
    #[serde(rename_all = "camelCase")]
    DisbandUnit { unit: u32 },
    #[serde(rename_all = "camelCase")]
    SwitchBuildings { buildings: Vec<u32>, on: bool },
    /// So many lots of each good, bought above zero and sold below.
    #[serde(rename_all = "camelCase")]
    Trade {
        #[serde(deserialize_with = "read_lots")]
        lots: Lots,
    },
    /// These, one after the other, and nothing else.
    #[serde(rename_all = "camelCase")]
    Research { queue: Vec<String> },
    /// The option is one's ID.
    #[serde(rename_all = "camelCase")]
    AnswerEvent { event: u32, option: String },
}

/// Lots by the names the client knows the resources by.
fn read_lots<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Lots, D::Error> {
    BTreeMap::<String, i64>::deserialize(deserializer)?
        .into_iter()
        .map(|(name, lots)| {
            let resource = Resource::named(&name);
            resource
                .map(|resource| (resource, lots))
                .ok_or_else(|| D::Error::custom(format!("`{name}` is no resource")))
        })
        .collect()
}

impl From<CommandWire> for GameCommand {
    fn from(value: CommandWire) -> Self {
        match value {
            CommandWire::MoveUnit { unit, path } => Self::MoveUnit {
                unit: UnitId::from_index(unit as usize),
                path: path.into_iter().map(CubeCoords::from).collect(),
            },
            CommandWire::AttackUnit { unit, target } => Self::AttackUnit {
                unit: UnitId::from_index(unit as usize),
                target: UnitId::from_index(target as usize),
            },
            CommandWire::FoundSettlement { founder, name } => Self::FoundSettlement {
                founder: UnitId::from_index(founder as usize),
                name,
            },
            CommandWire::ConstructBuilding { template, tile } => Self::ConstructBuilding {
                template: SimulationID::new_abstract_id(&template),
                tile: tile.into(),
            },
            CommandWire::BuildOutpost { template, tile } => Self::BuildOutpost {
                template: SimulationID::new_abstract_id(&template),
                tile: tile.into(),
            },
            CommandWire::UpgradeBuilding { building } => Self::UpgradeBuilding {
                building: BuildingId::from_index(building as usize),
            },
            CommandWire::LayOutDistrict { settlement, tile } => Self::LayOutDistrict {
                settlement: SettlementId::from_index(settlement as usize),
                tile: tile.into(),
            },
            CommandWire::LayRoad { path } => Self::LayRoad {
                path: path.into_iter().map(CubeCoords::from).collect(),
            },
            CommandWire::DemolishBuilding { building } => Self::DemolishBuilding {
                building: BuildingId::from_index(building as usize),
            },
            CommandWire::UpgradeSettlement { settlement } => Self::UpgradeSettlement {
                settlement: SettlementId::from_index(settlement as usize),
            },
            CommandWire::RaiseUnit {
                settlement,
                template,
            } => Self::RaiseUnit {
                settlement: SettlementId::from_index(settlement as usize),
                template: SimulationID::new_abstract_id(&template),
            },
            CommandWire::ReplaceCompany { unit } => Self::ReplaceCompany {
                unit: UnitId::from_index(unit as usize),
            },
            CommandWire::DisbandUnit { unit } => Self::DisbandUnit {
                unit: UnitId::from_index(unit as usize),
            },
            CommandWire::SwitchBuildings { buildings, on } => Self::SwitchBuildings {
                buildings: buildings
                    .into_iter()
                    .map(|building| BuildingId::from_index(building as usize))
                    .collect(),
                on,
            },
            CommandWire::Trade { lots } => Self::Trade { lots },
            CommandWire::AnswerEvent { event, option } => Self::AnswerEvent { event, option },
            CommandWire::Research { queue } => Self::Research {
                queue: queue
                    .iter()
                    .map(|id| SimulationID::new_abstract_id(id))
                    .collect(),
            },
        }
    }
}

/// Why a command was refused.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectionWire {
    /// Machine-readable discriminator, for a client that wants to react to one in particular.
    pub kind: &'static str,
    /// Human-readable, straight from `CommandRejection`'s `Display`.
    pub message: String,
}

impl From<&CommandRejection> for RejectionWire {
    fn from(value: &CommandRejection) -> Self {
        let kind = match value {
            CommandRejection::GameOver => "gameOver",
            CommandRejection::Fallen => "fallen",
            CommandRejection::NotForRaiders => "notForRaiders",
            CommandRejection::NotYourTurn { .. } => "notYourTurn",
            CommandRejection::UnknownEntity(_) => "unknownEntity",
            CommandRejection::UnknownDefinition(_) => "unknownDefinition",
            CommandRejection::NotYours(_) => "notYours",
            CommandRejection::OutOfCharge(_) => "outOfCharge",
            CommandRejection::IllegalMove { .. } => "illegalMove",
            CommandRejection::TileOccupied => "tileOccupied",
            CommandRejection::NameRefused(_) => "nameRefused",
            CommandRejection::InsufficientResources { .. } => "insufficientResources",
            CommandRejection::IllegalPlacement { .. } => "illegalPlacement",
            CommandRejection::MissingDeposit { .. } => "missingDeposit",
            CommandRejection::NoSettlement => "noSettlement",
            CommandRejection::AtMaxLevel => "atMaxLevel",
            CommandRejection::Locked { .. } => "locked",
            CommandRejection::WorksUnderWay => "worksUnderWay",
            CommandRejection::TooFewPeople { .. } => "tooFewPeople",
            CommandRejection::NoDistrict => "noDistrict",
            CommandRejection::DistrictRefused(_) => "districtRefused",
            CommandRejection::OutpostRefused(_) => "outpostRefused",
            CommandRejection::UnitRefused(_) => "unitRefused",
            CommandRejection::AttackRefused(_) => "attackRefused",
            CommandRejection::RaidRefused(_) => "raidRefused",
            CommandRejection::ReplacementRefused(_) => "replacementRefused",
            CommandRejection::TradeRefused(_) => "tradeRefused",
            CommandRejection::ResearchRefused(_) => "researchRefused",
            CommandRejection::AnswerRefused(_) => "answerRefused",
            CommandRejection::DependedOn => "dependedOn",
            CommandRejection::NotImplemented(_) => "notImplemented",
        };
        Self {
            kind,
            message: value.to_string(),
        }
    }
}

/// Why a turn did not begin, like `TurnRefusal` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TurnRefusalWire {
    GameOver {
        message: String,
    },
    #[serde(rename_all = "camelCase")]
    GridShort {
        /// The buildings that would go without electricity: switched off, the turn can end.
        buildings: Vec<u32>,
        /// Human-readable, straight from `TurnRefusal`'s `Display`.
        message: String,
    },
    EventsWaiting {
        /// The numbers of those to answer: then the turn can end.
        events: Vec<u32>,
        message: String,
    },
}

impl From<&TurnRefusal> for TurnRefusalWire {
    fn from(value: &TurnRefusal) -> Self {
        match value {
            TurnRefusal::GameOver => Self::GameOver {
                message: value.to_string(),
            },
            TurnRefusal::GridShort { buildings } => Self::GridShort {
                buildings: buildings.iter().map(|building| building.raw()).collect(),
                message: value.to_string(),
            },
            TurnRefusal::EventsWaiting { events } => Self::EventsWaiting {
                events: events.clone(),
                message: value.to_string(),
            },
        }
    }
}

/// One of the two in a fight, like `combat::Side` in the `core` crate.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideWire {
    pub unit: u32,
    pub nation: u16,
    pub tile: u32,
    pub lost: u8,
    pub suppressed: u8,
    pub destroyed: bool,
}

impl From<&Side> for SideWire {
    fn from(side: &Side) -> Self {
        Self {
            unit: side.unit.raw(),
            nation: side.nation.raw(),
            tile: side.tile,
            lost: side.lost,
            suppressed: side.suppressed,
            destroyed: side.destroyed,
        }
    }
}

/// An event, as the client reads it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EventWire {
    #[serde(rename_all = "camelCase")]
    TurnStarted {
        turn: u32,
    },
    #[serde(rename_all = "camelCase")]
    Log {
        nation: Option<u16>,
        message: String,
    },
    #[serde(rename_all = "camelCase")]
    UnitMoved {
        unit: u32,
        from: u32,
        to: u32,
    },
    #[serde(rename_all = "camelCase")]
    UnitAttacked {
        odds: i8,
        attacker: SideWire,
        defender: SideWire,
        /// The tile the defender fell back to.
        fell_back: Option<u32>,
        cornered: bool,
        again: bool,
    },
    #[serde(rename_all = "camelCase")]
    UnitStarved {
        nation: u16,
        unit: u32,
        tile: u32,
        lost: u8,
    },
    #[serde(rename_all = "camelCase")]
    UnitDestroyed {
        unit: u32,
        nation: u16,
        tile: u32,
    },
    #[serde(rename_all = "camelCase")]
    RaisingStarted {
        nation: u16,
        settlement: u32,
    },
    #[serde(rename_all = "camelCase")]
    UnitRaised {
        nation: u16,
        unit: u32,
        settlement: u32,
    },
    #[serde(rename_all = "camelCase")]
    CompanyReplaced {
        nation: u16,
        unit: u32,
        settlement: u32,
    },
    /// A unit is in another tier of experience: it `rose` to it, or fell back to it.
    #[serde(rename_all = "camelCase")]
    TierReached {
        nation: u16,
        unit: u32,
        tile: u32,
        tier: String,
        rose: bool,
    },
    #[serde(rename_all = "camelCase")]
    UnitUnpaid {
        nation: u16,
        unit: u32,
    },
    #[serde(rename_all = "camelCase")]
    UnitDisbanded {
        nation: u16,
        unit: u32,
    },
    #[serde(rename_all = "camelCase")]
    SettlementFounded {
        settlement: u32,
        nation: u16,
        tile: u32,
    },
    #[serde(rename_all = "camelCase")]
    ConstructionStarted {
        nation: u16,
        building: u32,
        /// None for an outpost.
        settlement: Option<u32>,
    },
    #[serde(rename_all = "camelCase")]
    UpgradeStarted {
        nation: u16,
        building: u32,
        level: u8,
    },
    #[serde(rename_all = "camelCase")]
    BuildingCompleted {
        nation: u16,
        building: u32,
        level: u8,
    },
    #[serde(rename_all = "camelCase")]
    BuildingHalted {
        nation: u16,
        building: u32,
        /// `"unpaid"` or `"unpowered"`.
        cause: &'static str,
    },
    #[serde(rename_all = "camelCase")]
    OutpostCutOff {
        nation: u16,
        building: u32,
    },
    #[serde(rename_all = "camelCase")]
    OutpostResupplied {
        nation: u16,
        building: u32,
    },
    #[serde(rename_all = "camelCase")]
    SettlementTaken {
        nation: u16,
        /// The nation that had it.
        from: u16,
        settlement: u32,
        tile: u32,
        /// How many of its people are gone.
        left: u32,
    },
    #[serde(rename_all = "camelCase")]
    OutpostTaken {
        nation: u16,
        from: u16,
        building: u32,
        tile: u32,
    },
    #[serde(rename_all = "camelCase")]
    LairFounded {
        nation: u16,
        from: u16,
        /// On which side of its capital: see `Bearing` in the `core` crate.
        side: Option<&'static str>,
    },
    #[serde(rename_all = "camelCase")]
    RaidGathering {
        nation: u16,
        from: u16,
        /// The settlement or the outpost it is after.
        target: u32,
        /// Where it comes from, seen from there.
        side: &'static str,
        /// How many turns it sets out in.
        turns: u16,
    },
    #[serde(rename_all = "camelCase")]
    RaidOver {
        nation: u16,
        from: u16,
        beaten: bool,
    },
    #[serde(rename_all = "camelCase")]
    SettlementSacked {
        nation: u16,
        from: u16,
        settlement: u32,
        tile: u32,
        stolen: BTreeMap<&'static str, ResourceQuantity>,
        left: u32,
        razed: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    OutpostRazed {
        nation: u16,
        from: u16,
        building: u32,
        tile: u32,
    },
    #[serde(rename_all = "camelCase")]
    LairCleared {
        nation: u16,
        from: u16,
        building: u32,
        tile: u32,
        level: u8,
        came: Vec<ConsequenceWire>,
    },
    NationFell {
        nation: u16,
        /// The nation that took its last settlement.
        by: u16,
    },
    /// Told to the nation it is about alone.
    TechnologyDiscovered {
        nation: u16,
        technology: String,
    },
    /// Told to the nation it happened to alone, like its answer.
    IncidentRaised {
        nation: u16,
        number: u32,
        title: String,
    },
    IncidentAnswered {
        nation: u16,
        number: u32,
        title: String,
        option: String,
        /// What came of it, of each chance what was drawn.
        came: Vec<ConsequenceWire>,
    },
    GameWon {
        nation: u16,
    },
    #[serde(rename_all = "camelCase")]
    BuildingDemolished {
        nation: u16,
        building: u32,
    },
    #[serde(rename_all = "camelCase")]
    SettlementUpgradeStarted {
        nation: u16,
        settlement: u32,
        /// Discriminant of `SettlementStage`, like `stage` below.
        stage: u8,
    },
    #[serde(rename_all = "camelCase")]
    SettlementUpgraded {
        nation: u16,
        settlement: u32,
        stage: u8,
    },
    #[serde(rename_all = "camelCase")]
    SettlementDark {
        nation: u16,
        settlement: u32,
    },
    #[serde(rename_all = "camelCase")]
    FamineStarted {
        nation: u16,
        settlement: u32,
    },
    #[serde(rename_all = "camelCase")]
    DepositExhausted {
        nation: u16,
        deposit: u32,
    },
    #[serde(rename_all = "camelCase")]
    ResourceShortage {
        nation: u16,
        resource: &'static str,
    },
    #[serde(rename_all = "camelCase")]
    CommandRejected {
        nation: u16,
        reason: String,
    },
    #[serde(rename_all = "camelCase")]
    ControllerLog {
        nation: u16,
        controller: String,
        message: String,
    },
}

impl From<&GameEvent> for EventWire {
    fn from(value: &GameEvent) -> Self {
        match value {
            GameEvent::TurnStarted { turn } => Self::TurnStarted { turn: *turn },
            GameEvent::Log { nation, message } => Self::Log {
                nation: nation.map(|nation| nation.raw()),
                message: message.clone(),
            },
            GameEvent::UnitMoved { unit, from, to } => Self::UnitMoved {
                unit: unit.raw(),
                from: *from,
                to: *to,
            },
            GameEvent::UnitAttacked(fight) => Self::UnitAttacked {
                odds: fight.odds,
                attacker: (&fight.attacker).into(),
                defender: (&fight.defender).into(),
                fell_back: fight.fell_back,
                cornered: fight.cornered,
                again: fight.again,
            },
            GameEvent::UnitStarved {
                nation,
                unit,
                tile,
                lost,
            } => Self::UnitStarved {
                nation: nation.raw(),
                unit: unit.raw(),
                tile: *tile,
                lost: *lost,
            },
            GameEvent::UnitDestroyed { unit, nation, tile } => Self::UnitDestroyed {
                unit: unit.raw(),
                nation: nation.raw(),
                tile: *tile,
            },
            GameEvent::RaisingStarted { nation, settlement } => Self::RaisingStarted {
                nation: nation.raw(),
                settlement: settlement.raw(),
            },
            GameEvent::UnitRaised {
                nation,
                unit,
                settlement,
            } => Self::UnitRaised {
                nation: nation.raw(),
                unit: unit.raw(),
                settlement: settlement.raw(),
            },
            GameEvent::CompanyReplaced {
                nation,
                unit,
                settlement,
            } => Self::CompanyReplaced {
                nation: nation.raw(),
                unit: unit.raw(),
                settlement: settlement.raw(),
            },
            GameEvent::TierReached {
                nation,
                unit,
                tile,
                tier,
                rose,
            } => Self::TierReached {
                nation: nation.raw(),
                unit: unit.raw(),
                tile: *tile,
                tier: tier.clone(),
                rose: *rose,
            },
            GameEvent::UnitUnpaid { nation, unit } => Self::UnitUnpaid {
                nation: nation.raw(),
                unit: unit.raw(),
            },
            GameEvent::UnitDisbanded { nation, unit } => Self::UnitDisbanded {
                nation: nation.raw(),
                unit: unit.raw(),
            },
            GameEvent::SettlementFounded {
                settlement,
                nation,
                tile,
            } => Self::SettlementFounded {
                settlement: settlement.raw(),
                nation: nation.raw(),
                tile: *tile,
            },
            GameEvent::ConstructionStarted {
                nation,
                building,
                settlement,
            } => Self::ConstructionStarted {
                nation: nation.raw(),
                building: building.raw(),
                settlement: settlement.map(|id| id.raw()),
            },
            GameEvent::UpgradeStarted {
                nation,
                building,
                level,
            } => Self::UpgradeStarted {
                nation: nation.raw(),
                building: building.raw(),
                level: *level,
            },
            GameEvent::BuildingCompleted {
                nation,
                building,
                level,
            } => Self::BuildingCompleted {
                nation: nation.raw(),
                building: building.raw(),
                level: *level,
            },
            GameEvent::BuildingHalted {
                nation,
                building,
                cause,
            } => Self::BuildingHalted {
                nation: nation.raw(),
                building: building.raw(),
                cause: match cause {
                    HaltCause::Unpaid => "unpaid",
                    HaltCause::Unpowered => "unpowered",
                },
            },
            GameEvent::OutpostCutOff { nation, building } => Self::OutpostCutOff {
                nation: nation.raw(),
                building: building.raw(),
            },
            GameEvent::OutpostResupplied { nation, building } => Self::OutpostResupplied {
                nation: nation.raw(),
                building: building.raw(),
            },
            GameEvent::SettlementTaken {
                nation,
                from,
                settlement,
                tile,
                left,
            } => Self::SettlementTaken {
                nation: nation.raw(),
                from: from.raw(),
                settlement: settlement.raw(),
                tile: *tile,
                left: *left,
            },
            GameEvent::OutpostTaken {
                nation,
                from,
                building,
                tile,
            } => Self::OutpostTaken {
                nation: nation.raw(),
                from: from.raw(),
                building: building.raw(),
                tile: *tile,
            },
            GameEvent::LairFounded {
                nation, from, side, ..
            } => Self::LairFounded {
                nation: nation.raw(),
                from: from.raw(),
                side: side.map(|side| side.name()),
            },
            GameEvent::RaidGathering {
                nation,
                from,
                target,
                side,
                turns,
            } => Self::RaidGathering {
                nation: nation.raw(),
                from: from.raw(),
                target: *target,
                side: side.name(),
                turns: *turns,
            },
            GameEvent::RaidOver {
                nation,
                from,
                beaten,
            } => Self::RaidOver {
                nation: nation.raw(),
                from: from.raw(),
                beaten: *beaten,
            },
            GameEvent::SettlementSacked {
                nation,
                from,
                settlement,
                tile,
                stolen,
                left,
                razed,
            } => Self::SettlementSacked {
                nation: nation.raw(),
                from: from.raw(),
                settlement: settlement.raw(),
                tile: *tile,
                stolen: named(stolen),
                left: *left,
                razed: razed.iter().map(|id| id.to_string()).collect(),
            },
            GameEvent::OutpostRazed {
                nation,
                from,
                building,
                tile,
            } => Self::OutpostRazed {
                nation: nation.raw(),
                from: from.raw(),
                building: building.raw(),
                tile: *tile,
            },
            GameEvent::LairCleared {
                nation,
                from,
                building,
                tile,
                level,
                came,
            } => Self::LairCleared {
                nation: nation.raw(),
                from: from.raw(),
                building: building.raw(),
                tile: *tile,
                level: *level,
                came: consequences_of(came),
            },
            GameEvent::NationFell { nation, by } => Self::NationFell {
                nation: nation.raw(),
                by: by.raw(),
            },
            GameEvent::TechnologyDiscovered { nation, technology } => Self::TechnologyDiscovered {
                nation: nation.raw(),
                technology: technology.name().to_string(),
            },
            GameEvent::IncidentRaised {
                nation,
                number,
                title,
            } => Self::IncidentRaised {
                nation: nation.raw(),
                number: *number,
                title: title.clone(),
            },
            GameEvent::IncidentAnswered {
                nation,
                number,
                title,
                option,
                came,
            } => Self::IncidentAnswered {
                nation: nation.raw(),
                number: *number,
                title: title.clone(),
                option: option.clone(),
                came: consequences_of(&consequences::told(came)),
            },
            GameEvent::GameWon { nation } => Self::GameWon {
                nation: nation.raw(),
            },
            GameEvent::BuildingDemolished { nation, building } => Self::BuildingDemolished {
                nation: nation.raw(),
                building: building.raw(),
            },
            GameEvent::FamineStarted { nation, settlement } => Self::FamineStarted {
                nation: nation.raw(),
                settlement: settlement.raw(),
            },
            GameEvent::SettlementUpgradeStarted {
                nation,
                settlement,
                stage,
            } => Self::SettlementUpgradeStarted {
                nation: nation.raw(),
                settlement: settlement.raw(),
                stage: *stage as u8,
            },
            GameEvent::SettlementUpgraded {
                nation,
                settlement,
                stage,
            } => Self::SettlementUpgraded {
                nation: nation.raw(),
                settlement: settlement.raw(),
                stage: *stage as u8,
            },
            GameEvent::SettlementDark { nation, settlement } => Self::SettlementDark {
                nation: nation.raw(),
                settlement: settlement.raw(),
            },
            GameEvent::DepositExhausted { nation, deposit } => Self::DepositExhausted {
                nation: nation.raw(),
                deposit: deposit.raw(),
            },
            GameEvent::ResourceShortage { nation, resource } => Self::ResourceShortage {
                nation: nation.raw(),
                resource: resource.name(),
            },
            GameEvent::CommandRejected { nation, reason } => Self::CommandRejected {
                nation: nation.raw(),
                reason: reason.clone(),
            },
            GameEvent::ControllerLog {
                nation,
                controller,
                message,
            } => Self::ControllerLog {
                nation: nation.raw(),
                controller: controller.clone(),
                message: message.clone(),
            },
        }
    }
}

/// The small, irregular half of a projection: everything that is not a buffer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaWire {
    /// Exact below 2^53, which no playthrough will reach: a `BigInt` here would buy nothing and
    /// cost every comparison on the client side.
    pub version: f64,
    pub turn: u32,
    pub viewer: u16,
    /// Whether the whole map is shown, as the debug menu asks for.
    pub whole_map: bool,
    pub active_nation: u16,
    pub nations: Vec<NationWire>,
    /// Those of the `settlementIds` buffers.
    pub settlements: Vec<SettlementWire>,
    /// The lairs of raiders' the viewer knows of.
    pub lairs: Vec<LairWire>,
    /// What the `buildingKinds` buffers index into.
    pub building_templates: Vec<BuildingTemplateWire>,
    /// What the `unitKinds` buffers index into.
    pub unit_templates: Vec<UnitTemplateWire>,
    /// What the `unitTiers` buffers index into: nothing in a scenario without experience.
    pub tiers: Vec<TierWire>,
    /// What there is to research, in the order the scenario defines it: nothing in one without research.
    pub technologies: Vec<TechnologyWire>,
    /// What the client says of the rules of combat; `null` in a scenario without any.
    pub combat: Option<CombatWire>,
    /// How the game ended; `null` while it goes on.
    pub outcome: Option<OutcomeWire>,
    /// What there is to alert the viewer to, in the order its scripts raised them.
    pub alerts: Vec<AlertWire>,
    /// What the alerts scripts printed, and the errors they stopped on.
    pub alerts_log: Vec<String>,
}

/// How a game ended, like `Outcome` in the `core` crate.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct OutcomeWire {
    /// The only nation still standing.
    pub winner: u16,
    pub turn: u32,
}

/// Something worth the player's attention, like `Alert` in the `scripting` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertWire {
    pub id: String,
    pub level: &'static str,
    /// One of the client's icons, by name.
    pub icon: String,
    pub title: String,
    pub figure: Option<String>,
    pub text: Option<String>,
    pub rows: Vec<AlertRowWire>,
    pub opens: Vec<AlertPlaceWire>,
}

/// A line of an alert's details, like `AlertRow` in the `scripting` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertRowWire {
    pub subject: AlertSubjectWire,
    pub note: Option<String>,
    pub figure: Option<AlertFigureWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AlertSubjectWire {
    Settlement {
        settlement: u32,
    },
    Building {
        building: u32,
    },
    /// By its template's type, and where it was.
    Division {
        division: String,
        col: i16,
        row: i16,
    },
    Text {
        text: String,
    },
}

/// Exact below 2^53, like `MetaWire::version`: past any figure of the game's.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AlertFigureWire {
    Amount { value: i64, of: Option<i64> },
    Change { change: i64 },
}

/// Where an alert leads, like `AlertPlace` in the `scripting` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AlertPlaceWire {
    Panel { panel: &'static str },
    Settlement { settlement: u32, page: &'static str },
    Unit { unit: u32 },
    Tile { col: i16, row: i16 },
}

impl From<&Alert> for AlertWire {
    fn from(value: &Alert) -> Self {
        Self {
            id: value.id.clone(),
            level: match value.level {
                AlertLevel::Critical => "critical",
                AlertLevel::Warning => "warning",
                AlertLevel::Notice => "notice",
            },
            icon: value.icon.clone(),
            title: value.title.clone(),
            figure: value.figure.clone(),
            text: value.text.clone(),
            rows: value.rows.iter().map(AlertRowWire::from).collect(),
            opens: value.opens.iter().map(AlertPlaceWire::from).collect(),
        }
    }
}

impl From<&AlertRow> for AlertRowWire {
    fn from(value: &AlertRow) -> Self {
        Self {
            subject: match &value.subject {
                AlertSubject::Settlement(id) => AlertSubjectWire::Settlement {
                    settlement: id.raw(),
                },
                AlertSubject::Building(id) => AlertSubjectWire::Building { building: id.raw() },
                AlertSubject::Division { kind, tile } => {
                    let tile = OffsetCoords::from(*tile);
                    AlertSubjectWire::Division {
                        division: kind.clone(),
                        col: tile.col(),
                        row: tile.row(),
                    }
                }
                AlertSubject::Text(text) => AlertSubjectWire::Text { text: text.clone() },
            },
            note: value.note.clone(),
            figure: value.figure.map(|figure| match figure {
                AlertFigure::Amount { value, of } => AlertFigureWire::Amount { value, of },
                AlertFigure::Change(change) => AlertFigureWire::Change { change },
            }),
        }
    }
}

impl From<&AlertPlace> for AlertPlaceWire {
    fn from(value: &AlertPlace) -> Self {
        match *value {
            AlertPlace::Panel(panel) => Self::Panel {
                panel: match panel {
                    AlertPanel::Electricity => "electricity",
                    AlertPanel::Research => "research",
                },
            },
            AlertPlace::Unit(unit) => Self::Unit { unit: unit.raw() },
            AlertPlace::Tile(tile) => {
                let tile = OffsetCoords::from(tile);
                Self::Tile {
                    col: tile.col(),
                    row: tile.row(),
                }
            }
            AlertPlace::Settlement { settlement, page } => Self::Settlement {
                settlement: settlement.raw(),
                page: match page {
                    SettlementPage::Districts => "districts",
                    SettlementPage::Balance => "balance",
                    SettlementPage::People => "people",
                    SettlementPage::Divisions => "divisions",
                    SettlementPage::Mayor => "mayor",
                },
            },
        }
    }
}

/// A building template, like `projection::BuildingTemplateMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingTemplateWire {
    /// What `constructBuilding` names it by.
    pub id: String,
    pub r#type: String,
    /// The resource it extracts from the deposit it stands on, if any.
    pub deposit: Option<&'static str>,
    /// The `id` of the outposts it stands beside: `null` for one that goes with none.
    pub beside: Option<String>,
    /// Whether it is a lair of raiders', which nobody orders.
    pub lair: bool,
    pub levels: Vec<BuildingLevelWire>,
}

/// A level of a building template, like `buildings::BuildingLevel` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingLevelWire {
    /// What the client draws the level with: a key into its art.
    pub sprite: String,
    /// What reaching the level costs: the construction for the first, an upgrade above.
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    pub turns: u16,
    /// Per turn, while it works at this level.
    pub maintenance: BTreeMap<&'static str, ResourceQuantity>,
    pub production: BTreeMap<&'static str, ResourceQuantity>,
    /// The people it houses while it works at this level.
    pub housing: u32,
    /// What its nation has more room for while it works at this level.
    pub stores: BTreeMap<&'static str, ResourceQuantity>,
    /// What an outpost does at this level; none for any other building.
    pub outpost: Option<OutpostLevelWire>,
}

/// What an outpost does while it works, like `outposts::OutpostLevel` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutpostLevelWire {
    /// How far it carries supply on, in movement points.
    pub supply: Option<u8>,
    pub sight: u8,
    pub opens_land: bool,
    pub stops_rivals: bool,
    /// By how much it lowers the odds of attacking a unit of its nation's on it.
    pub shelters: u8,
}

/// Figures by the names the client knows the resources by, as on the rest of the wire.
pub fn named<T: Copy>(figures: &BTreeMap<Resource, T>) -> BTreeMap<&'static str, T> {
    figures
        .iter()
        .map(|(&resource, &amount)| (resource.name(), amount))
        .collect()
}

impl From<&BuildingTemplateMeta> for BuildingTemplateWire {
    fn from(value: &BuildingTemplateMeta) -> Self {
        Self {
            id: value.id.clone(),
            r#type: value.r#type.clone(),
            deposit: value.deposit.map(Resource::name),
            beside: value.beside.clone(),
            lair: value.lair,
            levels: value
                .levels
                .iter()
                .map(|level| BuildingLevelWire {
                    sprite: level.sprite.clone(),
                    cost: named(&level.cost),
                    turns: level.turns,
                    maintenance: named(&level.maintenance),
                    production: named(&level.production),
                    housing: level.housing,
                    stores: named(&level.stores),
                    outpost: level.outpost.map(OutpostLevelWire::from),
                })
                .collect(),
        }
    }
}

impl From<OutpostLevel> for OutpostLevelWire {
    fn from(value: OutpostLevel) -> Self {
        Self {
            supply: value.supply,
            sight: value.sight,
            opens_land: value.opens,
            stops_rivals: value.stops_rivals,
            shelters: value.shelters,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitTemplateWire {
    /// What an order to raise one names it by.
    pub id: String,
    pub r#type: String,
    pub movement: u8,
    pub sight: u8,
    /// Companies a unit is recruited with.
    pub companies: u8,
    /// What each of them counts for, when it attacks and when it is attacked.
    pub attack: u8,
    pub defence: u8,
    pub armored: bool,
    /// Whether it gets over mountains.
    pub climbs: bool,
    /// What one takes every turn.
    pub upkeep: BTreeMap<&'static str, ResourceQuantity>,
    /// What raising one asks: `null` for one no settlement raises.
    pub recruitment: Option<RecruitmentWire>,
}

/// A tier of experience, like `experience::Tier` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TierWire {
    /// What an event names it by.
    pub id: String,
    pub name: String,
    /// The experience it starts from.
    pub from: u32,
    /// How many chevrons tell it on the map.
    pub chevrons: u8,
    pub bonuses: BonusesWire,
}

/// What a tier gives, on top of a unit's own figures and nothing of the tiers before it, like `experience::Bonuses`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BonusesWire {
    pub attack: u8,
    pub defence: u8,
    pub recovery: u8,
    pub movement: u8,
    pub sight: u8,
    pub overruns: u8,
    pub digs_in_at_once: bool,
    /// The turns later each effect of being out of supply comes, like those of `CombatWire`.
    pub no_attack: u8,
    pub suppressed: u8,
    pub losing: u8,
}

impl From<&Tier> for TierWire {
    fn from(value: &Tier) -> Self {
        let given = value.bonuses;
        Self {
            id: value.id.clone(),
            name: value.name.clone(),
            from: value.from,
            chevrons: value.chevrons,
            bonuses: BonusesWire {
                attack: given.attack,
                defence: given.defence,
                recovery: given.recovery,
                movement: given.movement,
                sight: given.sight,
                overruns: given.overruns,
                digs_in_at_once: given.digs_in_at_once,
                no_attack: given.shortage.no_attack,
                suppressed: given.shortage.suppressed,
                losing: given.shortage.losing,
            },
        }
    }
}

/// What raising a unit asks of a settlement, like `military::Recruitment` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecruitmentWire {
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    pub people: u32,
    pub turns: u16,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NationWire {
    pub id: u16,
    pub name: String,
    /// Which side of raiders it is, "bandits" for instance: `null` for a nation that plays to win.
    pub raiders: Option<String>,
    /// The settlement it rules from: `null` until the viewer knows of it.
    pub capital: Option<u32>,
    /// `null` while it stands.
    pub fallen: Option<FallWire>,
    pub resources: Vec<ResourceWire>,
    /// The viewer's only, like the resources: `null` for a rival.
    pub grid: Option<GridWire>,
    pub district_offers: Vec<DistrictOfferWire>,
    /// The viewer's only, likewise.
    pub outposts: Option<OutpostsWire>,
    /// The viewer's only, likewise.
    pub payroll: Option<PayrollWire>,
    /// The viewer's only, likewise, and `null` in a scenario without roads to lay.
    pub roads: Option<RoadsWire>,
    /// The viewer's only, likewise, and `null` in a scenario without one.
    pub market: Option<MarketWire>,
    /// The viewer's only, likewise, and `null` in a scenario without any.
    pub research: Option<ResearchWire>,
    /// The events that wait for its answer, the oldest first: the viewer's only, likewise.
    pub waiting: Vec<WaitingWire>,
    /// What events left to move its figures for a while: the viewer's only, likewise.
    pub lasting: Vec<LastingWire>,
    /// The raids there are against it: the viewer's only, likewise.
    pub raids: Vec<RaidWire>,
    /// The raiders that leave it alone, each for how many turns still, this one included: the viewer's only, likewise.
    pub truces: BTreeMap<u16, u32>,
}

/// A raid on the viewer, like `projection::RaidMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidWire {
    /// The raiders it is of.
    pub from: u16,
    /// The tile of the settlement or the outpost it is after.
    pub target: u32,
    /// Where it comes from, seen from there: see `Bearing` in the `core` crate.
    pub side: &'static str,
    /// How many turns it sets out in: none once it has.
    pub sets_out_in: u32,
    /// The tile of its lair, `null` unless the viewer knows of one there.
    pub lair: Option<u32>,
    /// How many raiders it counts, `null` unless they gather in sight.
    pub count: Option<u32>,
}

impl From<&RaidMeta> for RaidWire {
    fn from(value: &RaidMeta) -> Self {
        Self {
            from: value.from,
            target: value.target,
            side: value.side.name(),
            sets_out_in: value.sets_out_in,
            lair: value.lair,
            count: value.count,
        }
    }
}

/// A lair of raiders', like `projection::LairMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
pub struct LairWire {
    /// One of the `buildingIds` buffers.
    pub building: u32,
    /// How many raiders it sends at once, at most.
    pub sends: u8,
    /// What the viewer would find there.
    pub finds: Vec<ConsequenceWire>,
    /// What goes on there: `null` while it is out of sight.
    pub seen: Option<SeenLairWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenLairWire {
    pub strength: u32,
    /// The most strength it keeps.
    pub keeps: u32,
    /// The turns before it rises a level: `null` for one that stays at its own.
    pub rises_in: Option<u16>,
    /// The raiders that stay around it, by the ID of their template.
    pub guards: BTreeMap<String, u32>,
    /// What its raiders stole: already counted in what the viewer `finds`, as far as there is room.
    pub loot: BTreeMap<&'static str, ResourceQuantity>,
}

impl From<&LairMeta> for LairWire {
    fn from(value: &LairMeta) -> Self {
        Self {
            building: value.building,
            sends: value.sends,
            finds: consequences_of(&value.finds),
            seen: value.seen.as_ref().map(|seen| SeenLairWire {
                strength: seen.strength,
                keeps: seen.keeps,
                rises_in: seen.rises_in,
                guards: seen.guards.clone(),
                loot: named(&seen.loot),
            }),
        }
    }
}

/// An event that waits for an answer, like `incidents::Waiting` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingWire {
    pub number: u32,
    /// One of the client's icons, by name.
    pub icon: String,
    /// What it is about: one of them at most, and neither for the nation as a whole.
    pub settlement: Option<u32>,
    pub unit: Option<u32>,
    pub title: String,
    pub text: String,
    pub options: Vec<OptionWire>,
}

/// What can be made of an event, like `table::Choice` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionWire {
    pub id: String,
    pub text: String,
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    /// Why it cannot be chosen, whatever its cost; `null` when it can.
    pub closed: Option<String>,
    /// What it comes to as things stand: what answering with it does.
    pub does: Vec<ConsequenceWire>,
}

/// Something an event does, like `consequences::Consequence` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ConsequenceWire {
    /// `lost` is what there is no room for.
    Gain {
        resource: &'static str,
        amount: ResourceQuantity,
        lost: ResourceQuantity,
    },
    Lose {
        resource: &'static str,
        amount: ResourceQuantity,
    },
    People {
        settlement: u32,
        change: i32,
    },
    Lasting {
        /// `null` for all its nation has.
        settlement: Option<u32>,
        turns: u16,
        effects: Vec<EffectWire>,
    },
    Unit {
        template: String,
        settlement: u32,
    },
    Companies {
        unit: u32,
        change: i8,
    },
    ReplaceMayor {
        settlement: u32,
    },
    /// `lost` is what the nation has nothing to put into.
    Research {
        points: u32,
        lost: u32,
    },
    /// Raiders, by the name of their side, leave the nation alone for so many turns, and a lair of theirs gets
    /// `strength` out of it.
    Truce {
        raiders: String,
        turns: u16,
        strength: u32,
    },
    /// One or the other, the first so many times out of 100.
    Chance {
        percent: u8,
        then: Vec<ConsequenceWire>,
        otherwise: Vec<ConsequenceWire>,
    },
    /// There is something nobody knows.
    Unknown,
    Nothing,
    /// Another event, so many turns later: which one is not told.
    Follow {
        turns: u16,
    },
}

/// What moves figures for a while, like `consequences::Lasting` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastingWire {
    /// The event it comes of.
    pub title: String,
    /// `null` for all its nation has.
    pub settlement: Option<u32>,
    /// How many turns it still counts for, this one included.
    pub turns: u32,
    pub effects: Vec<EffectWire>,
}

/// What a nation knows and learns, like `projection::ResearchMeta` in the `core` crate. Points go to the
/// hundredth.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchWire {
    /// What its next turn gives.
    pub points: f64,
    /// The IDs of the technologies it knows.
    pub known: Vec<String>,
    /// The points it already put into others, by ID.
    pub progress: BTreeMap<String, f64>,
    /// The IDs of those it researches, one after the other.
    pub queue: Vec<String>,
    /// The points of its last turn that went to nothing.
    pub lost: f64,
}

/// Something to research, like `research::Technology` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechnologyWire {
    pub id: String,
    pub name: String,
    /// How far down the tree it is, from 1: after everything it needs.
    pub tier: u8,
    /// By their IDs.
    pub needs: Vec<String>,
    /// In points.
    pub cost: u32,
    pub unlocks: Vec<UnlockWire>,
    pub effects: Vec<EffectWire>,
}

/// What a technology lets a nation have, by the ID of its template.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum UnlockWire {
    Building { template: String, level: u8 },
    Unit { template: String },
}

/// How a nation fell, like `conquest::Fall` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
pub struct FallWire {
    pub turn: u32,
    /// Its last settlement, as it was called, and the nation that took it.
    pub seat: String,
    pub by: u16,
}

/// The market as a nation has it, like `market::Market` in the `core` crate. Rates, and how far they go, are
/// in thousandths of a usual price.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketWire {
    /// How far a lot moves the price of its good.
    pub step: u16,
    pub lowest: u16,
    pub highest: u16,
    pub goods: Vec<GoodWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodWire {
    pub resource: &'static str,
    /// How much of it changes hands at once, and what that usually costs and brings in.
    pub lot: ResourceQuantity,
    pub buy: ResourceQuantity,
    pub sell: ResourceQuantity,
    /// Where its price is now, and where each of the last turns left it, the oldest first.
    pub rate: u16,
    pub past: Vec<u16>,
    /// How much more of it the nation can take in.
    pub room: ResourceQuantity,
}

/// What a nation's units take of its next turn, like `projection::PayrollMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayrollWire {
    pub paid: BTreeMap<&'static str, ResourceQuantity>,
    /// The units that went unpaid the last turn, and those the next one leaves nothing for.
    pub unpaid: Vec<u32>,
    pub short: Vec<u32>,
}

/// The rules of combat a player is told as they are, like `combat::CombatRules` in the `core` crate: the tables
/// behind the odds only show in a forecast.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CombatWire {
    /// The companies fit to fight a unit takes to hold the ground around it.
    pub zone_companies: u8,
    /// The turns in a row without supply from which a unit cannot attack, from which none of its companies is fit
    /// to fight, and from which it loses `loses` of them a turn next to an enemy.
    pub no_attack: u8,
    pub suppressed: u8,
    pub losing: u8,
    pub loses: u8,
}

impl From<&CombatRules> for CombatWire {
    fn from(value: &CombatRules) -> Self {
        let shortage = value.shortage;
        Self {
            zone_companies: value.zone_companies,
            no_attack: shortage.no_attack,
            suppressed: shortage.suppressed,
            losing: shortage.losing,
            loses: shortage.loses,
        }
    }
}

/// What a unit of the viewer's can be ordered, besides going somewhere.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitOrdersWire {
    /// The enemies next to it, in sight.
    pub targets: Vec<TargetWire>,
    /// What it can take this turn by going there, by tile.
    pub prizes: Vec<PrizeWire>,
    pub replacement: ReplacementWire,
    /// What disbanding it gives back, as far as there is room.
    pub returned: BTreeMap<&'static str, ResourceQuantity>,
}

/// An enemy a unit has within reach: what would come of attacking it, or why it cannot be.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetWire {
    pub unit: u32,
    pub forecast: Option<ForecastWire>,
    pub refusal: Option<&'static str>,
}

/// Something of a rival's a unit can take, like `conquest::Prize` in the `core` crate: what would become of it,
/// or why it cannot be.
#[derive(Clone, Debug, Serialize)]
pub struct PrizeWire {
    pub tile: u32,
    /// The settlement, or else the outpost, or the lair of raiders'.
    pub settlement: Option<u32>,
    pub outpost: Option<u32>,
    pub lair: Option<u32>,
    pub aftermath: Option<AftermathWire>,
    pub refusal: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct AftermathWire {
    /// Out of 100 of its people.
    pub leaving: u8,
    /// Whether its buildings go with it.
    pub razed: bool,
}

impl From<Prize> for PrizeWire {
    fn from(value: Prize) -> Self {
        let (settlement, outpost, lair) = match value.of {
            PrizeOf::Settlement(id) => (Some(id.raw()), None, None),
            PrizeOf::Outpost(id) => (None, Some(id.raw()), None),
            PrizeOf::Lair(id) => (None, None, Some(id.raw())),
        };
        let (aftermath, refusal) = match value.terms {
            Ok(aftermath) => (Some(aftermath), None),
            Err(refusal) => (None, Some(refusal.to_string())),
        };
        Self {
            tile: value.tile,
            settlement,
            outpost,
            lair,
            aftermath: aftermath.map(|aftermath| AftermathWire {
                leaving: aftermath.leaving,
                razed: aftermath.buildings == BuildingsFate::Razed,
            }),
            refusal,
        }
    }
}

/// Like `combat::Forecast` in the `core` crate. Every chance is in percent.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastWire {
    pub odds: i8,
    pub factors: Vec<FactorWire>,
    pub attack: u16,
    pub defence: u16,
    pub attacker_loses: Vec<ChanceWire>,
    pub defender_loses: Vec<ChanceWire>,
    pub destroyed: u8,
    pub falls_back: u8,
    pub overruns: u8,
    pub worn: u8,
    pub cornered: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct FactorWire {
    /// `Factor::name`.
    pub factor: &'static str,
    pub shift: i8,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChanceWire {
    pub companies: u8,
    pub percent: u8,
}

/// Replacing one of the companies a unit lost: what that takes, or why it cannot be.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ReplacementWire {
    /// It has all of them.
    NoneLost,
    /// Its cost aside, which the client compares with what the nation holds.
    Offered {
        cost: BTreeMap<&'static str, ResourceQuantity>,
        people: u32,
        /// The settlement they leave.
        settlement: u32,
        /// What the unit has learned, as it would be with them.
        experience: u32,
    },
    Refused {
        reason: &'static str,
    },
}

impl From<Forecast> for ForecastWire {
    fn from(value: Forecast) -> Self {
        let chances = |chances: Vec<Chance>| {
            let chances = chances.into_iter();
            chances
                .map(|Chance { companies, percent }| ChanceWire { companies, percent })
                .collect()
        };
        Self {
            odds: value.odds,
            factors: value
                .factors
                .into_iter()
                .map(|(factor, shift)| FactorWire {
                    factor: factor.name(),
                    shift,
                })
                .collect(),
            attack: value.attack,
            defence: value.defence,
            attacker_loses: chances(value.attacker_loses),
            defender_loses: chances(value.defender_loses),
            destroyed: value.destroyed,
            falls_back: value.falls_back,
            overruns: value.overruns,
            worn: value.worn,
            cornered: value.cornered,
        }
    }
}

impl From<(UnitId, Result<Forecast, AttackRefusal>)> for TargetWire {
    fn from((unit, told): (UnitId, Result<Forecast, AttackRefusal>)) -> Self {
        let (forecast, refusal) = match told {
            Ok(forecast) => (Some(forecast.into()), None),
            Err(refusal) => (None, Some(refusal.reason())),
        };
        Self {
            unit: unit.raw(),
            forecast,
            refusal,
        }
    }
}

impl From<Result<Replacement, ReplaceRefusal>> for ReplacementWire {
    fn from(value: Result<Replacement, ReplaceRefusal>) -> Self {
        match value {
            Ok(terms) => Self::Offered {
                cost: named(&terms.cost),
                people: terms.people,
                settlement: terms.from.raw(),
                experience: terms.experience,
            },
            Err(ReplaceRefusal::NoneLost) => Self::NoneLost,
            Err(refusal) => Self::Refused {
                reason: refusal.reason(),
            },
        }
    }
}

/// What laying roads asks, and those under way, like `projection::RoadsMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadsWire {
    /// What a tile costs on open plains.
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    /// How many times that it costs on hills, on ice or in a forest.
    pub rough: u16,
    pub tiles_per_turn: u8,
    pub works: Vec<RoadWorksWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadWorksWire {
    /// What is left to lay, from the tile the road has reached.
    pub path: Vec<u32>,
    /// The tile being worked on.
    pub front: u32,
    pub turns_left: u16,
    pub turns_total: u16,
}

/// The road the client asked the way of: a plan, or why there is none.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RoadRouteWire {
    /// Like `planning::RoadPlan` in the `core` crate.
    #[serde(rename_all = "camelCase")]
    Plan {
        path: Vec<u32>,
        tiles: u16,
        cost: BTreeMap<&'static str, ResourceQuantity>,
        turns: u16,
        walk_before: u32,
        walk_after: u32,
    },
    #[serde(rename_all = "camelCase")]
    Refused {
        reason: &'static str,
        /// The tile it is about, if it is about one.
        tile: Option<u32>,
    },
}

impl From<Result<RoadPlan, RoadRefusal>> for RoadRouteWire {
    fn from(value: Result<RoadPlan, RoadRefusal>) -> Self {
        match value {
            Ok(plan) => Self::Plan {
                cost: named(&plan.cost),
                path: plan.path,
                tiles: plan.tiles,
                turns: plan.turns,
                walk_before: plan.walk_before,
                walk_after: plan.walk_after,
            },
            Err(refusal) => Self::Refused {
                reason: refusal.reason(),
                tile: match refusal {
                    RoadRefusal::Ground { tile, .. } => Some(tile),
                    _ => None,
                },
            },
        }
    }
}

/// What a nation has out of its settlements, like `projection::OutpostsMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutpostsWire {
    /// What the next one costs on top of its template's price, or the `refusal` to have one more.
    pub surcharge: Option<BTreeMap<&'static str, ResourceQuantity>>,
    pub refusal: Option<String>,
    /// Those still being built included, and what stands beside them.
    pub buildings: Vec<BuildingShareWire>,
    /// The outpost each building beside one works with, by ID.
    pub hosts: BTreeMap<u32, u32>,
    /// Those out of supply, and the buildings that stop with them.
    pub cut_off: Vec<u32>,
    /// What each level of the outposts, and of what stands beside them, comes to for the nation, by the
    /// template's `id`: like `SettlementHoldingsWire::building_figures`, which has the others.
    pub building_figures: BTreeMap<String, Vec<BuildingFiguresWire>>,
}

/// A settlement the viewer knows of, like `projection::SettlementMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementWire {
    pub id: u32,
    pub name: String,
    /// The viewer's own only: `null` for a rival's.
    pub holdings: Option<SettlementHoldingsWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementHoldingsWire {
    pub level: SettlementLevelWire,
    /// What it can be raised to next: `null` at the last level.
    pub next_level: Option<SettlementLevelWire>,
    /// Turns the works raising it have left: zero without any, like `turns_total`.
    pub turns_left: u16,
    pub turns_total: u16,
    /// The unit it is raising: `null` when it raises none.
    pub raising: Option<RaisingWire>,
    /// The people it can raise units out of: `null` at a level that raises none.
    pub recruits: Option<u32>,
    pub people: PeopleWire,
    /// Its districts, those being laid out included.
    pub districts: Vec<DistrictWire>,
    /// The most it can have, with its level and its people.
    pub most_districts: u8,
    /// The people it takes for one more: `null` when that takes its next level.
    pub more_districts_at: Option<u32>,
    /// What it takes itself next turn, its people and its buildings aside.
    pub own: BTreeMap<&'static str, i64>,
    /// Its buildings, those still being built included.
    pub buildings: Vec<BuildingShareWire>,
    /// Who runs it: `null` in a scenario without any mayors.
    pub mayor: Option<LeaderWire>,
    /// What each level of each building template comes to in it, by the template's `id`: what
    /// `MetaWire::building_templates` says before anything moves it.
    pub building_figures: BTreeMap<String, Vec<BuildingFiguresWire>>,
}

/// A unit a settlement is raising, like `projection::RaisingMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaisingWire {
    /// Its rank among `MetaWire::unit_templates`.
    pub kind: u8,
    pub turns_left: u16,
    pub turns_total: u16,
}

/// Who leads something, like `projection::LeaderMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderWire {
    /// What their portrait goes by, with their gender: nobody else ever has the same.
    pub number: u32,
    pub name: String,
    /// `woman` or `man`.
    pub gender: &'static str,
    pub traits: Vec<TraitWire>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraitWire {
    pub id: String,
    pub name: String,
    /// What it is about: `ability`, `personality`...
    pub kind: &'static str,
    pub effects: Vec<EffectWire>,
}

/// How something moves a figure of a settlement, like an entry of `effects::Effects` in the `core` crate:
/// by a share of itself, then by so many units.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectWire {
    /// Named as scenarios name it: `production`, `growth`...
    pub figure: &'static str,
    /// Which one, of a figure there are several of: a resource, or what works are for.
    pub of: Option<&'static str>,
    pub percent: i32,
    pub units: i32,
}

/// What a level of a building comes to in a settlement, like `buildings::BuildingFigures` in the `core`
/// crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingFiguresWire {
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    pub turns: u16,
    /// Per turn, to the hundredth: 5.5 are 5, then 6.
    pub maintenance: BTreeMap<&'static str, f64>,
    pub production: BTreeMap<&'static str, f64>,
    pub housing: u32,
    /// Only there for an outpost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outpost: Option<OutpostLevelWire>,
}

/// A level of a settlement's, like `settlements::SettlementLevel` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementLevelWire {
    /// Discriminant of `SettlementStage`.
    pub stage: u8,
    /// What being raised to it takes.
    pub people: u32,
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    pub turns: u16,
    /// What it gives: the people the settlement houses itself, and the most districts it can have.
    pub housing: u32,
    pub districts: DistrictCapWire,
    /// The electricity it draws each turn.
    pub electricity: ResourceQuantity,
    /// The people it keeps when it raises units: `null` for a level that raises none.
    pub recruits_above: Option<u32>,
}

/// The most districts a level takes, like `settlements::DistrictCap` in the `core` crate: `from`, and one
/// more for every `per` people beyond those the level takes, up to `to`.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictCapWire {
    pub from: u8,
    pub to: u8,
    pub per: u32,
}

/// The people of a settlement, like `projection::PeopleMeta` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeopleWire {
    pub count: u32,
    /// How many more there are next turn, or fewer.
    pub change: i32,
    /// What they want for, the most pressing first.
    pub wants: Vec<&'static str>,
    /// Whether they go unfed.
    pub starving: bool,
    pub housing: HousingWire,
    /// What they eat and drink, whether or not there is enough of it.
    pub meals: BTreeMap<&'static str, ResourceQuantity>,
    /// What they change of the turn: their taxes, less what they do eat and drink.
    pub changes: ChangesWire,
}

/// How many people a settlement houses, by what houses them.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HousingWire {
    pub level: u32,
    pub districts: u32,
    /// Those of its buildings at work.
    pub buildings: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictWire {
    /// Row-major index of its tile.
    pub tile: u32,
    /// Zero once it is laid out, like `turns_total`.
    pub turns_left: u16,
    pub turns_total: u16,
}

/// What something changes of the next turn: whole units of what is stored, and research to the hundredth.
#[derive(Clone, Debug, Serialize)]
pub struct ChangesWire {
    #[serde(flatten)]
    pub stocks: BTreeMap<&'static str, i64>,
    /// Left out when it makes none, like the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<f64>,
}

impl ChangesWire {
    fn new(stocks: &BTreeMap<Resource, i64>, research: Figure) -> Self {
        Self {
            stocks: named(stocks),
            research: Some(decimal(research)).filter(|&points| points > 0.0),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingShareWire {
    pub id: u32,
    /// What it changes of the next turn, as `economy::Share` in the `core` crate counts it.
    pub changes: ChangesWire,
}

/// What a nation's electricity comes to next turn, like `power::Grid` in the `core` crate.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridWire {
    pub supply: u64,
    pub demand: u64,
    /// How much of `demand` is its settlements'.
    pub settlements: u64,
    /// How much the balance changes by once the works under way complete.
    pub coming: i64,
    /// The buildings going without, which keep the turn from ending.
    pub short: Vec<u32>,
    /// The settlements going without.
    pub dark: Vec<u32>,
}

/// A settlement's next district, like `projection::DistrictOfferMeta` in the `core` crate: its
/// `terms`, or the reason it cannot have one.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictOfferWire {
    pub settlement: u32,
    /// Row-major indices of the tiles it could go on, whatever its terms.
    pub sites: Vec<u32>,
    /// How many rings around the settlement it goes on: 2 once the first has no room left.
    pub rings: u32,
    pub terms: Option<DistrictTermsWire>,
    pub refusal: Option<String>,
    /// The people the district would house.
    pub housing: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictTermsWire {
    pub cost: BTreeMap<&'static str, ResourceQuantity>,
    pub turns: u16,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceWire {
    pub resource: &'static str,
    pub quantity: ResourceQuantity,
    /// Gained next turn, buildings' production included.
    pub income: ResourceQuantity,
    /// Lost next turn, buildings' maintenance and units' upkeep included.
    pub depletion: ResourceQuantity,
    /// The most there is room for: `null` without a limit.
    pub limit: Option<ResourceQuantity>,
}

impl MetaWire {
    /// What `core` says of the world, and what the alerts scripts make of it for the same viewer.
    pub fn new(value: &SnapshotMeta, alerts: AlertsReport) -> Self {
        Self {
            version: value.version as f64,
            turn: value.turn,
            viewer: value.viewer,
            whole_map: value.whole_map,
            active_nation: value.active_nation,
            nations: value.nations.iter().map(NationWire::from).collect(),
            settlements: value.settlements.iter().map(SettlementWire::from).collect(),
            lairs: value.lairs.iter().map(LairWire::from).collect(),
            building_templates: value
                .building_templates
                .iter()
                .map(BuildingTemplateWire::from)
                .collect(),
            unit_templates: value
                .unit_templates
                .iter()
                .map(|template| UnitTemplateWire {
                    id: template.id.clone(),
                    r#type: template.r#type.clone(),
                    movement: template.movement,
                    sight: template.sight,
                    companies: template.companies,
                    attack: template.attack,
                    defence: template.defence,
                    armored: template.armored,
                    climbs: template.climbs,
                    upkeep: named(&template.upkeep),
                    recruitment: template.recruitment.as_ref().map(|terms| RecruitmentWire {
                        cost: named(&terms.cost),
                        people: terms.people,
                        turns: terms.turns,
                    }),
                })
                .collect(),
            tiers: value.tiers.iter().map(TierWire::from).collect(),
            technologies: value
                .technologies
                .iter()
                .map(TechnologyWire::from)
                .collect(),
            combat: value.combat.as_ref().map(CombatWire::from),
            outcome: value.outcome.map(|outcome| OutcomeWire {
                winner: outcome.winner.raw(),
                turn: outcome.turn,
            }),
            alerts: alerts.alerts.iter().map(AlertWire::from).collect(),
            alerts_log: alerts.log,
        }
    }
}

impl From<&NationMeta> for NationWire {
    fn from(value: &NationMeta) -> Self {
        Self {
            id: value.id,
            name: value.name.clone(),
            raiders: value.raiders.clone(),
            capital: value.capital,
            resources: value.resources.iter().map(ResourceWire::from).collect(),
            fallen: value.fallen.as_ref().map(|fall| FallWire {
                turn: fall.turn,
                seat: fall.seat.clone(),
                by: fall.by.raw(),
            }),
            grid: value.grid.as_ref().map(GridWire::from),
            district_offers: value
                .district_offers
                .iter()
                .map(DistrictOfferWire::from)
                .collect(),
            outposts: value.outposts.as_ref().map(OutpostsWire::from),
            payroll: value.payroll.as_ref().map(|payroll| PayrollWire {
                paid: named(&payroll.paid),
                unpaid: payroll.unpaid.clone(),
                short: payroll.short.clone(),
            }),
            roads: value.roads.as_ref().map(RoadsWire::from),
            market: value.market.as_ref().map(MarketWire::from),
            research: value.research.as_ref().map(ResearchWire::from),
            waiting: value.waiting.iter().map(WaitingWire::from).collect(),
            lasting: value
                .lasting
                .iter()
                .map(|(turns, lasting)| LastingWire {
                    title: lasting.title.clone(),
                    settlement: lasting.settlement.map(|settlement| settlement.raw()),
                    turns: *turns,
                    effects: effects_of(&lasting.effects),
                })
                .collect(),
            raids: value.raids.iter().map(RaidWire::from).collect(),
            truces: value.truces.clone(),
        }
    }
}

impl From<&Waiting> for WaitingWire {
    fn from(value: &Waiting) -> Self {
        let (settlement, unit) = match value.subject {
            Subject::Nation => (None, None),
            Subject::Settlement(settlement) => (Some(settlement.raw()), None),
            Subject::Unit(unit) => (None, Some(unit.raw())),
        };
        let options = value.scene.choices.iter().map(|choice| OptionWire {
            id: choice.id.clone(),
            text: choice.text.clone(),
            cost: named(&choice.cost),
            closed: choice.closed.clone(),
            does: consequences_of(&choice.does),
        });
        Self {
            number: value.number,
            icon: value.icon.clone(),
            settlement,
            unit,
            title: value.scene.title.clone(),
            text: value.scene.text.clone(),
            options: options.collect(),
        }
    }
}

/// What is to be told of a list, which `consequences::told` went through.
fn consequences_of(told: &[Consequence]) -> Vec<ConsequenceWire> {
    let told = told.iter().filter_map(|consequence| {
        Some(match consequence {
            &Consequence::Gain {
                resource,
                amount,
                lost,
            } => ConsequenceWire::Gain {
                resource: resource.name(),
                amount,
                lost,
            },
            &Consequence::Lose { resource, amount } => ConsequenceWire::Lose {
                resource: resource.name(),
                amount,
            },
            // foreseen, it is no longer a share
            &Consequence::People { settlement, change } => ConsequenceWire::People {
                settlement: settlement.raw(),
                change: change.units,
            },
            Consequence::Lasting {
                settlement,
                turns,
                effects,
            } => ConsequenceWire::Lasting {
                settlement: settlement.map(|settlement| settlement.raw()),
                turns: *turns,
                effects: effects_of(effects),
            },
            Consequence::Unit {
                template,
                settlement,
            } => ConsequenceWire::Unit {
                template: template.name().to_string(),
                settlement: settlement.raw(),
            },
            &Consequence::Companies { unit, change } => ConsequenceWire::Companies {
                unit: unit.raw(),
                change,
            },
            &Consequence::ReplaceMayor { settlement } => ConsequenceWire::ReplaceMayor {
                settlement: settlement.raw(),
            },
            &Consequence::Research { points, lost } => ConsequenceWire::Research { points, lost },
            Consequence::Truce {
                raiders,
                turns,
                strength,
            } => ConsequenceWire::Truce {
                raiders: raiders.name().to_string(),
                turns: *turns,
                strength: *strength,
            },
            Consequence::Chance {
                percent,
                then,
                otherwise,
            } => ConsequenceWire::Chance {
                percent: *percent,
                then: consequences_of(then),
                otherwise: consequences_of(otherwise),
            },
            Consequence::Unknown(_) => ConsequenceWire::Unknown,
            Consequence::Nothing => ConsequenceWire::Nothing,
            Consequence::Follow { turns, .. } => ConsequenceWire::Follow { turns: *turns },
            Consequence::Remember { .. } => return None,
        })
    });
    told.collect()
}

impl From<&ResearchMeta> for ResearchWire {
    fn from(value: &ResearchMeta) -> Self {
        let progress = value.progress.iter();
        Self {
            points: decimal(value.points),
            known: value.known.clone(),
            progress: progress
                .map(|(id, &points)| (id.clone(), decimal(points)))
                .collect(),
            queue: value.queue.clone(),
            lost: decimal(value.lost),
        }
    }
}

impl From<&Technology> for TechnologyWire {
    fn from(value: &Technology) -> Self {
        let named = |id: &SimulationID| id.name().to_string();
        let unlocks = value.unlocks.iter().map(|unlock| match unlock {
            Unlock::Building { template, level } => UnlockWire::Building {
                template: named(template),
                level: *level,
            },
            Unlock::Unit { template } => UnlockWire::Unit {
                template: named(template),
            },
        });
        Self {
            id: named(&value.id),
            name: value.name.clone(),
            tier: value.tier,
            needs: value.needs.iter().map(named).collect(),
            cost: value.cost,
            unlocks: unlocks.collect(),
            effects: effects_of(&value.effects),
        }
    }
}

impl From<&Market> for MarketWire {
    fn from(value: &Market) -> Self {
        let (rules, prices) = (value.rules(), value.prices());
        let goods = rules.goods.iter().map(|(&resource, good)| GoodWire {
            resource: resource.name(),
            lot: good.lot,
            buy: good.buy,
            sell: good.sell,
            rate: prices.rate_of(resource).thousandths(),
            past: prices.past_of(resource).map(Rate::thousandths).collect(),
            room: value.room_for(resource),
        });
        Self {
            step: rules.step.thousandths(),
            lowest: rules.lowest.thousandths(),
            highest: rules.highest.thousandths(),
            goods: goods.collect(),
        }
    }
}

impl From<&RoadsMeta> for RoadsWire {
    fn from(value: &RoadsMeta) -> Self {
        let works = value.works.iter().map(|works| RoadWorksWire {
            path: works.path.clone(),
            front: works.front,
            turns_left: works.turns_left,
            turns_total: works.turns_total,
        });
        Self {
            cost: named(&value.rules.cost),
            rough: value.rules.rough,
            tiles_per_turn: value.rules.tiles_per_turn,
            works: works.collect(),
        }
    }
}

impl From<&OutpostsMeta> for OutpostsWire {
    fn from(value: &OutpostsMeta) -> Self {
        Self {
            surcharge: value.surcharge.as_ref().ok().map(named),
            refusal: value.surcharge.as_ref().err().cloned(),
            buildings: value
                .buildings
                .iter()
                .map(BuildingShareWire::from)
                .collect(),
            hosts: value.hosts.clone(),
            cut_off: value.cut_off.clone(),
            building_figures: figures_of(&value.building_figures),
        }
    }
}

fn figures_of(
    figures: &BTreeMap<String, Vec<BuildingFigures>>,
) -> BTreeMap<String, Vec<BuildingFiguresWire>> {
    let figures = figures.iter().map(|(template, levels)| {
        let levels = levels.iter().map(BuildingFiguresWire::from);
        (template.clone(), levels.collect())
    });
    figures.collect()
}

impl From<&BuildingShare> for BuildingShareWire {
    fn from(value: &BuildingShare) -> Self {
        Self {
            id: value.id,
            changes: ChangesWire::new(&value.changes, value.research),
        }
    }
}

impl From<&SettlementMeta> for SettlementWire {
    fn from(value: &SettlementMeta) -> Self {
        Self {
            id: value.id,
            name: value.name.clone(),
            holdings: value.holdings.as_ref().map(SettlementHoldingsWire::from),
        }
    }
}

impl From<&SettlementHoldings> for SettlementHoldingsWire {
    fn from(value: &SettlementHoldings) -> Self {
        Self {
            level: SettlementLevelWire::from(&value.level),
            next_level: value.next_level.as_ref().map(SettlementLevelWire::from),
            turns_left: value.turns_left,
            turns_total: value.turns_total,
            raising: value.raising.as_ref().map(|raising| RaisingWire {
                kind: raising.kind,
                turns_left: raising.turns_left,
                turns_total: raising.turns_total,
            }),
            recruits: value.recruits,
            people: PeopleWire::from(&value.people),
            districts: value
                .districts
                .iter()
                .map(|district| DistrictWire {
                    tile: district.tile,
                    turns_left: district.turns_left,
                    turns_total: district.turns_total,
                })
                .collect(),
            most_districts: value.most_districts,
            more_districts_at: value.more_districts_at,
            own: named(&value.own),
            buildings: value
                .buildings
                .iter()
                .map(BuildingShareWire::from)
                .collect(),
            mayor: value.mayor.as_ref().map(LeaderWire::from),
            building_figures: figures_of(&value.building_figures),
        }
    }
}

impl From<&LeaderMeta> for LeaderWire {
    fn from(value: &LeaderMeta) -> Self {
        Self {
            number: value.number,
            name: value.name.clone(),
            gender: value.gender.name(),
            traits: value.traits.iter().map(TraitWire::from).collect(),
        }
    }
}

impl From<&Trait> for TraitWire {
    fn from(value: &Trait) -> Self {
        Self {
            id: value.id.name().to_string(),
            name: value.name.clone(),
            kind: value.kind.name(),
            effects: effects_of(&value.effects),
        }
    }
}

fn effects_of(effects: &Effects) -> Vec<EffectWire> {
    let moved = effects.iter().map(|(stat, modifier)| EffectWire {
        figure: stat.figure(),
        of: stat.of(),
        percent: modifier.percent,
        units: modifier.units,
    });
    moved.collect()
}

impl From<&BuildingFigures> for BuildingFiguresWire {
    fn from(value: &BuildingFigures) -> Self {
        let per_turn = |flow: &Flow| {
            flow.iter()
                .map(|(&resource, &figure)| (resource.name(), decimal(figure)))
                .collect()
        };
        Self {
            cost: named(&value.cost),
            turns: value.turns,
            maintenance: per_turn(&value.maintenance),
            production: per_turn(&value.production),
            housing: value.housing,
            outpost: value.outpost.map(OutpostLevelWire::from),
        }
    }
}

/// A figure with what it has over a whole.
fn decimal(figure: Figure) -> f64 {
    figure.hundredths() as f64 / 100.0
}

impl From<&SettlementLevelMeta> for SettlementLevelWire {
    fn from(SettlementLevelMeta { stage, rules }: &SettlementLevelMeta) -> Self {
        Self {
            stage: *stage as u8,
            people: rules.people,
            cost: named(&rules.cost),
            turns: rules.turns,
            housing: rules.housing,
            districts: DistrictCapWire {
                from: rules.districts.from,
                to: rules.districts.to,
                per: rules.districts.per,
            },
            electricity: rules.power_demand,
            recruits_above: rules.recruits_above,
        }
    }
}

impl From<&PeopleMeta> for PeopleWire {
    fn from(value: &PeopleMeta) -> Self {
        Self {
            count: value.count,
            change: value.change,
            wants: value.wants.iter().map(|&need| need_name(need)).collect(),
            starving: value.starving,
            housing: HousingWire {
                level: value.housed_by_level,
                districts: value.housed_by_districts,
                buildings: value.housed_by_buildings,
            },
            meals: named(&value.meals),
            changes: ChangesWire::new(&value.changes, value.research),
        }
    }
}

impl From<&Grid> for GridWire {
    fn from(value: &Grid) -> Self {
        Self {
            supply: value.supply,
            demand: value.demand,
            settlements: value.settlements,
            coming: value.coming,
            short: value.short.iter().map(|building| building.raw()).collect(),
            dark: value
                .dark
                .iter()
                .map(|settlement| settlement.raw())
                .collect(),
        }
    }
}

impl From<&DistrictOfferMeta> for DistrictOfferWire {
    fn from(value: &DistrictOfferMeta) -> Self {
        Self {
            settlement: value.settlement,
            sites: value.sites.clone(),
            rings: value.rings,
            terms: value.terms.as_ref().ok().map(|terms| DistrictTermsWire {
                cost: named(&terms.cost),
                turns: terms.turns,
            }),
            refusal: value.terms.as_ref().err().cloned(),
            housing: value.housing,
        }
    }
}

impl From<&ResourceMeta> for ResourceWire {
    fn from(value: &ResourceMeta) -> Self {
        Self {
            resource: value.resource.name(),
            quantity: value.quantity,
            income: value.income,
            depletion: value.depletion,
            limit: value.limit,
        }
    }
}

pub fn need_name(need: Need) -> &'static str {
    match need {
        Need::Electricity => "electricity",
        Need::Food => "food",
        Need::Water => "water",
        Need::Housing => "housing",
    }
}

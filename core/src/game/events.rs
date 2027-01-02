//! What the client is *told* about a turn, as opposed to what it is *shown*.
//!
//! Events are narrative: a turn log, a combat report, a nation running out of fuel. They are small,
//! irregular and ordered, which is why they are pushed to the client as they happen while the state
//! itself is pulled.
//!
//! They are never a substitute for the projection. A client that rebuilt its world from events
//! would be a second implementation of the simulation, in TypeScript, drifting from this one.

use crate::{
    game::{GameTurnScalar, state::TileIndex},
    simulation::{
        buildings::HaltCause,
        combat::Fight,
        ids::{BuildingId, DepositId, NationId, SettlementId, SimulationID, UnitId},
        incidents::{consequences::Consequence, table::Happening},
        raiders::raids::Bearing,
        resources::Resource,
        settlements::SettlementStage,
        storage::Storage,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    /// A new turn started.
    TurnStarted { turn: GameTurnScalar },
    /// A line for the UI's turn log. `nation` is `None` for anything the whole world sees.
    Log {
        nation: Option<NationId>,
        message: String,
    },
    UnitMoved {
        unit: UnitId,
        from: TileIndex,
        to: TileIndex,
    },
    /// A unit attacked another: what came of it for both.
    UnitAttacked(Fight),
    /// A unit out of supply for too long lost companies, next to an enemy. `tile` is where it stood.
    UnitStarved {
        nation: NationId,
        unit: UnitId,
        tile: TileIndex,
        lost: u8,
    },
    /// A unit lost its last company: it is gone from the world. `tile` is where it stood.
    UnitDestroyed {
        unit: UnitId,
        nation: NationId,
        tile: TileIndex,
    },
    /// A settlement started raising a unit, out of its people.
    RaisingStarted {
        nation: NationId,
        settlement: SettlementId,
    },
    /// A unit a settlement was raising is there: it can move from the next turn on.
    UnitRaised {
        nation: NationId,
        unit: UnitId,
        settlement: SettlementId,
    },
    /// One of the companies a unit lost was replaced, out of the people of a settlement.
    CompanyReplaced {
        nation: NationId,
        unit: UnitId,
        settlement: SettlementId,
    },
    /// A unit is in another tier, by its ID: it `rose` to it with what it learned, or fell back to it once recruits
    /// diluted that. See `simulation::experience`.
    TierReached {
        nation: NationId,
        unit: UnitId,
        tile: TileIndex,
        tier: String,
        rose: bool,
    },
    /// The upkeep of a unit could not be paid: it gets by as one out of supply does. Told the turn it
    /// begins, once.
    UnitUnpaid { nation: NationId, unit: UnitId },
    /// A nation disbanded a unit: it is gone from the world.
    UnitDisbanded { nation: NationId, unit: UnitId },
    SettlementFounded {
        settlement: SettlementId,
        nation: NationId,
        tile: TileIndex,
    },
    // The building events name the nation they are about: how its buildings fare - halted for
    // want of upkeep, run dry - is its own to know, and the client tells it to that nation alone.
    /// A building was ordered: its construction is under way. `settlement` is `None` for an outpost,
    /// which belongs to none.
    ConstructionStarted {
        nation: NationId,
        building: BuildingId,
        settlement: Option<SettlementId>,
    },
    /// A building's upgrade to `level` was ordered.
    UpgradeStarted {
        nation: NationId,
        building: BuildingId,
        level: u8,
    },
    /// A building's works completed: it works at `level` from the next turn on.
    BuildingCompleted {
        nation: NationId,
        building: BuildingId,
        level: u8,
    },
    /// A building stopped for want of its maintenance or of electricity. Told the turn it stops,
    /// once.
    BuildingHalted {
        nation: NationId,
        building: BuildingId,
        cause: HaltCause,
    },
    /// Supply no longer reaches an outpost: it stops working, and its works wait. Told the turn it is
    /// cut off, once.
    OutpostCutOff {
        nation: NationId,
        building: BuildingId,
    },
    /// Supply reaches an outpost again.
    OutpostResupplied {
        nation: NationId,
        building: BuildingId,
    },
    /// A nation took a rival's settlement, with all that goes with it. `tile` is where it stands, and `left`
    /// how many of its people are gone.
    SettlementTaken {
        nation: NationId,
        from: NationId,
        settlement: SettlementId,
        tile: TileIndex,
        left: u32,
    },
    /// Likewise, of an outpost.
    OutpostTaken {
        nation: NationId,
        from: NationId,
        building: BuildingId,
        tile: TileIndex,
    },
    /// Raiders, `from`, founded a lair by a nation, which hears of it, and on which side of its capital if it has one,
    /// but not where.
    LairFounded {
        nation: NationId,
        from: NationId,
        building: BuildingId,
        side: Option<Bearing>,
    },
    /// Raiders, `from`, are gathering to raid something of a nation's: it is to come from a `side` of it, and sets out
    /// in so many turns.
    RaidGathering {
        nation: NationId,
        from: NationId,
        target: TileIndex,
        side: Bearing,
        turns: u16,
    },
    /// A raid on a nation is over, with nothing sacked: its raiders were `beaten` to the last, or went back.
    RaidOver {
        nation: NationId,
        from: NationId,
        beaten: bool,
    },
    /// Raiders sacked a settlement of a nation's, which still has it: what they carried off, how many of its people
    /// left, and the templates of the buildings that are gone.
    SettlementSacked {
        nation: NationId,
        from: NationId,
        settlement: SettlementId,
        tile: TileIndex,
        stolen: Storage,
        left: u32,
        razed: Vec<SimulationID>,
    },
    /// Raiders razed an outpost of a nation's, with all that went with it. `tile` is where it stood.
    OutpostRazed {
        nation: NationId,
        from: NationId,
        building: BuildingId,
        tile: TileIndex,
    },
    /// A nation destroyed a lair of raiders', `from`: their own to know, and nobody else's. `tile` is where it
    /// stood, and `came` what was there.
    LairCleared {
        nation: NationId,
        from: NationId,
        building: BuildingId,
        tile: TileIndex,
        level: u8,
        came: Vec<Consequence>,
    },
    /// A nation lost its last settlement, to `by`: it is out of the game, with all it had left.
    NationFell { nation: NationId, by: NationId },
    /// Every other nation fell: the game is over.
    GameWon { nation: NationId },
    /// A nation learned a technology: it has what it unlocks, and what it changes, from now on.
    TechnologyDiscovered {
        nation: NationId,
        technology: SimulationID,
    },
    /// A scripted event happened to a nation, which has to answer it: see `simulation::incidents`. Its own to know,
    /// like what came of it.
    IncidentRaised {
        nation: NationId,
        number: u32,
        title: String,
    },
    /// A nation answered one: what it chose, and what came of it.
    IncidentAnswered {
        nation: NationId,
        number: u32,
        title: String,
        option: String,
        came: Vec<Consequence>,
    },
    /// A building was demolished: it is gone from the world.
    BuildingDemolished {
        nation: NationId,
        building: BuildingId,
    },
    /// The works to raise a settlement to `stage` were ordered.
    SettlementUpgradeStarted {
        nation: NationId,
        settlement: SettlementId,
        stage: SettlementStage,
    },
    /// A settlement's works completed: it is at `stage` from now on.
    SettlementUpgraded {
        nation: NationId,
        settlement: SettlementId,
        stage: SettlementStage,
    },
    /// A settlement went without electricity: its works and those on its districts wait. Told the
    /// turn it goes dark, once.
    SettlementDark {
        nation: NationId,
        settlement: SettlementId,
    },
    /// The people of a settlement went unfed: some leave every turn, until there is enough for the
    /// rest. Told the turn it begins, once.
    FamineStarted {
        nation: NationId,
        settlement: SettlementId,
    },
    /// A deposit `nation` drew on ran dry.
    DepositExhausted {
        nation: NationId,
        deposit: DepositId,
    },
    ResourceShortage {
        nation: NationId,
        resource: Resource,
    },
    /// A command was refused.
    ///
    /// For a player this is feedback; for an AI it is a bug report, which is exactly why the AI
    /// goes through the same validation rather than writing to the world directly.
    CommandRejected { nation: NationId, reason: String },
    /// What a controller had to say while planning for `nation`: a script's `print`, the error it
    /// stopped on.
    ///
    /// Not narrative but the controller's own diagnostics, which the player may or may not be meant
    /// to read - their own automation's, yes; a rival AI's thinking, no. Hence a variant of its own
    /// rather than a `Log` line the client could not tell apart, and the controller named, since a
    /// nation can come to be played by more than one.
    ControllerLog {
        nation: NationId,
        controller: String,
        message: String,
    },
}

/// Events buffered until the client drains them.
#[derive(Debug, Default)]
pub struct EventBuffer {
    events: Vec<GameEvent>,
    /// What of them may set scripted events off, whether the client drained them or not.
    happened: Vec<Happening>,
}

impl EventBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, event: GameEvent) {
        self.happened.extend(Happening::of(&event));
        self.events.push(event);
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Those pushed since there were so many of them.
    pub fn since(&self, count: usize) -> &[GameEvent] {
        self.events.get(count..).unwrap_or_default()
    }

    pub fn iter(&self) -> impl Iterator<Item = &GameEvent> {
        self.events.iter()
    }

    /// Hand over everything buffered, leaving the buffer empty.
    pub fn drain(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    /// Hand over what may set scripted events off, once a turn.
    pub fn take_happened(&mut self) -> Vec<Happening> {
        std::mem::take(&mut self.happened)
    }
}

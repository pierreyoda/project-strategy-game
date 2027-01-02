//! What a scenario makes of events: those there are, how each comes, and how many come at once.
//!
//! What they say and do is not here but asked of `IncidentRules`, as it takes running the scenario's script.

use std::collections::BTreeMap;
use std::fmt::Debug;

use crate::{
    game::{ai::NationView, events::GameEvent},
    simulation::{
        economy::ConstructionCosts,
        effects::Figure,
        ids::{NationId, SimulationID},
    },
};

use super::{Subject, consequences::Consequence};

/// What kind of thing an event happens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectKind {
    Nation,
    Settlement,
    Unit,
}

impl SubjectKind {
    pub const ALL: [Self; 3] = [Self::Nation, Self::Settlement, Self::Unit];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nation => "nation",
            Self::Settlement => "settlement",
            Self::Unit => "unit",
        }
    }
}

impl Subject {
    pub fn kind(self) -> SubjectKind {
        match self {
            Self::Nation => SubjectKind::Nation,
            Self::Settlement(_) => SubjectKind::Settlement,
            Self::Unit(_) => SubjectKind::Unit,
        }
    }
}

/// Something of the turn log that may set events off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HappeningKind {
    SettlementFounded,
    /// The nation took a rival's.
    SettlementTaken,
    /// A rival took the nation's.
    SettlementLost,
    OutpostTaken,
    OutpostLost,
    UnitLost,
    TechnologyDiscovered,
    /// Raiders gather for a raid on it.
    RaidGathering,
}

impl HappeningKind {
    pub const ALL: [Self; 8] = [
        Self::SettlementFounded,
        Self::SettlementTaken,
        Self::SettlementLost,
        Self::OutpostTaken,
        Self::OutpostLost,
        Self::UnitLost,
        Self::TechnologyDiscovered,
        Self::RaidGathering,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::SettlementFounded => "settlement_founded",
            Self::SettlementTaken => "settlement_taken",
            Self::SettlementLost => "settlement_lost",
            Self::OutpostTaken => "outpost_taken",
            Self::OutpostLost => "outpost_lost",
            Self::UnitLost => "unit_lost",
            Self::TechnologyDiscovered => "technology_discovered",
            Self::RaidGathering => "raid_gathering",
        }
    }

    /// Whether an event about a settlement can be set off by it: it names one the nation has.
    fn names_settlement(self) -> bool {
        matches!(self, Self::SettlementFounded | Self::SettlementTaken)
    }
}

/// What happened to a nation, and to which of its settlements if it names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Happening {
    pub nation: NationId,
    pub kind: HappeningKind,
    pub subject: Subject,
}

impl Happening {
    /// What a line of the turn log is to the nations it is about.
    pub fn of(event: &GameEvent) -> Vec<Self> {
        let whole = |nation, kind| Self {
            nation,
            kind,
            subject: Subject::Nation,
        };
        let there = |nation, kind, settlement| Self {
            nation,
            kind,
            subject: Subject::Settlement(settlement),
        };
        match *event {
            GameEvent::SettlementFounded {
                nation, settlement, ..
            } => vec![there(nation, HappeningKind::SettlementFounded, settlement)],
            GameEvent::SettlementTaken {
                nation,
                from,
                settlement,
                ..
            } => vec![
                there(nation, HappeningKind::SettlementTaken, settlement),
                whole(from, HappeningKind::SettlementLost),
            ],
            GameEvent::OutpostTaken { nation, from, .. } => vec![
                whole(nation, HappeningKind::OutpostTaken),
                whole(from, HappeningKind::OutpostLost),
            ],
            GameEvent::UnitDestroyed { nation, .. } => {
                vec![whole(nation, HappeningKind::UnitLost)]
            }
            GameEvent::TechnologyDiscovered { nation, .. } => {
                vec![whole(nation, HappeningKind::TechnologyDiscovered)]
            }
            GameEvent::RaidGathering { nation, .. } => {
                vec![whole(nation, HappeningKind::RaidGathering)]
            }
            _ => Vec::new(),
        }
    }
}

/// How an event comes to happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coming {
    /// By a clock of its own for each of those it could happen to.
    ByItself,
    /// On the clock of that name, which it shares with others: one of them happens when it rings.
    Sharing(SimulationID),
    /// After something happened.
    After(HappeningKind),
    /// When another event has it follow, and not otherwise.
    Called,
}

/// An event of the scenario's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    /// Must be a `SimulationID::Abstract`.
    pub id: SimulationID,
    /// The icon it is shown with, by the name the interface has for it.
    pub icon: String,
    pub about: SubjectKind,
    pub coming: Coming,
    /// Whether it says when it comes. One that does not comes every time, after something happened.
    pub has_trigger: bool,
    /// How many turns go by before it can happen to the same nation again; `None`, and it happens once.
    pub again_after: Option<u16>,
}

/// A clock several events share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedClock {
    pub id: SimulationID,
    /// How many turns it takes on average.
    pub every: u16,
    /// How likely it is that nothing comes of it as it rings, against the weights of its events.
    pub nothing: u32,
}

/// How many events come, and how often. Those that are to come wait for their turn, the oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncidentPace {
    /// The turns without another that follow one that came by a clock.
    pub quiet_turns: u16,
    /// The most in a turn, those that follow others and those that are due at once included. No more than one comes
    /// by a clock.
    pub most_a_turn: u8,
}

impl Default for IncidentPace {
    fn default() -> Self {
        Self {
            quiet_turns: 0,
            most_a_turn: 1,
        }
    }
}

/// Every event of a scenario, in the order it defines them, and how they come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IncidentTable {
    all: Vec<Incident>,
    places: BTreeMap<SimulationID, usize>,
    clocks: Vec<SharedClock>,
    pace: IncidentPace,
}

impl IncidentTable {
    /// Whether they hold together: `Err` says what does not.
    pub fn new(
        all: Vec<Incident>,
        clocks: Vec<SharedClock>,
        pace: IncidentPace,
    ) -> Result<Self, String> {
        let mut places = BTreeMap::new();
        for (place, clock) in clocks.iter().enumerate() {
            let id = clock.id.name();
            if clock.every == 0 {
                return Err(format!("event clock `{id}` has to take 1 turn at least"));
            }
            if clocks[..place].iter().any(|other| other.id == clock.id) {
                return Err(format!("event clock `{id}` is defined twice"));
            }
        }
        for (place, incident) in all.iter().enumerate() {
            let id = incident.id.name();
            if incident.again_after == Some(0) {
                return Err(format!(
                    "event `{id}` has to wait 1 turn at least to happen again"
                ));
            }
            let has_to_say = matches!(incident.coming, Coming::ByItself | Coming::Sharing(_));
            if has_to_say && !incident.has_trigger {
                return Err(format!("event `{id}` has to say when it comes"));
            }
            if places.insert(incident.id.clone(), place).is_some() {
                return Err(format!("event `{id}` is defined twice"));
            }
            // they draw by their names
            if clocks.iter().any(|clock| clock.id == incident.id) {
                return Err(format!("event `{id}` is called like an event clock"));
            }
            match &incident.coming {
                Coming::Sharing(clock) => {
                    if !clocks.iter().any(|known| known.id == *clock) {
                        let clock = clock.name();
                        return Err(format!(
                            "event `{id}` is on the clock `{clock}`, which is none the scenario defines"
                        ));
                    }
                }
                Coming::After(kind) => {
                    let names_it = match incident.about {
                        SubjectKind::Nation => true,
                        SubjectKind::Settlement => kind.names_settlement(),
                        SubjectKind::Unit => false,
                    };
                    if !names_it {
                        let (kind, about) = (kind.name(), incident.about.name());
                        return Err(format!(
                            "event `{id}` is about a {about}, and `{kind}` is about none of the nation's"
                        ));
                    }
                }
                Coming::ByItself | Coming::Called => {}
            }
        }
        if pace.most_a_turn == 0 {
            return Err("events come 1 a turn at least, or not at all".to_string());
        }
        Ok(Self {
            all,
            places,
            clocks,
            pace,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Incident> {
        self.all.iter()
    }

    pub fn get(&self, id: &SimulationID) -> Option<&Incident> {
        self.all.get(*self.places.get(id)?)
    }

    pub fn clocks(&self) -> &[SharedClock] {
        &self.clocks
    }

    pub fn pace(&self) -> IncidentPace {
        self.pace
    }
}

/// When an event is to happen, as things stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// Not now: its clock waits.
    Never,
    /// In about so many turns, were things to stay as they are.
    About(Figure),
    Now,
    /// How likely it is to be the one that comes, against the others on its clock.
    Weight(u32),
    /// So many times out of 100, after what happened.
    Chance(u8),
}

/// An event as it happens: what it says, and what there is to do about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub title: String,
    pub text: String,
    /// At least one of them free and open.
    pub choices: Vec<Choice>,
}

/// An option of an event.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub text: String,
    pub cost: ConstructionCosts,
    /// Why it cannot be chosen, whatever its cost; `None` when it can.
    pub closed: Option<String>,
    /// What it does, as its script says: see `consequences::foresee` for what that comes to.
    pub does: Vec<Consequence>,
}

impl Choice {
    /// Whether anybody can choose it, whatever they have.
    pub fn is_free(&self) -> bool {
        self.closed.is_none() && self.cost.values().all(|&amount| amount == 0)
    }
}

impl Scene {
    /// The option of whoever makes no choice.
    pub fn default_choice(&self) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.is_free())
    }

    pub fn choice(&self, id: &str) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.id == id)
    }
}

/// What the scenario says of its events as a game goes on. An error is a script's that failed.
pub trait IncidentRules: Debug {
    /// When each event asked about is to happen to each of those, by what the nation knows. As many answers as there
    /// are questions.
    fn timings(
        &self,
        view: &NationView<'_>,
        asked: &[(&Incident, Subject)],
    ) -> Vec<Result<Timing, String>>;

    /// What an event says and lets its nation do, as it happens.
    fn scene(
        &self,
        view: &NationView<'_>,
        incident: &Incident,
        subject: Subject,
    ) -> Result<Scene, String>;

    /// What the scripts printed since this was last asked.
    fn take_log(&self) -> Vec<String> {
        Vec::new()
    }
}

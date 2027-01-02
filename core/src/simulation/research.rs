//! What a nation learns, turn after turn.
//!
//! The scenario defines the technologies: what each costs, those it needs known first, what it lets a nation
//! have and what it changes of its figures. **What a technology unlocks is locked for whoever does not know
//! it**; whatever none of them names, anybody has from the start. A scenario that defines none has no
//! research, and locks nothing.
//!
//! A nation's people and its laboratories make points, which go to the first project of its queue. One that is
//! put off keeps what it was given. What a project leaves over goes to the next; with none left, it is lost.
//!
//! Points are counted as any figure is, to the hundredth: 800 people who make 0.8 of one a turn make 4 in 5
//! turns, and nothing is rounded away.

use std::collections::{BTreeMap, BTreeSet};

use crate::game::{
    events::{EventBuffer, GameEvent},
    state::WorldMut,
};

use super::{
    effects::{Effects, Figure},
    ids::{NationId, SimulationID},
};

/// Something a technology lets a nation have.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unlock {
    /// A level of a building, or of an outpost.
    Building { template: SimulationID, level: u8 },
    /// Units of a template, to raise.
    Unit { template: SimulationID },
}

/// What a scenario makes of a technology.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Technology {
    /// Must be a `SimulationID::Abstract`.
    pub id: SimulationID,
    /// What it is called.
    pub name: String,
    /// How far down the tree it is, from 1: after everything it needs.
    pub tier: u8,
    /// Those to know first.
    pub needs: Vec<SimulationID>,
    /// The points it takes.
    pub cost: u32,
    pub unlocks: Vec<Unlock>,
    /// What it does to the economy of a nation that knows it.
    pub effects: Effects,
}

/// Every technology of a scenario, in the order it defines them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Technologies {
    all: Vec<Technology>,
    /// Where each is in the list.
    places: BTreeMap<SimulationID, usize>,
    /// Likewise the one each thing takes, for those that take one.
    locks: BTreeMap<Unlock, usize>,
}

impl Technologies {
    /// Whether they hold together: `Err` says what does not.
    pub fn new(all: Vec<Technology>) -> Result<Self, String> {
        let mut table = Self::default();
        for (place, technology) in all.iter().enumerate() {
            let id = technology.id.name();
            if technology.cost == 0 {
                return Err(format!("technology `{id}` costs nothing"));
            }
            if table.places.insert(technology.id.clone(), place).is_some() {
                return Err(format!("technology `{id}` is defined twice"));
            }
            for unlock in &technology.unlocks {
                if let Some(first) = table.locks.insert(unlock.clone(), place) {
                    let first = all[first].id.name();
                    return Err(format!(
                        "technologies `{first}` and `{id}` both unlock {}",
                        unlock.told()
                    ));
                }
            }
        }
        for technology in &all {
            let id = technology.id.name();
            for need in &technology.needs {
                let Some(&needed) = table.places.get(need) else {
                    let need = need.name();
                    return Err(format!(
                        "technology `{id}` needs `{need}`, which is none the scenario defines"
                    ));
                };
                // which is also what keeps two from needing each other
                if all[needed].tier >= technology.tier {
                    let need = need.name();
                    return Err(format!(
                        "technology `{id}` needs `{need}`, which is not of an earlier tier"
                    ));
                }
            }
        }
        table.all = all;
        for (unlock, &place) in &table.locks {
            if let Unlock::Building { template, level } = unlock {
                table.check_level(template, *level, place)?;
            }
        }
        Ok(table)
    }

    /// Whether the level of a building a technology unlocks can be reached once it is known: not before the
    /// one under it.
    fn check_level(&self, template: &SimulationID, level: u8, place: usize) -> Result<(), String> {
        let under = (1..level).rev().find_map(|level| {
            let template = template.clone();
            let lock = Unlock::Building { template, level };
            Some((level, *self.locks.get(&lock)?))
        });
        let Some((under, first)) = under else {
            return Ok(());
        };
        let (first, then) = (&self.all[first], &self.all[place]);
        let known = self.route_to(&Research::default(), &then.id);
        if first.id == then.id || known.contains(&first.id) {
            return Ok(());
        }
        Err(format!(
            "technology `{}` unlocks level {level} of `{}`, and does not need `{}`, which unlocks level {under}",
            then.id.name(),
            template.name(),
            first.id.name()
        ))
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Technology> {
        self.all.iter()
    }

    pub fn get(&self, id: &SimulationID) -> Option<&Technology> {
        self.all.get(*self.places.get(id)?)
    }

    /// The one that lets a nation have something; none, and everybody has it.
    pub fn unlocking(&self, unlock: &Unlock) -> Option<&Technology> {
        self.all.get(*self.locks.get(unlock)?)
    }

    /// Those a nation still has to learn for `id`, itself last, each after what it needs: nothing once it
    /// knows it.
    pub fn route_to(&self, research: &Research, id: &SimulationID) -> Vec<SimulationID> {
        let mut places = BTreeSet::new();
        let mut left = vec![id];
        while let Some(id) = left.pop() {
            let Some(&place) = self.places.get(id).filter(|_| !research.knows(id)) else {
                continue;
            };
            if places.insert(place) {
                left.extend(&self.all[place].needs);
            }
        }
        let mut route: Vec<usize> = places.into_iter().collect();
        // a tier only needs earlier ones
        route.sort_by_key(|&place| self.all[place].tier);
        route
            .into_iter()
            .map(|place| self.all[place].id.clone())
            .collect()
    }

    /// Why a nation cannot be left to research `queue` in that order, if it cannot.
    pub fn refusal(&self, research: &Research, queue: &[SimulationID]) -> Option<ResearchRefusal> {
        let mut known = research.known.clone();
        for id in queue {
            let Some(technology) = self.get(id) else {
                return Some(ResearchRefusal::Unknown(id.clone()));
            };
            let missing = technology.needs.iter().find(|&need| !known.contains(need));
            if let Some(need) = missing.and_then(|need| self.get(need)) {
                return Some(ResearchRefusal::Needs {
                    technology: technology.name.clone(),
                    need: need.name.clone(),
                });
            }
            if !known.insert(id.clone()) {
                let name = technology.name.clone();
                return Some(if research.knows(id) {
                    ResearchRefusal::Known(name)
                } else {
                    ResearchRefusal::Twice(name)
                });
            }
        }
        None
    }
}

impl Unlock {
    fn told(&self) -> String {
        match self {
            Self::Building { template, level } => format!("level {level} of `{}`", template.name()),
            Self::Unit { template } => format!("unit template `{}`", template.name()),
        }
    }
}

/// Why a queue is not one to follow. Technologies go by what they are called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResearchRefusal {
    Unknown(SimulationID),
    Known(String),
    Twice(String),
    /// Something it needs is neither known nor earlier in the queue.
    Needs {
        technology: String,
        need: String,
    },
}

impl std::fmt::Display for ResearchRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(id) => write!(f, "there is no technology `{}`", id.name()),
            Self::Known(name) => write!(f, "{name} is already known"),
            Self::Twice(name) => write!(f, "{name} is in the queue twice"),
            Self::Needs { technology, need } => write!(f, "{technology} needs {need} first"),
        }
    }
}

/// How far a nation got.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Research {
    known: BTreeSet<SimulationID>,
    /// The points given to those it does not know yet.
    progress: BTreeMap<SimulationID, Figure>,
    /// What it researches, the project under way first.
    queue: Vec<SimulationID>,
    /// The points of its last turn that went to nothing.
    lost: Figure,
    /// What all it knows does. Kept rather than added up every time a figure is read.
    effects: Effects,
}

impl Research {
    pub fn knows(&self, id: &SimulationID) -> bool {
        self.known.contains(id)
    }

    pub fn known(&self) -> impl Iterator<Item = &SimulationID> {
        self.known.iter()
    }

    pub fn progress_on(&self, id: &SimulationID) -> Figure {
        self.progress.get(id).copied().unwrap_or_default()
    }

    pub fn queue(&self) -> &[SimulationID] {
        &self.queue
    }

    pub fn lost(&self) -> Figure {
        self.lost
    }

    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// Research `queue` from now on, which `Technologies::refusal` found nothing against. What was given to
    /// those left out stays theirs.
    pub fn follow(&mut self, queue: Vec<SimulationID>) {
        self.queue = queue;
    }

    /// The points all in its queue still take.
    pub fn takes(&self, technologies: &Technologies) -> Figure {
        let queued = self.queue.iter().filter_map(|id| technologies.get(id));
        queued
            .map(|technology| Figure::whole(technology.cost) - self.progress_on(&technology.id))
            .sum()
    }

    /// Give it the points of a turn. Returns what it completes, in order.
    fn advance(&mut self, technologies: &Technologies, points: Figure) -> Vec<SimulationID> {
        let mut left = points;
        let mut completed = Vec::new();
        while let Some(technology) = self.queue.first().and_then(|id| technologies.get(id)) {
            let id = &technology.id;
            let given = self.progress_on(id) + left;
            let cost = Figure::whole(technology.cost);
            if given < cost {
                self.progress.insert(id.clone(), given);
                left = Figure::default();
                break;
            }
            left = given - cost;
            self.progress.remove(id);
            self.known.insert(id.clone());
            self.effects = [&self.effects, &technology.effects].into_iter().sum();
            completed.push(self.queue.remove(0));
        }
        // someone who has nothing left to learn loses nothing by it
        let done = technologies.iter().all(|it| self.knows(&it.id));
        self.lost = if done { Figure::default() } else { left };
        completed
    }
}

/// Give a nation the points of its turn, as the turn's `forecast` counted them.
pub fn run_research(
    world: &mut WorldMut<'_>,
    nation: NationId,
    points: Figure,
    events: &mut EventBuffer,
) {
    let technologies = world.world().technologies();
    let Some(learner) = world.world().nations().get(nation) else {
        return;
    };
    if technologies.is_empty() {
        return;
    }
    let mut research = learner.research().clone();
    let completed = research.advance(technologies, points);
    if let Some(learner) = world.nation_mut(nation) {
        *learner.research_mut() = research;
    }
    for technology in completed {
        events.push(GameEvent::TechnologyDiscovered { nation, technology });
    }
}

/// Give a nation points that no turn made: those of its last turn that were lost stay told as they are.
pub fn give(world: &mut WorldMut<'_>, nation: NationId, points: Figure, events: &mut EventBuffer) {
    let learner = world.world().nations().get(nation);
    let Some(lost) = learner.map(|learner| learner.research().lost()) else {
        return;
    };
    run_research(world, nation, points, events);
    if let Some(learner) = world.nation_mut(nation) {
        learner.research_mut().lost = lost;
    }
}

#[cfg(test)]
mod tests;

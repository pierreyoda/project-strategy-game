//! Having events happen to a nation at the end of a turn, and the nation answer them in the next.

use std::{collections::BTreeMap, fmt};

use rand::RngExt;

use crate::{
    game::{
        GameTurnScalar,
        ai::NationView,
        events::{EventBuffer, GameEvent},
        rng::GameSeed,
        state::{World, WorldMut},
    },
    simulation::{
        effects::Figure,
        ids::{NationId, SimulationID},
        storage::Storage,
    },
};

use super::{
    Incidents, Subject, Waiting, complaint, consequences,
    table::{
        Choice, Coming, Happening, Incident, IncidentRules, IncidentTable, Scene, SharedClock,
        SubjectKind, Timing,
    },
};

/// Have a nation's events happen, as `turn` ends: they wait for its answer all through the next.
///
/// What scripts are asked comes last: an event that happened already, or one whose clock is shared and has yet to
/// ring, costs nothing. One whose script fails is withdrawn from the game, for everybody, and never holds a turn up.
pub fn run_incidents(
    world: &mut WorldMut<'_>,
    nation: NationId,
    happened: &[Happening],
    events: &mut EventBuffer,
) {
    let state = world.world();
    let Some(holder) = state.nations().get(nation) else {
        return;
    };
    let rules = state.incident_rules();
    if rules.is_none() && holder.incidents() == &Incidents::default() {
        return;
    }
    let mut incidents = holder.incidents().clone();
    incidents.end_lasting(state.turn());
    // nobody plays it, to have answered them
    incidents.waiting.clear();
    let mut withdrawn = Vec::new();
    if let Some((table, rules, seed)) = rules {
        let mut running = Running {
            world: state,
            nation,
            next: state.turn() + 1,
            seed,
            table,
            rules,
            incidents,
            withdrawn: Vec::new(),
            events,
        };
        running.run(happened);
        (incidents, withdrawn) = (running.incidents, running.withdrawn);
        for message in rules.take_log() {
            events.push(complaint(nation, message));
        }
    }
    for incident in withdrawn {
        world.withdraw_incident(incident);
    }
    if let Some(holder) = world.nation_mut(nation) {
        *holder.incidents_mut() = incidents;
    }
}

/// The events of a nation at the end of a turn, on a copy of what it has of them: the world stays as it is until
/// all of them are known.
struct Running<'a> {
    world: &'a World,
    nation: NationId,
    /// The turn they are to be answered in.
    next: GameTurnScalar,
    seed: GameSeed,
    table: &'a IncidentTable,
    rules: &'a dyn IncidentRules,
    incidents: Incidents,
    /// Those whose script failed just now.
    withdrawn: Vec<SimulationID>,
    events: &'a mut EventBuffer,
}

/// What the triggers said, sorted by what there is to do about it.
#[derive(Default)]
struct Sorted<'a> {
    at_once: Vec<(&'a Incident, Subject)>,
    set_off: Vec<(&'a Incident, Subject)>,
    /// Those whose own clock rang, and when.
    rang: Vec<(GameTurnScalar, Drawn<'a>)>,
    /// What each event on a shared clock weighs for each of those it could happen to, clock by clock.
    weighed: BTreeMap<&'a SimulationID, Vec<Weighed<'a>>>,
}

struct Weighed<'a> {
    incident: &'a Incident,
    subjects: Vec<(u32, Subject)>,
}

impl Weighed<'_> {
    /// How likely it is to be the one that comes: as much as for the likeliest of those it could happen to, so that
    /// what may happen to ten cities does not come ten times as often.
    fn weight(&self) -> u32 {
        let weights = self.subjects.iter().map(|&(weight, _)| weight);
        weights.max().unwrap_or(0)
    }
}

/// What may come of a clock that rang.
enum Drawn<'a> {
    Own(&'a Incident, Subject),
    Shared(&'a SharedClock, Vec<Weighed<'a>>),
}

impl<'a> Running<'a> {
    fn run(&mut self, happened: &[Happening]) {
        let next = self.next;
        let whose = self.whose();
        for clock in self.table.clocks() {
            let mean = Figure::whole(clock.every.into());
            let set = self.incidents.clock(whose, &clock.id, Subject::Nation);
            set.advance(mean, next);
        }
        let asked = self.questions(happened);
        let timings = match asked.is_empty() {
            true => Vec::new(),
            false => self.rules.timings(&self.view(), &asked),
        };
        let mut sorted = self.sort(asked, timings);
        sorted.set_off.extend(self.set_off_untold(happened));

        let pace = self.table.pace();
        let mut left = pace.most_a_turn;
        // those that were promised, the oldest first
        let expected = std::mem::take(&mut self.incidents.expected);
        let (mut due, later): (Vec<_>, Vec<_>) =
            expected.into_iter().partition(|it| it.turn <= next);
        self.incidents.expected = later;
        due.sort_by_key(|expected| expected.turn);
        for expected in due {
            if left == 0 {
                self.incidents.expected.push(expected);
            } else if self.happen(&expected.incident, expected.subject) {
                left -= 1;
            }
        }
        // left out, they will say so again
        for (incident, subject) in sorted.at_once {
            if left > 0 && self.can_happen(incident) && self.happen(&incident.id, subject) {
                left -= 1;
            }
        }
        // left out, they would never come: what sets them off is over
        for (incident, subject) in sorted.set_off {
            if !self.can_happen(incident) {
                continue;
            }
            if left == 0 {
                self.incidents.expect(incident.id.clone(), subject, next);
            } else if self.happen(&incident.id, subject) {
                left -= 1;
            }
        }

        if left == 0 || self.is_quiet() {
            return;
        }
        let mut rang = sorted.rang;
        for clock in self.table.clocks() {
            let set = self.incidents.clock(whose, &clock.id, Subject::Nation);
            let weighed = sorted.weighed.remove(&clock.id);
            if let Some((turn, weighed)) = set.rang().zip(weighed) {
                rang.push((turn, Drawn::Shared(clock, weighed)));
            }
        }
        // those that rang on the same turn stay in the order the scenario defines them
        rang.sort_by_key(|&(turn, _)| turn);
        let has_come = rang.into_iter().any(|(_, drawn)| self.draw(drawn));
        if has_come {
            self.incidents.quiet_until = next + 1 + u32::from(pace.quiet_turns);
        }
    }

    fn whose(&self) -> (GameSeed, NationId) {
        (self.seed, self.nation)
    }

    fn view(&self) -> NationView<'a> {
        NationView::new(self.world, self.nation)
    }

    /// Whether another that comes by a clock would be one too many.
    fn is_quiet(&self) -> bool {
        self.next < self.incidents.quiet_until
    }

    /// Whether an event may happen to the nation now, by how often it does.
    fn can_happen(&self, incident: &Incident) -> bool {
        let id = &incident.id;
        let is_gone = self.withdrawn.contains(id) || self.world.is_withdrawn(id);
        let is_rested = match (self.incidents.last(id), incident.again_after) {
            (None, _) => true,
            (Some(last), Some(turns)) => self.next >= last.saturating_add(turns.into()),
            (Some(_), None) => false,
        };
        let is_expected = self.incidents.expected.iter().any(|it| it.incident == *id);
        !is_gone && is_rested && !is_expected
    }

    /// Whether something is still the nation's.
    fn has(&self, subject: Subject) -> bool {
        let owner = match subject {
            Subject::Nation => return true,
            Subject::Settlement(id) => self.world.settlements().get(id).map(|it| it.owner()),
            Subject::Unit(id) => self.world.units().get(id).map(|it| it.owner()),
        };
        owner == Some(self.nation)
    }

    /// Every one of the nation's an event could happen to.
    fn subjects(&self, kind: SubjectKind) -> Vec<Subject> {
        match kind {
            SubjectKind::Nation => vec![Subject::Nation],
            SubjectKind::Settlement => {
                let seats = self.world.settlements().iter();
                let seats = seats.filter(|(_, seat)| seat.owner() == self.nation);
                seats.map(|(id, _)| Subject::Settlement(id)).collect()
            }
            SubjectKind::Unit => {
                let units = self.world.units().iter();
                let units = units.filter(|(_, unit)| unit.owner() == self.nation);
                units.map(|(id, _)| Subject::Unit(id)).collect()
            }
        }
    }

    /// What of `happened` sets an event off, and for which of the nation's.
    fn set_off_by(&self, incident: &Incident, happened: &[Happening]) -> Vec<Subject> {
        let Coming::After(kind) = incident.coming else {
            return Vec::new();
        };
        let happened = happened.iter();
        let happened = happened.filter(|it| it.nation == self.nation && it.kind == kind);
        happened
            .map(|it| match incident.about {
                SubjectKind::Nation => Subject::Nation,
                SubjectKind::Settlement | SubjectKind::Unit => it.subject,
            })
            .filter(|&subject| self.has(subject))
            .collect()
    }

    /// The events something set off that do not say how likely that is: they always come.
    fn set_off_untold(&self, happened: &[Happening]) -> Vec<(&'a Incident, Subject)> {
        let untold = self.table.iter().filter(|incident| !incident.has_trigger);
        untold
            .flat_map(|incident| {
                let subjects = self.set_off_by(incident, happened).into_iter();
                subjects.map(move |subject| (incident, subject))
            })
            .collect()
    }

    /// What there is to ask the scenario: when those that could happen now do, and no others.
    fn questions(&mut self, happened: &[Happening]) -> Vec<(&'a Incident, Subject)> {
        let whose = self.whose();
        let mut asked = Vec::new();
        for incident in self.table.iter() {
            if !incident.has_trigger || !self.can_happen(incident) {
                continue;
            }
            let subjects = match &incident.coming {
                Coming::ByItself => self.subjects(incident.about),
                Coming::Sharing(clock) => {
                    let clock = self.incidents.clock(whose, clock, Subject::Nation);
                    let may_come = clock.rang().is_some() && !self.is_quiet();
                    match may_come {
                        true => self.subjects(incident.about),
                        false => Vec::new(),
                    }
                }
                Coming::After(_) => self.set_off_by(incident, happened),
                Coming::Called => Vec::new(),
            };
            asked.extend(subjects.into_iter().map(|subject| (incident, subject)));
        }
        asked
    }

    /// Have the clocks go by what the triggers said, and sort out what may come of it.
    fn sort(
        &mut self,
        asked: Vec<(&'a Incident, Subject)>,
        timings: Vec<Result<Timing, String>>,
    ) -> Sorted<'a> {
        let whose = self.whose();
        let mut sorted = Sorted::default();
        for ((incident, subject), timing) in asked.into_iter().zip(timings) {
            let id = &incident.id;
            let timing = match timing {
                Ok(timing) => timing,
                Err(message) => {
                    self.withdraw(id, &message);
                    continue;
                }
            };
            match (timing, &incident.coming) {
                (Timing::Never, _) => {}
                (Timing::Now, Coming::After(_)) => sorted.set_off.push((incident, subject)),
                (Timing::Now, _) => sorted.at_once.push((incident, subject)),
                (Timing::About(mean), Coming::ByItself) => {
                    let clock = self.incidents.clock(whose, id, subject);
                    clock.advance(mean, self.next);
                    if let Some(turn) = clock.rang() {
                        sorted.rang.push((turn, Drawn::Own(incident, subject)));
                    }
                }
                (Timing::Weight(0), Coming::Sharing(_)) => {}
                (Timing::Weight(weight), Coming::Sharing(clock)) => {
                    let weighed = sorted.weighed.entry(clock).or_default();
                    match weighed.last_mut().filter(|last| last.incident.id == *id) {
                        Some(last) => last.subjects.push((weight, subject)),
                        None => weighed.push(Weighed {
                            incident,
                            subjects: vec![(weight, subject)],
                        }),
                    }
                }
                (Timing::Chance(percent), Coming::After(_)) => {
                    let drawn = self.incidents.rng_for(whose, id).random_range(0..100u8);
                    if drawn < percent {
                        sorted.set_off.push((incident, subject));
                    }
                }
                (_, coming) => {
                    let takes = match coming {
                        Coming::Sharing(_) => "weight(n), now() or never(), as its clock is shared",
                        Coming::After(_) => "chance(percent), now() or never(), as it has an `on`",
                        Coming::ByItself | Coming::Called => "about(turns), now() or never()",
                    };
                    self.withdraw(id, &format!("its `trigger` can only return {takes}"));
                }
            }
        }
        sorted
    }

    /// Have what a clock that rang is for happen, whatever that is. Returns whether anything did: if not, the clock
    /// stays as it is, and what it is for may come later.
    fn draw(&mut self, drawn: Drawn<'a>) -> bool {
        let (clock, mut weighed) = match drawn {
            Drawn::Own(incident, subject) => {
                return self.can_happen(incident) && self.happen(&incident.id, subject);
            }
            Drawn::Shared(clock, weighed) => (clock, weighed),
        };
        weighed.retain(|weighed| self.can_happen(weighed.incident));
        if weighed.is_empty() {
            return false;
        }
        let mut rng = self.incidents.rng_for(self.whose(), &clock.id);
        let weights = weighed.iter().map(Weighed::weight);
        let weights: Vec<u32> = weights.chain([clock.nothing]).collect();
        let Some(weighed) = weighed.get(pick(&mut rng, &weights)) else {
            self.incidents.stop_clocks(&clock.id);
            return false;
        };
        let weights: Vec<u32> = weighed.subjects.iter().map(|&(weight, _)| weight).collect();
        let (_, subject) = weighed.subjects[pick(&mut rng, &weights)];
        let has_happened = self.happen(&weighed.incident.id, subject);
        if has_happened {
            self.incidents.stop_clocks(&clock.id);
        }
        has_happened
    }

    /// Have an event happen, whether or not it may. Returns whether it did: what it is about may be gone, and its
    /// script may fail.
    fn happen(&mut self, id: &SimulationID, subject: Subject) -> bool {
        let Some(incident) = self.table.get(id) else {
            return false;
        };
        let is_gone = self.withdrawn.contains(id) || self.world.is_withdrawn(id);
        if is_gone || !self.has(subject) {
            return false;
        }
        let scene = self.rules.scene(&self.view(), incident, subject);
        let scene = scene.and_then(|scene| self.checked(scene));
        let scene = match scene {
            Ok(scene) => scene,
            Err(message) => {
                self.withdraw(id, &message);
                return false;
            }
        };
        self.incidents.raised += 1;
        self.incidents.last.insert(id.clone(), self.next);
        self.incidents.stop_clocks(id);
        let number = self.incidents.raised;
        self.events.push(GameEvent::IncidentRaised {
            nation: self.nation,
            number,
            title: scene.title.clone(),
        });
        self.incidents.waiting.push(Waiting {
            number,
            incident: id.clone(),
            icon: incident.icon.clone(),
            subject,
            scene,
        });
        true
    }

    /// Whether what a script says of an event holds together for this nation.
    fn checked(&self, scene: Scene) -> Result<Scene, String> {
        if scene.default_choice().is_none() {
            return Err("none of its options is free and open to anyone".to_string());
        }
        for choice in &scene.choices {
            let checked = consequences::check(self.world, self.nation, &choice.does);
            checked.map_err(|message| format!("its option `{}`: {message}", choice.id))?;
        }
        Ok(scene)
    }

    /// Have no more of an event, for anyone: its script fails.
    fn withdraw(&mut self, id: &SimulationID, message: &str) {
        if self.withdrawn.contains(id) {
            return;
        }
        self.withdrawn.push(id.clone());
        let message = format!(
            "event `{}` is withdrawn from the game: {message}",
            id.name()
        );
        self.events.push(complaint(self.nation, message));
    }
}

/// Which of these weights is drawn, by its place among them. One of them is more than 0.
fn pick(rng: &mut impl rand::Rng, weights: &[u32]) -> usize {
    let total: u64 = weights.iter().map(|&weight| u64::from(weight)).sum();
    let mut drawn = rng.random_range(0..total.max(1));
    for (place, &weight) in weights.iter().enumerate() {
        match drawn.checked_sub(weight.into()) {
            Some(rest) => drawn = rest,
            None => return place,
        }
    }
    0
}

/// Why an event is not answered so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerRefusal {
    /// It does not wait for an answer, or not any more.
    NotWaiting,
    NoSuchOption,
    /// The option takes something the nation has not, whatever its cost.
    Closed(String),
}

impl fmt::Display for AnswerRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWaiting => write!(f, "the event does not wait for one"),
            Self::NoSuchOption => write!(f, "the event has no such option"),
            Self::Closed(reason) => write!(f, "{reason}"),
        }
    }
}

/// The option of an event that waits for a nation's answer, if it can be chosen, its cost aside.
pub fn open_choice<'a>(
    world: &'a World,
    nation: NationId,
    number: u32,
    option: &str,
) -> Result<&'a Choice, AnswerRefusal> {
    let holder = world.nations().get(nation);
    let waiting = holder.and_then(|holder| holder.incidents().waiting_for(number));
    let waiting = waiting.ok_or(AnswerRefusal::NotWaiting)?;
    let choice = waiting.scene.choice(option);
    let choice = choice.ok_or(AnswerRefusal::NoSuchOption)?;
    match &choice.closed {
        Some(reason) => Err(AnswerRefusal::Closed(reason.clone())),
        None => Ok(choice),
    }
}

/// Have what a nation chose come about, once it has paid for it. It is an `open_choice`.
pub fn answer(
    world: &mut WorldMut<'_>,
    nation: NationId,
    number: u32,
    choice: &Choice,
    events: &mut EventBuffer,
) {
    let rules = world.world().incident_rules();
    let seed = rules.map_or(0, |(_, _, seed)| seed);
    let answered = world.nation_mut(nation).and_then(|holder| {
        let incidents = holder.incidents_mut();
        let place = incidents
            .waiting
            .iter()
            .position(|it| it.number == number)?;
        let waiting = incidents.waiting.remove(place);
        let rng = incidents.rng_for((seed, nation), &waiting.incident);
        Some((waiting, rng))
    });
    let Some((waiting, mut rng)) = answered else {
        return;
    };
    let paid = Storage::new();
    let foreseen = consequences::foresee(world.world(), nation, &paid, &choice.does);
    let title = &waiting.scene.title;
    let came = consequences::carry_out(world, nation, title, &foreseen, &mut rng, events);
    events.push(GameEvent::IncidentAnswered {
        nation,
        number,
        title: title.clone(),
        option: choice.text.clone(),
        came,
    });
}

impl Incidents {
    /// Let go of every clock of an event, or of a shared one: the next wait starts from nothing.
    fn stop_clocks(&mut self, id: &SimulationID) {
        self.clocks.remove(id);
    }

    /// The last turn an event happened on, if it has.
    pub fn last(&self, id: &SimulationID) -> Option<GameTurnScalar> {
        self.last.get(id).copied()
    }

    /// Those that wait for an answer, the oldest first.
    pub fn waiting(&self) -> &[Waiting] {
        &self.waiting
    }

    pub fn waiting_for(&self, number: u32) -> Option<&Waiting> {
        self.waiting.iter().find(|waiting| waiting.number == number)
    }
}

#[cfg(test)]
mod tests;

//! A scenario's events as a game goes on: when each one comes, and what it says as it happens.

use std::{cell::RefCell, collections::BTreeMap, fmt, rc::Rc};

use rhai::{Dynamic, EvalAltResult, FnPtr, Map};

use asterra_core::{
    game::ai::NationView,
    simulation::{
        economy::ConstructionCosts,
        ids::SimulationID,
        incidents::{
            Subject,
            consequences::Consequence,
            table::{Choice, Incident, IncidentRules, Scene, SubjectKind, Timing},
        },
    },
};

use crate::{
    api::{
        Abouts, Doing, EventDefinition, OptionDefinition, ScriptTiming, ScriptView, Told,
        read_event_cost,
    },
    engine::Runtime,
    script::Script,
};

/// The functions of a scenario's events: the `IncidentRules` a game is set up with.
///
/// Each is handed the view of the nation it happens to, then what the event is about if it is a settlement or a unit,
/// as the view lists them. An `effect` is handed `it` last, to write down what it does.
pub struct ScriptedIncidentRules {
    runtime: Rc<Runtime>,
    script: Rc<Script>,
    events: BTreeMap<SimulationID, EventDefinition>,
    abouts: Rc<Abouts>,
    log: RefCell<Vec<String>>,
}

impl fmt::Debug for ScriptedIncidentRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the engine and the script's AST have nothing worth printing
        f.debug_struct("ScriptedIncidentRules")
            .field("script", &self.script.name)
            .field("events", &self.events.len())
            .finish_non_exhaustive()
    }
}

impl ScriptedIncidentRules {
    pub(crate) fn new(
        runtime: Rc<Runtime>,
        script: Rc<Script>,
        events: impl IntoIterator<Item = EventDefinition>,
    ) -> Self {
        let events = events.into_iter();
        let events: BTreeMap<SimulationID, EventDefinition> = events
            .map(|event| (event.incident.id.clone(), event))
            .collect();
        let abouts = events.iter();
        let abouts = abouts.map(|(id, event)| (id.name().to_string(), event.incident.about));
        Self {
            abouts: Rc::new(abouts.collect()),
            runtime,
            script,
            events,
            log: RefCell::default(),
        }
    }

    /// Call one of an event's functions, `what` it is, and check it returns a `T`, described as `expected`.
    fn ask<T: Clone + 'static>(
        &self,
        (what, function): (&str, &FnPtr),
        args: Vec<Dynamic>,
        about: SubjectKind,
        expected: &str,
    ) -> Result<T, String> {
        let engine = &self.runtime.engine;
        let result = function.call::<Dynamic>(engine, &self.script.functions, args);
        self.log.borrow_mut().extend(self.runtime.take_printed());
        let returned = result.map_err(|error| match *error {
            // it is the function itself there is not, with so many parameters
            EvalAltResult::ErrorFunctionNotFound(signature, _)
                if signature.starts_with(function.fn_name()) =>
            {
                let about = match about {
                    SubjectKind::Nation => "",
                    SubjectKind::Settlement => ", city",
                    SubjectKind::Unit => ", unit",
                };
                let it = if what.ends_with("`effect`") {
                    ", it"
                } else {
                    ""
                };
                format!("{what} is a function of |view{about}{it}|")
            }
            error => self.runtime.describe(&self.script, error).to_string(),
        })?;
        let type_name = engine.map_type_name(returned.type_name()).to_string();
        let returned = returned.flatten().try_cast::<T>();
        returned.ok_or_else(|| format!("{what} returns {expected}, not {type_name}"))
    }

    fn text(&self, what: &str, told: &Told<String>, shown: &Shown) -> Result<String, String> {
        match told {
            Told::Plain(text) => Ok(text.clone()),
            Told::Asked(function) => {
                let args = shown.args();
                self.ask((what, function), args, shown.about(), "text")
            }
        }
    }

    fn choice(&self, option: &OptionDefinition, shown: &Shown) -> Result<Option<Choice>, String> {
        let what = |key: &str| format!("option `{}`'s `{key}`", option.id);
        let closed = match &option.when {
            None => None,
            Some(when) => {
                let what = what("when");
                let expected = "true, false or why not";
                let is_open: Dynamic =
                    self.ask((&what, when), shown.args(), shown.about(), expected)?;
                match is_open.as_bool() {
                    Ok(true) => None,
                    // not even shown
                    Ok(false) => return Ok(None),
                    Err(_) if is_open.is_string() => Some(is_open.to_string()),
                    Err(kind) => return Err(format!("{what} returns {expected}, not {kind}")),
                }
            }
        };
        let does = match &option.effect {
            None => vec![Consequence::Nothing],
            Some(effect) => {
                let it = Doing::new(shown.subject, Rc::clone(&self.abouts));
                let mut args = shown.args();
                args.push(Dynamic::from(it.clone()));
                // whatever it returns: what it wrote down is what counts
                let what = what("effect");
                let _ = self.ask::<Dynamic>((&what, effect), args, shown.about(), "nothing")?;
                it.take()
            }
        };
        Ok(Some(Choice {
            id: option.id.clone(),
            text: self.text(&what("text"), &option.text, shown)?,
            cost: self.cost(&what("cost"), &option.cost, shown)?,
            closed,
            does,
        }))
    }

    fn cost(
        &self,
        what: &str,
        told: &Told<ConstructionCosts>,
        shown: &Shown,
    ) -> Result<ConstructionCosts, String> {
        match told {
            Told::Plain(cost) => Ok(cost.clone()),
            Told::Asked(function) => {
                let expected = "a map of resources";
                let cost: Map =
                    self.ask((what, function), shown.args(), shown.about(), expected)?;
                read_event_cost("an option", cost).map_err(|error| error.to_string())
            }
        }
    }
}

/// What the functions of an event are handed.
struct Shown {
    view: Dynamic,
    subject: Subject,
    /// As the view lists it; `None` for the nation as a whole.
    it: Option<Dynamic>,
}

impl Shown {
    fn new(view: &ScriptView, subject: Subject) -> Self {
        Self {
            it: view.subject(subject),
            view: Dynamic::from(view.clone()),
            subject,
        }
    }

    fn about(&self) -> SubjectKind {
        self.subject.kind()
    }

    fn args(&self) -> Vec<Dynamic> {
        let it = self.it.iter().cloned();
        std::iter::once(self.view.clone()).chain(it).collect()
    }
}

impl IncidentRules for ScriptedIncidentRules {
    fn timings(
        &self,
        view: &NationView<'_>,
        asked: &[(&Incident, Subject)],
    ) -> Vec<Result<Timing, String>> {
        let view = ScriptView::for_events(view);
        // what there is to tell of a settlement takes a while to put down: once for all there is to ask about it
        let mut shown: BTreeMap<Subject, Shown> = BTreeMap::new();
        let asked = asked.iter().map(|(incident, subject)| {
            let trigger = self.events.get(&incident.id);
            let trigger = trigger.and_then(|event| event.trigger.as_ref());
            let Some(trigger) = trigger else {
                return Ok(Timing::Never);
            };
            let shown = shown.entry(*subject);
            let shown = shown.or_insert_with(|| Shown::new(&view, *subject));
            let what = ("its `trigger`", trigger);
            let expected = "never(), about(turns), now(), weight(n) or chance(percent)";
            let timing = self.ask::<ScriptTiming>(what, shown.args(), shown.about(), expected);
            timing.map(|ScriptTiming(timing)| timing)
        });
        asked.collect()
    }

    fn scene(
        &self,
        view: &NationView<'_>,
        incident: &Incident,
        subject: Subject,
    ) -> Result<Scene, String> {
        let event = self.events.get(&incident.id);
        let event = event.ok_or("its scenario does not define it")?;
        let shown = Shown::new(&ScriptView::for_events(view), subject);
        let options = event.options.iter();
        let choices = options.filter_map(|option| self.choice(option, &shown).transpose());
        Ok(Scene {
            title: self.text("its `title`", &event.title, &shown)?,
            text: self.text("its `text`", &event.text, &shown)?,
            choices: choices.collect::<Result<_, _>>()?,
        })
    }

    fn take_log(&self) -> Vec<String> {
        self.log.take()
    }
}

//! The `NationController` an AI script plays for a nation through.

use std::{fmt, rc::Rc};

use rhai::{Dynamic, Scope};

use asterra_ai::sightings::Sightings;
use asterra_core::{
    game::{
        ai::{NationController, NationView},
        charge::Charge,
        commands::GameCommand,
        events::GameEvent,
        rng::GameRng,
        turn::StepBudget,
    },
    simulation::{ids::NationId, memory::Memory},
};

use crate::{
    api::{Orders, ScriptRng, ScriptView},
    engine::{PLAN, Runtime},
    script::Script,
};

/// Plays for a nation with an AI script's `plan`: the whole of it for now, the part in its charge once some of
/// a nation is handed over, to automation or to a disloyal general.
///
/// The script is handed what its nation knows and a place to put its orders; it never holds the
/// world. Its orders go through `commands::apply` like a player's, and what it printed - or the
/// error it stopped on - is drained into the turn log under its nation.
pub struct ScriptedController {
    runtime: Rc<Runtime>,
    script: Rc<Script>,
    nation: NationId,
    charge: Charge,
    rng: ScriptRng,
    log: Vec<String>,
    /// What its script asked to remember.
    memory: Memory,
    /// The units of rivals it saw.
    sightings: Sightings,
    /// Whether its script asked to see what its last orders come to.
    looks_again: bool,
}

impl ScriptedController {
    pub(crate) fn new(
        runtime: Rc<Runtime>,
        script: Rc<Script>,
        nation: NationId,
        rng: GameRng,
    ) -> Self {
        Self {
            runtime,
            script,
            nation,
            charge: Charge::default(),
            rng: ScriptRng::new(rng),
            log: Vec::new(),
            memory: Memory::default(),
            sightings: Sightings::default(),
            looks_again: false,
        }
    }

    /// The same, for part of its nation.
    pub fn with_charge(self, charge: Charge) -> Self {
        Self { charge, ..self }
    }
}

impl fmt::Debug for ScriptedController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the engine and the script's AST have nothing worth printing
        f.debug_struct("ScriptedController")
            .field("script", &self.script.name)
            .field("nation", &self.nation)
            .finish_non_exhaustive()
    }
}

impl NationController for ScriptedController {
    fn name(&self) -> &str {
        &self.script.name
    }

    fn charge(&self) -> &Charge {
        &self.charge
    }

    /// Run the script's `plan` to completion.
    ///
    /// The step's budget is deliberately not a limit on it: a script cannot be suspended halfway
    /// and resumed on the next step, and an AI cut off mid-thought orders nonsense. A script that
    /// fails still has the orders it gave before failing applied, and remembers what it asked to by then.
    ///
    /// It may ask for another step itself, with `orders.look_again()`: called from the top again, with a view
    /// of what came of its orders.
    fn plan(&mut self, view: &NationView<'_>, _budget: StepBudget) -> Vec<GameCommand> {
        self.sightings.look(view);
        let shown = ScriptView::new(view, &self.memory, &self.sightings);
        let orders = Orders::new(std::mem::take(&mut self.memory));
        let result = self.runtime.engine.call_fn::<Dynamic>(
            &mut Scope::new(),
            &self.script.ast,
            PLAN.name,
            (shown, orders.clone(), self.rng.clone()),
        );
        let given = orders.take();
        self.memory = given.memory;
        self.looks_again = given.look_again && result.is_ok() && !given.commands.is_empty();
        // what it printed was printed before whatever stopped it
        self.log.extend(self.runtime.take_printed());
        if let Err(error) = result {
            self.log
                .push(self.runtime.describe(&self.script, *error).to_string());
        }
        given.commands
    }

    fn hear(&mut self, events: &[GameEvent]) {
        self.sightings.hear(events);
    }

    fn needs_more_steps(&self) -> bool {
        self.looks_again
    }

    fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}

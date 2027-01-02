//! The Rhai engine a game's scripts run in, its limits, and loading them.

use std::{cell::RefCell, collections::BTreeMap, error::Error, fmt, rc::Rc};

use rhai::{Engine, EvalAltResult, Position};

use asterra_core::{
    game::rng::{GameRng, GameSeed, RngPurpose},
    simulation::ids::NationId,
};

use crate::{
    alerts::{AlertScript, AlertScripts},
    api,
    controller::ScriptedController,
    imports, modules,
    scenario::Scenario,
    script::{Script, ScriptSource},
};

/// A function a script of some kind has to declare, for the host to call.
pub struct Hook {
    pub name: &'static str,
    pub params: usize,
    /// How it is written, for the errors about it.
    pub signature: &'static str,
}

/// The hook an AI script plans with.
pub const PLAN: Hook = Hook {
    name: "plan",
    params: 3,
    signature: "plan(view, orders, rng)",
};
/// What there is to alert a nation's player to.
pub const ALERTS: Hook = Hook {
    name: "alerts",
    params: 2,
    signature: "alerts(view, alerts)",
};
/// Who lives in a slot the nations generator placed.
pub const NATION: Hook = Hook {
    name: "nation",
    params: 1,
    signature: "nation(slot)",
};
/// The units a slot starts with, and where each stands.
pub const STARTING_UNITS: Hook = Hook {
    name: "starting_units",
    params: 3,
    signature: "starting_units(slot, view, rng)",
};
/// What a settlement's next district costs and takes. Optional: a scenario without it has no
/// districts, and so no buildings but extractors.
pub const DISTRICT: Hook = Hook {
    name: "district",
    params: 1,
    signature: "district(settlement)",
};

/// What a nation's next outpost costs on top of its template's price. Optional: without it, the price
/// does not rise.
pub const OUTPOST: Hook = Hook {
    name: "outpost",
    params: 1,
    signature: "outpost(nation)",
};
/// What becomes of a settlement a rival takes. Optional: a scenario without it has nothing change hands.
pub const CAPTURED: Hook = Hook {
    name: "captured",
    params: 1,
    signature: "captured(settlement)",
};

/// The strength a lair of raiders gathers in a turn. A scenario without raiders needs none.
pub const THREAT: Hook = Hook {
    name: "threat",
    params: 1,
    signature: "threat(lair)",
};
/// What becomes of a settlement raiders enter. Likewise.
pub const SACKED: Hook = Hook {
    name: "sacked",
    params: 1,
    signature: "sacked(settlement)",
};

/// What a division learns from something it did. A scenario that defines no experience needs none.
pub const EARNED: Hook = Hook {
    name: "earned",
    params: 2,
    signature: "earned(division, deed)",
};
/// The experience a division is left with once one of its companies is replaced. Likewise.
pub const REINFORCED: Hook = Hook {
    name: "reinforced",
    params: 1,
    signature: "reinforced(division)",
};

/// What a script is for, which decides the hooks it has to declare.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ScriptKind {
    /// Plays for a nation, through `fn plan(view, orders, rng)`: a whole AI nation, or - once a
    /// human nation can hand some of it over - the part of one in its charge, for automation or a
    /// disloyal general for instance.
    Ai,
    /// Likewise, for each side of raiders: bandits, aliens. A game without raiders needs none.
    Raiders,
    /// Says what a new game starts with: the templates, through the `scenario` handle its top level
    /// is run with, then who lives in each slot, what they start with and where their units stand,
    /// through `fn nation(slot)` and `fn starting_units(slot, view, rng)`. Its rules for the rest of the game go in
    /// optional hooks: what a district costs, through `fn district(settlement)`, how the price of outposts
    /// rises, through `fn outpost(nation)`, what becomes of a settlement that is taken, through
    /// `fn captured(settlement)`, and so on.
    Scenario,
    /// Says what the player is alerted to, through `fn alerts(view, alerts)`. A game takes any number
    /// of them, each adding its own.
    Alerts,
    /// Is there for the others to import: `import "common/map" as map;` for the one called `common/map`. Declares
    /// whatever it likes, and a game takes any number of them.
    Module,
}

impl fmt::Display for ScriptKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ai => f.write_str("AI"),
            Self::Raiders => f.write_str("raiders"),
            Self::Scenario => f.write_str("scenario"),
            Self::Alerts => f.write_str("alerts"),
            Self::Module => f.write_str("module"),
        }
    }
}

/// How far a script may go before it is stopped.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ScriptLimits {
    /// Operations past which a script is taken to be looping forever.
    ///
    /// **Not** a budget: a plan runs to completion however long it takes, since an AI interrupted
    /// mid-thought orders nonsense. This is where "long" is taken to mean "never ending" - far above
    /// anything a plan reaches, and the one knob a deliberately heavy script may raise. Without it,
    /// a `loop {}` would hang a worker that is never terminated, because its state *is* the game.
    pub runaway_operations: u64,
}

impl ScriptLimits {
    pub const DEFAULT_RUNAWAY_OPERATIONS: u64 = 50_000_000;
}

impl Default for ScriptLimits {
    fn default() -> Self {
        Self {
            runaway_operations: Self::DEFAULT_RUNAWAY_OPERATIONS,
        }
    }
}

/// Why a script did not load, or did not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    Compile {
        script: String,
        message: String,
    },
    MissingHook {
        script: String,
        hook: &'static str,
    },
    /// A second script of a kind a game takes one of - for now. Automation, generals and nation
    /// AIs will each bring their own AI script, and the setup will then say which plays what. Of the
    /// alerts scripts, and of the modules, a second one of the same name.
    Duplicate {
        script: String,
        kind: ScriptKind,
    },
    Runtime {
        script: String,
        message: String,
    },
    /// Stopped past `ScriptLimits::runaway_operations`.
    Runaway {
        script: String,
        operations: u64,
    },
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compile { script, message } => {
                write!(f, "script `{script}` does not compile: {message}")
            }
            Self::MissingHook { script, hook } => {
                write!(f, "script `{script}` does not declare `fn {hook}`")
            }
            Self::Duplicate {
                script,
                kind: kind @ (ScriptKind::Alerts | ScriptKind::Module),
            } => {
                write!(f, "two {kind} scripts are named `{script}`")
            }
            Self::Duplicate { script, kind } => {
                write!(
                    f,
                    "script `{script}` is a second {kind} script, and a game takes one"
                )
            }
            Self::Runtime { script, message } => write!(f, "script `{script}` failed: {message}"),
            Self::Runaway { script, operations } => write!(
                f,
                "script `{script}` was stopped after {operations} operations, taken for an endless loop"
            ),
        }
    }
}

impl Error for ScriptError {}

/// The engine every script of a game runs in, and what it printed during the call in progress.
///
/// One per game, shared by every controller: calls never overlap - the worker is single-threaded -
/// so a single sink is enough, drained by whoever made the call.
pub struct Runtime {
    pub engine: Engine,
    pub limits: ScriptLimits,
    printed: Rc<RefCell<Vec<String>>>,
    /// The modules there are, by what they are imported as.
    modules: Rc<BTreeMap<String, Script>>,
}

impl Runtime {
    /// An engine, with the modules among the `sources` for the other scripts to import.
    fn new(limits: ScriptLimits, sources: &[ScriptSource]) -> Result<Self, ScriptError> {
        let printed = Rc::new(RefCell::new(Vec::new()));
        let mut engine = Engine::new();
        engine
            .set_max_operations(limits.runaway_operations)
            .set_max_call_levels(32)
            // an event is a single expression, down to what comes of an option that fails
            .set_max_expr_depths(64, 64)
            .set_max_string_size(64 * 1024)
            .set_max_array_size(4096)
            // all that is nested in a map counts: the buildings an AI can have come to 260 for each settlement
            .set_max_map_size(16 * 1024);
        let sink = Rc::clone(&printed);
        engine.on_print(move |text| sink.borrow_mut().push(text.to_string()));
        let sink = Rc::clone(&printed);
        engine.on_debug(move |text, _, _| sink.borrow_mut().push(text.to_string()));
        api::register(&mut engine);
        let modules = Rc::new(modules::compile(&engine, sources)?);
        // a script reads nothing it was not handed: no file, and no other module
        engine.set_module_resolver(modules::Resolver::new(Rc::clone(&modules)));
        Ok(Self {
            engine,
            limits,
            printed,
            modules,
        })
    }

    /// Run every module: what that comes to is found out here, before anything imports one.
    fn run_modules(&self) -> Result<(), ScriptError> {
        for (path, module) in self.modules.iter() {
            let resolver = self.engine.module_resolver();
            resolver
                .resolve(&self.engine, None, path, Position::NONE)
                .map_err(|error| self.describe(module, *error))?;
        }
        self.take_printed();
        Ok(())
    }

    /// What the scripts printed since this was last called.
    pub fn take_printed(&self) -> Vec<String> {
        self.printed.take()
    }

    /// What a script stopping on `error` amounts to, worded once for every kind of script.
    pub fn describe(&self, script: &Script, mut error: EvalAltResult) -> ScriptError {
        // an error inside the script's own functions, or a module's, comes wrapped once per call it went
        // through, along with whose function that was
        let mut whose = script;
        let mut cause = loop {
            error = match error {
                // a closure is told to be of whoever calls it, not of whoever wrote it
                EvalAltResult::ErrorInFunctionCall(name, _, inner, _) if name.contains('$') => {
                    let mut scripts = std::iter::once(script).chain(self.modules.values());
                    whose = scripts
                        .find(|script| script.ast.iter_functions().any(|f| f.name == name))
                        .unwrap_or(whose);
                    *inner
                }
                EvalAltResult::ErrorInFunctionCall(_, source, inner, _)
                | EvalAltResult::ErrorInModule(source, inner, _) => {
                    whose = self.modules.get(source.as_str()).unwrap_or(script);
                    *inner
                }
                cause => break cause,
            };
        };
        if let EvalAltResult::ErrorTooManyOperations(_) = cause {
            return ScriptError::Runaway {
                script: script.name.clone(),
                operations: self.limits.runaway_operations,
            };
        }
        let position = cause.take_position();
        ScriptError::Runtime {
            script: script.name.clone(),
            message: whose.located(cause, position),
        }
    }
}

/// A game's scripts, compiled and checked.
pub struct ScriptEngine {
    runtime: Rc<Runtime>,
    ai: Option<Rc<Script>>,
    raiders: Option<Rc<Script>>,
    scenario: Option<Scenario>,
    alerts: AlertScripts,
}

impl ScriptEngine {
    pub fn load(sources: &[ScriptSource]) -> Result<Self, ScriptError> {
        Self::load_with(sources, ScriptLimits::default())
    }

    /// Compile every script, and check each one declares the hooks its kind requires.
    ///
    /// Everything that can be refused is refused here, before a game exists: a script that does
    /// not load is a bug in the scripts, not something to find out on turn 40.
    ///
    /// A scenario's top level is run here too, so a template it defines wrong is refused before a
    /// planet is generated for nothing.
    pub fn load_with(sources: &[ScriptSource], limits: ScriptLimits) -> Result<Self, ScriptError> {
        let runtime = Rc::new(Runtime::new(limits, sources)?);
        let known = modules::names(sources);
        // but for the modules, compiled already for the others to import
        let called = sources
            .iter()
            .filter(|source| source.kind != ScriptKind::Module);
        let called = called.map(|source| {
            let script = Script::compile(&runtime.engine, source, &known)?;
            Ok((source.kind, script))
        });
        let called: Vec<(ScriptKind, Script)> = called.collect::<Result<_, _>>()?;
        let scripts = called.iter().map(|(_, script)| script);
        let scripts: Vec<&Script> = runtime.modules.values().chain(scripts).collect();
        imports::check(&scripts, &known)?;
        runtime.run_modules()?;

        let (mut ai, mut raiders, mut scenario) = (None, None, None);
        let mut alerts = Vec::<AlertScript>::new();
        for (kind, script) in called {
            let taken = match kind {
                ScriptKind::Ai => ai.is_some(),
                ScriptKind::Raiders => raiders.is_some(),
                ScriptKind::Scenario => scenario.is_some(),
                // told apart by their names, which their alerts go by
                ScriptKind::Alerts => alerts.iter().any(|other| other.script.name == script.name),
                ScriptKind::Module => false,
            };
            if taken {
                return Err(ScriptError::Duplicate {
                    script: script.name,
                    kind,
                });
            }
            match kind {
                ScriptKind::Ai => {
                    script.require(&PLAN)?;
                    ai = Some(Rc::new(script));
                }
                ScriptKind::Raiders => {
                    script.require(&PLAN)?;
                    raiders = Some(Rc::new(script));
                }
                ScriptKind::Scenario => {
                    script.require(&NATION)?;
                    script.require(&STARTING_UNITS)?;
                    scenario = Some(Scenario::load(Rc::clone(&runtime), script)?);
                }
                ScriptKind::Alerts => {
                    script.require(&ALERTS)?;
                    alerts.push(AlertScript::new(script));
                }
                ScriptKind::Module => {}
            }
        }
        Ok(Self {
            alerts: AlertScripts::new(Rc::clone(&runtime), alerts),
            runtime,
            ai,
            raiders,
            scenario,
        })
    }

    /// The scenario, if the game was given one.
    pub fn scenario(&self) -> Option<&Scenario> {
        self.scenario.as_ref()
    }

    /// The alerts scripts, which outlive the engine: they run for as long as the game does.
    pub fn into_alerts(self) -> AlertScripts {
        self.alerts
    }

    /// A controller playing the whole of `nation` with the AI script, if the game was given one, or part of it
    /// `with_charge`.
    ///
    /// It draws from the nation's own random stream, the one the stub controller would have had. A
    /// nation played by several controllers - its AI and a general, say - will need one stream per
    /// controller, or adding a general would shift every draw the nation's AI makes after it.
    pub fn controller_for(&self, nation: NationId, seed: GameSeed) -> Option<ScriptedController> {
        let script = self.ai.as_ref()?;
        Some(self.controller(script, nation, seed))
    }

    /// Likewise, playing a side of raiders with the script they have of their own.
    pub fn raiders_for(&self, nation: NationId, seed: GameSeed) -> Option<ScriptedController> {
        let script = self.raiders.as_ref()?;
        Some(self.controller(script, nation, seed))
    }

    fn controller(
        &self,
        script: &Rc<Script>,
        nation: NationId,
        seed: GameSeed,
    ) -> ScriptedController {
        ScriptedController::new(
            Rc::clone(&self.runtime),
            Rc::clone(script),
            nation,
            GameRng::new(seed, RngPurpose::Ai(nation)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ScriptEngine, ScriptError, ScriptKind, ScriptSource};

    fn ai(name: &str, source: &str) -> ScriptSource {
        ScriptSource::new(name, ScriptKind::Ai, source)
    }

    fn load(sources: &[ScriptSource]) -> Result<(), ScriptError> {
        ScriptEngine::load(sources).map(|_| ())
    }

    #[test]
    fn test_no_script_at_all_is_a_game_without_scripted_ai() {
        let engine = ScriptEngine::load(&[]).expect("nothing to refuse");
        let nation = asterra_core::simulation::ids::EntityIndex::from_index(1);
        assert!(engine.controller_for(nation, 7).is_none());
    }

    #[test]
    fn test_a_script_that_does_not_compile_is_refused_by_name() {
        let Err(ScriptError::Compile { script, message }) =
            load(&[ai("broken", "fn plan(view, orders, rng) { let }")])
        else {
            panic!("a syntax error must be refused");
        };
        assert_eq!(script, "broken");
        assert!(message.contains("(broken.rhai, line 1, "), "{message}");
    }

    #[test]
    fn test_an_ai_script_must_declare_plan_with_its_three_parameters() {
        for source in ["fn think(view) {}", "fn plan(view) {}", "plan();"] {
            assert_eq!(
                load(&[ai("idle", source)]),
                Err(ScriptError::MissingHook {
                    script: "idle".to_string(),
                    hook: "plan(view, orders, rng)",
                }),
                "{source}"
            );
        }
    }

    #[test]
    fn test_a_game_takes_one_ai_script() {
        let plan = "fn plan(view, orders, rng) {}";
        assert_eq!(
            load(&[ai("first", plan), ai("second", plan)]),
            Err(ScriptError::Duplicate {
                script: "second".to_string(),
                kind: ScriptKind::Ai,
            })
        );
    }
}

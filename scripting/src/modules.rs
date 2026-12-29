//! Modules: the scripts others import, and how `import` finds them.
//!
//! `import "common/map" as map;` is the repository's `scripts/common/map.rhai`, among the files the client
//! bundles. Nothing is read from a disk: modules are handed over with the game's other scripts, so a game keeps
//! those it was started with, replays with them, and the next one has them as they are by then.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use rhai::{Engine, EvalAltResult, Module, ModuleResolver, Position, Scope, Shared};

use crate::{
    engine::{ScriptError, ScriptKind},
    script::{Script, ScriptSource},
};

/// The modules among the `sources`.
fn among(sources: &[ScriptSource]) -> impl Iterator<Item = &ScriptSource> {
    sources
        .iter()
        .filter(|source| source.kind == ScriptKind::Module)
}

/// What each module is imported as.
pub fn names(sources: &[ScriptSource]) -> BTreeSet<&str> {
    among(sources).map(|source| source.name.as_str()).collect()
}

/// The modules, compiled, by what each is imported as.
pub fn compile(
    engine: &Engine,
    sources: &[ScriptSource],
) -> Result<BTreeMap<String, Script>, ScriptError> {
    let known = names(sources);
    let mut scripts = BTreeMap::new();
    for source in among(sources) {
        let script = Script::compile(engine, source, &known)?;
        if scripts.insert(source.name.clone(), script).is_some() {
            return Err(ScriptError::Duplicate {
                script: source.name.clone(),
                kind: source.kind,
            });
        }
    }
    Ok(scripts)
}

/// Hands the scripts that import them the game's modules. Each is run once, the first time it is imported.
pub struct Resolver {
    scripts: Rc<BTreeMap<String, Script>>,
    run: RefCell<BTreeMap<String, Shared<Module>>>,
    /// Those being run, each imported by the one before.
    running: RefCell<Vec<String>>,
}

impl Resolver {
    pub fn new(scripts: Rc<BTreeMap<String, Script>>) -> Self {
        Self {
            scripts,
            run: RefCell::default(),
            running: RefCell::default(),
        }
    }
}

impl ModuleResolver for Resolver {
    fn resolve(
        &self,
        engine: &Engine,
        _source: Option<&str>,
        path: &str,
        position: Position,
    ) -> Result<Shared<Module>, Box<EvalAltResult>> {
        if let Some(module) = self.run.borrow().get(path) {
            return Ok(Shared::clone(module));
        }
        let script = self
            .scripts
            .get(path)
            .ok_or_else(|| EvalAltResult::ErrorModuleNotFound(path.to_string(), position))?;
        if self.running.borrow().iter().any(|running| running == path) {
            let chain = self.running.borrow().join("`, which imports `");
            let message = format!("`{chain}`, which imports `{path}` again");
            return Err(EvalAltResult::ErrorRuntime(message.into(), position).into());
        }
        self.running.borrow_mut().push(path.to_string());
        let module = Module::eval_ast_as_new(Scope::new(), &script.ast, engine);
        self.running.borrow_mut().pop();
        let module =
            Shared::new(module.map_err(|error| {
                EvalAltResult::ErrorInModule(path.to_string(), error, position)
            })?);
        let mut run = self.run.borrow_mut();
        run.insert(path.to_string(), Shared::clone(&module));
        Ok(module)
    }
}

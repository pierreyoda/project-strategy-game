//! Modules: what scripts share, and how `import` finds it.
//!
//! `import "common/map" as map;` is the file `map.rhai` of the module script `common` - the repository's
//! `scripts/common/map.rhai`, among those the client bundles. Nothing is read from a disk: modules are handed
//! over with the game's other scripts, so a game keeps those it was started with, replays with them, and the
//! next one has them as they are by then.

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

/// What each module is imported as.
pub fn paths(sources: &[ScriptSource]) -> BTreeSet<String> {
    let modules = sources
        .iter()
        .filter(|source| source.kind == ScriptKind::Module);
    modules
        .flat_map(|source| source.files.iter().map(|file| path(source, &file.name)))
        .collect()
}

/// "common/map", for the file "map.rhai" of the script "common".
fn path(source: &ScriptSource, file: &str) -> String {
    let name = file.strip_suffix(".rhai").unwrap_or(file);
    format!("{}/{name}", source.name)
}

/// The modules' scripts by the path each is imported as: a file is a module of its own.
pub fn compile(
    engine: &Engine,
    sources: &[ScriptSource],
    known: &BTreeSet<String>,
) -> Result<BTreeMap<String, Script>, ScriptError> {
    let mut scripts = BTreeMap::new();
    for source in sources {
        if source.kind != ScriptKind::Module {
            continue;
        }
        for file in &source.files {
            let path = path(source, &file.name);
            // named in full in errors: another script may have a file called the same
            let named = format!("{path}.rhai");
            let alone = ScriptSource::new(&path, source.kind, [(named, &file.source)]);
            let script = Script::compile(engine, &alone, known)?;
            if scripts.insert(path, script).is_some() {
                return Err(ScriptError::Duplicate {
                    script: source.name.clone(),
                    kind: source.kind,
                });
            }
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

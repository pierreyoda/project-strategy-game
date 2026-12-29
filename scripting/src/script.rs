//! A script: a file, and what it compiles to.

use std::{collections::BTreeSet, fmt::Display};

use rhai::{AST, Engine, Position, Stmt};

use crate::{
    engine::{Hook, ScriptError, ScriptKind},
    imports,
};

/// A script, as a game is started with it: a single file, which has nothing of another it does not import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptSource {
    /// What the script is called in errors and logs, and what a module is imported as: where its file is in the
    /// repository's `scripts/`, "common/map" for `scripts/common/map.rhai`.
    pub name: String,
    pub kind: ScriptKind,
    pub source: String,
}

impl ScriptSource {
    pub fn new(name: impl Into<String>, kind: ScriptKind, source: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind,
            source: source.into(),
        }
    }
}

/// A script, compiled.
pub struct Script {
    pub name: String,
    pub ast: AST,
    /// Its functions, and of its top level the imports alone: to call one of them with the modules it uses,
    /// and without running all the rest again.
    pub functions: AST,
}

impl Script {
    /// Compile a script, which can import nothing but the `modules`: one there is not is refused here, not on the
    /// turn it is missed.
    pub fn compile(
        engine: &Engine,
        source: &ScriptSource,
        modules: &BTreeSet<&str>,
    ) -> Result<Self, ScriptError> {
        let name = source.name.as_str();
        let refusal = |message| ScriptError::Compile {
            script: name.to_string(),
            message,
        };
        let mut ast = engine
            .compile(&source.source)
            .map_err(|error| refusal(located(name, error.err_type(), error.position())))?;
        if let Some((message, position)) = imports::refused(&ast, modules) {
            return Err(refusal(located(name, message, position)));
        }
        ast.set_source(name);
        let imports = ast.statements().iter();
        let imports = imports.filter(|statement| matches!(statement, Stmt::Import(..)));
        let functions = AST::new_with_source(imports.cloned(), ast.shared_lib().clone(), name);
        Ok(Self {
            name: name.to_string(),
            ast,
            functions,
        })
    }

    /// What went wrong, followed by where in the script.
    pub fn located(&self, what: impl Display, position: Position) -> String {
        located(&self.name, what, position)
    }

    /// Whether the script declares `hook`, with its parameters.
    pub fn declares(&self, hook: &Hook) -> bool {
        self.ast
            .iter_functions()
            .any(|function| function.name == hook.name && function.params.len() == hook.params)
    }

    /// Refuse a script that does not declare `hook`, with its parameters.
    pub fn require(&self, hook: &Hook) -> Result<(), ScriptError> {
        if self.declares(hook) {
            Ok(())
        } else {
            Err(ScriptError::MissingHook {
                script: self.name.clone(),
                hook: hook.signature,
            })
        }
    }
}

/// What went wrong in the script `name`, followed by where: its file, and the line in it.
fn located(name: &str, what: impl Display, position: Position) -> String {
    match (position.line(), position.position()) {
        (None, _) => what.to_string(),
        (Some(line), None) => format!("{what} ({name}.rhai, line {line})"),
        (Some(line), Some(column)) => {
            format!("{what} ({name}.rhai, line {line}, position {column})")
        }
    }
}

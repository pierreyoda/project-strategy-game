//! A script: the files it is written in, and what they compile to together.

use std::{collections::BTreeMap, fmt::Display};

use rhai::{AST, Engine, Position};

use crate::engine::{Hook, ScriptError, ScriptKind};

/// One of the files a script is written in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFile {
    /// What the file is called in errors: "roads.rhai".
    pub name: String,
    pub source: String,
}

/// A script, as a game is started with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptSource {
    /// What the script is called in errors and logs.
    pub name: String,
    pub kind: ScriptKind,
    /// The files it is written in. They make a single script: a function of one can be called from
    /// all of them, and their top levels are run one after the other, in this order.
    pub files: Vec<ScriptFile>,
}

impl ScriptSource {
    /// A script out of the name and the source of each of its files.
    pub fn new<N: Into<String>, S: Into<String>>(
        name: impl Into<String>,
        kind: ScriptKind,
        files: impl IntoIterator<Item = (N, S)>,
    ) -> Self {
        Self {
            name: name.into(),
            kind,
            files: files
                .into_iter()
                .map(|(name, source)| ScriptFile {
                    name: name.into(),
                    source: source.into(),
                })
                .collect(),
        }
    }
}

/// A script, compiled: all of its files in one, and which line came from which.
pub struct Script {
    pub name: String,
    pub ast: AST,
    /// Each file, with the lines there are in those before it.
    files: Vec<(String, usize)>,
}

impl Script {
    /// Compile each file on its own - one that ends halfway through a function is refused, rather
    /// than running on into the next - and put them together.
    pub fn compile(engine: &Engine, source: &ScriptSource) -> Result<Self, ScriptError> {
        let mut script = Self {
            name: source.name.clone(),
            ast: AST::empty(),
            files: Vec::new(),
        };
        let mut declared = BTreeMap::new();
        let mut lines = 0;
        for file in &source.files {
            script.files.push((file.name.clone(), lines));
            // all that is known of where an error comes from is its line: numbered on from one file
            // to the next, that tells the file too
            let numbered = "\n".repeat(lines) + file.source.as_str();
            let ast = engine.compile(numbered).map_err(|error| {
                script.refusal(script.located(error.err_type(), error.position()))
            })?;
            // Rhai refuses this within a file, but would keep the last one of two files, silently.
            // A closure is named after what it does, with a `$`: two of a name are the same
            for function in ast.iter_functions().filter(|f| !f.name.contains('$')) {
                let signature = (function.name.to_string(), function.params.len());
                if let Some(other) = declared.insert(signature, &file.name) {
                    return Err(script.refusal(format!(
                        "`fn {}({})` is declared in both {other} and {}",
                        function.name,
                        function.params.join(", "),
                        file.name
                    )));
                }
            }
            script.ast.combine(ast);
            lines += file.source.matches('\n').count() + 1;
        }
        script.ast.set_source(source.name.as_str());
        Ok(script)
    }

    fn refusal(&self, message: String) -> ScriptError {
        ScriptError::Compile {
            script: self.name.clone(),
            message,
        }
    }

    /// What went wrong, followed by where: the file, and the line within it.
    pub fn located(&self, what: impl Display, position: Position) -> String {
        let found = position.line().and_then(|line| {
            let (file, before) = self.files.iter().rfind(|(_, before)| *before < line)?;
            Some((file, line - before))
        });
        match (found, position.position()) {
            (None, _) => what.to_string(),
            (Some((file, line)), None) => format!("{what} ({file}, line {line})"),
            (Some((file, line)), Some(column)) => {
                format!("{what} ({file}, line {line}, position {column})")
            }
        }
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

#[cfg(test)]
mod tests {
    use rhai::Engine;

    use super::{Script, ScriptSource};
    use crate::engine::{ScriptError, ScriptKind};

    fn compile(files: &[(&str, &str)]) -> Result<Script, ScriptError> {
        let source = ScriptSource::new("split", ScriptKind::Ai, files.iter().copied());
        Script::compile(&Engine::new(), &source)
    }

    fn refusal(files: &[(&str, &str)]) -> String {
        match compile(files) {
            Err(ScriptError::Compile { script, message }) => {
                assert_eq!(script, "split");
                message
            }
            Err(other) => panic!("expected a refusal to compile, got {other:?}"),
            Ok(_) => panic!("expected a refusal to compile, it went through"),
        }
    }

    #[test]
    fn test_the_files_of_a_script_call_each_other_whatever_their_order() {
        let script = compile(&[
            ("a.rhai", "fn first() { second() + 1 }"),
            ("b.rhai", "fn second() { third() + 1 }"),
            ("c.rhai", "fn third() { 1 }"),
        ])
        .unwrap();
        let mut scope = rhai::Scope::new();
        let result = Engine::new().call_fn::<rhai::INT>(&mut scope, &script.ast, "first", ());
        assert_eq!(result.unwrap(), 3);
    }

    #[test]
    fn test_the_top_levels_run_in_the_order_of_the_files() {
        let script = compile(&[
            ("b.rhai", "let said = \"b\";"),
            ("a.rhai", "said += \"a\";"),
            ("c.rhai", "said + \"c\""),
        ])
        .unwrap();
        let result = Engine::new().eval_ast::<String>(&script.ast);
        assert_eq!(result.unwrap(), "bac");
    }

    #[test]
    fn test_a_syntax_error_names_its_file_and_the_line_in_it() {
        // with and without a last line break
        for first in ["fn one() {}\n\n", "fn one() {}\n"] {
            let message = refusal(&[
                ("a.rhai", first),
                ("b.rhai", "fn two() {\n    let\n}"),
                ("c.rhai", "fn three() {}"),
            ]);
            assert!(
                message.ends_with("(b.rhai, line 3, position 1)"),
                "{message}"
            );
        }
    }

    #[test]
    fn test_a_file_that_ends_halfway_does_not_run_on_into_the_next() {
        let message = refusal(&[("a.rhai", "fn one() {\n"), ("b.rhai", "}")]);
        assert!(message.contains("(a.rhai, "), "{message}");
        // nor does a comment it never closes take the next file with it
        let script = compile(&[("a.rhai", "fn one() {}\n/* "), ("b.rhai", "fn two() {}")]).unwrap();
        assert_eq!(script.ast.iter_functions().count(), 2);
    }

    #[test]
    fn test_a_function_two_files_declare_is_refused() {
        let message = refusal(&[
            ("a.rhai", "fn amount(figures, resource) { 1 }"),
            ("b.rhai", "fn amount(figures, resource) { 2 }"),
        ]);
        assert_eq!(
            message,
            "`fn amount(figures, resource)` is declared in both a.rhai and b.rhai"
        );
        // told apart by their parameters, as within a file, and the same closure twice is no clash
        compile(&[
            ("a.rhai", "fn amount(figures) { figures.map(|f| f + 1) }"),
            (
                "b.rhai",
                "fn amount(figures, resource) { figures.map(|f| f + 1) }",
            ),
        ])
        .unwrap();
    }
}

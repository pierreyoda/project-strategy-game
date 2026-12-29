//! What a script has of the others: what it imports, and nothing else.
//!
//! Rhai does not see to it. A function finds those of whatever script called it, and that one's imports: one that
//! forgot an import would do without as long as it is called from a script that has it, and fail from any other. It
//! is refused as the scripts are loaded instead, wherever it is called from.

use std::collections::{BTreeMap, BTreeSet};

use rhai::{AST, ASTNode, Expr, FnCallExpr, Namespace, Position, ScriptFnMetadata, Stmt};

use crate::{engine::ScriptError, script::Script};

/// What is wrong with the imports of a script, if anything is, and where: one names one of the `modules`.
pub fn refused(ast: &AST, modules: &BTreeSet<&str>) -> Option<(String, Position)> {
    let mut refused = None;
    ast.walk(&mut |nodes| {
        if let Some(ASTNode::Stmt(Stmt::Import(import, position))) = nodes.last() {
            let message = match &import.0 {
                Expr::StringConstant(path, _) if modules.contains(path.as_str()) => return true,
                Expr::StringConstant(path, _) => match likely(path, modules).as_slice() {
                    [] => format!("there is no module `{path}`, nor any other"),
                    likely => format!(
                        "there is no module `{path}`: there is {}",
                        likely.join(", ")
                    ),
                },
                // one that depends on a variable has none to go by when a hook is called
                _ => "an import names its module in full, like `import \"common/map\" as map;`"
                    .to_string(),
            };
            refused = Some((message, *position));
        }
        refused.is_none()
    });
    refused
}

/// The modules an import of `path` may have meant: those whose file is called the same, or all there are.
fn likely<'a>(path: &str, modules: &BTreeSet<&'a str>) -> Vec<&'a str> {
    let same = called(file(path), modules);
    if same.is_empty() {
        modules.iter().copied().collect()
    } else {
        same
    }
}

/// The modules whose file is called `name`.
fn called<'a>(name: &str, modules: &BTreeSet<&'a str>) -> Vec<&'a str> {
    let called = modules.iter().filter(|module| file(module) == name);
    called.copied().collect()
}

/// "map", for "common/map".
fn file(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Refuse a game's `scripts` if one uses a function of another without saying where it has it from, or a module it
/// does not import itself.
///
/// But for a function called as a method: what `orders.trade(deal)` is depends on what `orders` is.
pub fn check(scripts: &[&Script], modules: &BTreeSet<&str>) -> Result<(), ScriptError> {
    let mut declared = Declared::new();
    for script in scripts {
        for function in functions(&script.ast) {
            let homes = declared.entry(function.name).or_default();
            homes.push((function.params.len(), &script.name));
        }
    }
    for script in scripts {
        if let Some((message, position)) = borrowed(script, &declared, modules) {
            return Err(ScriptError::Compile {
                script: script.name.clone(),
                message: script.located(message, position),
            });
        }
    }
    Ok(())
}

/// Every function of the game's scripts by its name: how many parameters it takes, and whose it is.
type Declared<'a> = BTreeMap<&'a str, Vec<(usize, &'a str)>>;

/// The functions a script declares, but for its closures.
fn functions(ast: &AST) -> impl Iterator<Item = ScriptFnMetadata<'_>> {
    ast.iter_functions().filter(|f| !f.name.contains('$'))
}

/// The first thing a script uses of another without importing it, if there is any, and where.
fn borrowed(
    script: &Script,
    declared: &Declared<'_>,
    modules: &BTreeSet<&str>,
) -> Option<(String, Position)> {
    let mut imported = BTreeSet::new();
    script.ast.walk(&mut |nodes| {
        if let Some(ASTNode::Stmt(Stmt::Import(import, _))) = nodes.last() {
            imported.insert(import.1.name.to_string());
        }
        true
    });
    let unknown = |namespace: &Namespace| {
        let name = namespace.root();
        (name != "global" && !imported.contains(name)).then(|| not_imported(name, modules))
    };
    // told apart by their parameters, unless it is only named, to be called later
    let others = |name: &str, params: Option<usize>| {
        let homes = declared.get(name)?.iter();
        let homes = homes.filter(|(takes, _)| params.is_none_or(|params| params == *takes));
        let homes: Vec<&str> = homes.map(|(_, home)| *home).collect();
        (!homes.is_empty() && !homes.contains(&script.name.as_str()))
            .then(|| not_its_own(name, &homes, modules))
    };
    let of_call = |call: &FnCallExpr| {
        if call.is_qualified() {
            unknown(&call.namespace)
        } else {
            others(&call.name, Some(call.args.len()))
        }
    };

    let mut refused = None;
    // `params` are those of the function that is looked at, with what it takes from around it if it is a closure
    let mut look = |ast: &AST, params: &[&str]| {
        ast.walk(&mut |nodes| {
            let found = match nodes.last() {
                Some(ASTNode::Stmt(Stmt::FnCall(call, position)))
                | Some(ASTNode::Expr(Expr::FnCall(call, position))) => {
                    of_call(call).map(|message| (message, *position))
                }
                Some(ASTNode::Expr(Expr::Variable(variable, near, position))) => {
                    let (far, name, namespace, _) = &**variable;
                    let message = if !namespace.is_empty() {
                        unknown(namespace)
                    } else if far.is_some() || near.is_some() || params.contains(&name.as_str()) {
                        // a variable of its own
                        None
                    } else {
                        others(name, None)
                    };
                    message.map(|message| (message, *position))
                }
                _ => None,
            };
            if refused.is_none() {
                refused = found;
            }
            refused.is_none()
        });
    };
    look(&script.ast.clone_statements_only(), &[]);
    for function in script.ast.iter_functions() {
        let (name, params) = (function.name, function.params.len());
        // `clone_functions_only_filtered` would do, but for Rhai 1.27 leaving them all in
        let mut alone = script.ast.clone_functions_only();
        alone.retain_functions(|_, _, other, takes| other == name && takes == params);
        look(&alone, &function.params);
    }
    refused
}

fn not_imported(name: &str, modules: &BTreeSet<&str>) -> String {
    match called(name, modules).as_slice() {
        [] => format!("`{name}` is nothing this script imports"),
        [module, ..] => format!(
            "`{name}` is nothing this script imports: that takes `import \"{module}\" as {name};`"
        ),
    }
}

fn not_its_own(name: &str, homes: &[&str], modules: &BTreeSet<&str>) -> String {
    let whose = homes.join("` and `");
    match homes.iter().find(|home| modules.contains(**home)) {
        Some(home) => {
            let alias = file(home);
            format!(
                "`{name}` is not a function of this script but of `{whose}`: that takes \
                 `import \"{home}\" as {alias};`, and to call it `{alias}::{name}`"
            )
        }
        None => format!(
            "`{name}` is not a function of this script but of `{whose}`, which is no module to import"
        ),
    }
}

//! Choosing, for a script: what the options are and what each is worth is its to say. See `asterra_ai::choice`.

use rhai::{Array, Dynamic, Engine, EvalAltResult, FnPtr, INT, Map, NativeCallContext};

use asterra_ai::choice::{self, Fit, WHOLE};

use super::ScriptResult;

pub fn register(engine: &mut Engine) {
    engine
        .register_fn("rank", rank)
        .register_fn(
            "pick",
            // the best of them alone, `()` when none is worth anything
            |context: NativeCallContext,
             options: Array,
             current: Dynamic,
             bonus: INT,
             score: FnPtr|
             -> ScriptResult<Dynamic> {
                let ranked = rank(context, options, current, bonus, score)?;
                Ok(ranked.into_iter().next().unwrap_or(Dynamic::UNIT))
            },
        )
        .register_fn("assign", assign);
}

/// The options worth anything, the best first: `[#{ option, score, why }]`.
///
/// `score` says what one is worth, in figures by name, each in percent - `#{ value: 80, chance: 50 }` - which are
/// multiplied: one at zero rules the option out. The `current` choice, told by its `key`, gets `bonus` percent on top,
/// for a mind not to change over nothing. `score` comes out of a million, `why` tells what made it.
fn rank(
    context: NativeCallContext,
    options: Array,
    current: Dynamic,
    bonus: INT,
    score: FnPtr,
) -> ScriptResult<Array> {
    let current = key_of(&current).or_else(|| current.is_string().then(|| current.clone()));
    let mut scores = Vec::with_capacity(options.len());
    let mut reasons = Vec::with_capacity(options.len());
    for option in &options {
        let figures: Map = score.call_within_context(&context, (option.clone(),))?;
        let mut told = Vec::with_capacity(figures.len());
        let mut factors = Vec::with_capacity(figures.len());
        for (name, figure) in &figures {
            let figure = whole(figure, || format!("the score's `{name}`"))?;
            told.push(format!("{name} {figure}"));
            factors.push(figure);
        }
        let is_current = current
            .as_ref()
            .zip(key_of(option))
            .is_some_and(|(current, key)| current.to_string() == key.to_string());
        let bonus = if is_current { bonus } else { 0 };
        let mut why = told.join(" x ");
        if bonus != 0 {
            why += &format!(", {bonus:+}% as the current one");
        }
        scores.push(choice::score(&factors, bonus));
        reasons.push(why);
    }
    let ranked = choice::rank(scores).into_iter();
    Ok(ranked
        .map(|rated| {
            let mut entry = Map::new();
            entry.insert("option".into(), options[rated.option].clone());
            entry.insert("score".into(), rated.score.into());
            let tenths = rated.score / (WHOLE / 1_000);
            let why = &reasons[rated.option];
            let why = format!("{why} = {}.{}%", tenths / 10, tenths % 10);
            entry.insert("why".into(), why.into());
            Dynamic::from_map(entry)
        })
        .collect())
}

/// Who goes for which task, the first task served first: `[#{ task, units, brings }]`, one for each.
///
/// A task is a map with what it `needs`. `fit` says what a unit is for one: `()` for nothing, how well it suits it,
/// or `#{ suits, brings }` for one that brings more than 1 of what is needed.
fn assign(
    context: NativeCallContext,
    tasks: Array,
    units: Array,
    fit: FnPtr,
) -> ScriptResult<Array> {
    let needs = tasks.iter().map(|task| {
        let task = task.read_lock::<Map>();
        let needs = task.as_ref().and_then(|task| task.get("needs"));
        let needs = needs.ok_or("a task is a map with what it `needs`")?;
        whole(needs, || "what a task `needs`".to_string())
    });
    let needs: Vec<INT> = needs.collect::<ScriptResult<_>>()?;
    let groups = choice::assign(&needs, units.len(), |task, unit| {
        let args = (tasks[task].clone(), units[unit].clone());
        fit_from(&fit.call_within_context::<Dynamic>(&context, args)?)
    })?;
    let groups = groups.into_iter().zip(&tasks);
    Ok(groups
        .map(|(group, task)| {
            let mut entry = Map::new();
            entry.insert("task".into(), task.clone());
            let members = group.members.iter().map(|&unit| units[unit].clone());
            entry.insert("units".into(), Dynamic::from_array(members.collect()));
            entry.insert("brings".into(), group.brings.into());
            Dynamic::from_map(entry)
        })
        .collect())
}

fn fit_from(told: &Dynamic) -> Result<Option<Fit>, Box<EvalAltResult>> {
    if told.is_unit() {
        return Ok(None);
    }
    let Some(map) = told.read_lock::<Map>() else {
        let suits = whole(told, || "how well a unit suits a task".to_string())?;
        return Ok(Some(Fit { suits, brings: 1 }));
    };
    let field = |name: &str| {
        let value = map.get(name).cloned().unwrap_or(Dynamic::UNIT);
        whole(&value, || format!("a unit's `{name}`"))
    };
    Ok(Some(Fit {
        suits: field("suits")?,
        brings: field("brings")?,
    }))
}

fn key_of(option: &Dynamic) -> Option<Dynamic> {
    option.read_lock::<Map>()?.get("key").cloned()
}

/// Whole numbers alone: what they come to is the same in every build.
fn whole(value: &Dynamic, what: impl Fn() -> String) -> ScriptResult<INT> {
    value
        .as_int()
        .map_err(|_| format!("{} has to be a whole number, not {value}", what()).into())
}

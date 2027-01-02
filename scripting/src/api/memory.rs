//! What a script keeps from one call to the next, as it writes it and as it reads it back: see `core`'s `memory`.

use std::collections::BTreeMap;

use rhai::{Array, Dynamic, Engine, Map};

use asterra_core::simulation::memory::{Memory, Plain};

use super::ScriptResult;

/// How deep the lists and maps it keeps go, at most: one that holds itself has no bottom.
const DEEPEST: usize = 16;

/// A script's value, or why it is not one to remember, in the words of the engine it runs on.
pub fn plain_from(value: &Dynamic, engine: &Engine) -> ScriptResult<Plain> {
    read(value, engine, DEEPEST)
}

/// All it remembers, as `#{ goal: ... }`. A name there is nothing under reads as `()`.
pub fn remembered(memory: &Memory) -> Map {
    map_of(memory.all())
}

fn read(value: &Dynamic, engine: &Engine, depth: usize) -> ScriptResult<Plain> {
    if value.is_unit() {
        return Ok(Plain::Nothing);
    }
    if let Ok(flag) = value.as_bool() {
        return Ok(Plain::Flag(flag));
    }
    if let Ok(count) = value.as_int() {
        return Ok(Plain::Count(count));
    }
    if let Ok(figure) = value.as_float() {
        return Ok(Plain::Figure(figure));
    }
    if value.is_string() {
        return Ok(Plain::Text(value.to_string()));
    }
    let Some(depth) = depth.checked_sub(1) else {
        return Err(format!("lists and maps more than {DEEPEST} deep are not remembered").into());
    };
    if let Some(list) = value.read_lock::<Array>() {
        let list = list.iter().map(|value| read(value, engine, depth));
        return Ok(Plain::List(list.collect::<ScriptResult<_>>()?));
    }
    if let Some(map) = value.read_lock::<Map>() {
        let map = map
            .iter()
            .map(|(name, value)| Ok((name.to_string(), read(value, engine, depth)?)));
        return Ok(Plain::Map(map.collect::<ScriptResult<_>>()?));
    }
    Err(format!(
        "only numbers, text, lists and maps are remembered, not a {}",
        engine.map_type_name(value.type_name())
    )
    .into())
}

fn to_dynamic(value: &Plain) -> Dynamic {
    match value {
        Plain::Nothing => Dynamic::UNIT,
        Plain::Flag(flag) => (*flag).into(),
        Plain::Count(count) => (*count).into(),
        Plain::Figure(figure) => (*figure).into(),
        Plain::Text(text) => text.as_str().into(),
        Plain::List(list) => Dynamic::from_array(list.iter().map(to_dynamic).collect()),
        Plain::Map(map) => Dynamic::from_map(map_of(map)),
    }
}

fn map_of(map: &BTreeMap<String, Plain>) -> Map {
    map.iter()
        .map(|(name, value)| (name.as_str().into(), to_dynamic(value)))
        .collect()
}

#[cfg(test)]
mod tests {
    use rhai::{Array, Dynamic, Engine, Map};

    use super::{Memory, plain_from, remembered};

    #[test]
    fn test_plain_data_survives_the_round_trip() {
        let mut goal = Map::new();
        goal.insert(
            "tile".into(),
            Dynamic::from_array(vec![3.into(), (-2).into()]),
        );
        goal.insert("score".into(), 1.5.into());
        goal.insert("taken".into(), false.into());
        goal.insert("nothing".into(), Dynamic::UNIT);
        let mut memory = Memory::default();
        let plain = plain_from(&Dynamic::from_map(goal.clone()), &Engine::new_raw()).unwrap();
        memory.keep("goal".to_string(), plain).unwrap();
        let read = remembered(&memory);
        assert_eq!(
            read["goal"].to_string(),
            Dynamic::from_map(goal).to_string()
        );
    }

    #[test]
    fn test_what_is_not_plain_or_has_no_end_is_refused() {
        #[derive(Clone)]
        struct Handle;
        let handle = Dynamic::from_array(vec![Dynamic::from(Handle)]);
        let refused = plain_from(&handle, &Engine::new_raw())
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains("only numbers, text, lists and maps"),
            "{refused}"
        );

        let mut deep = Dynamic::from_array(Array::new());
        for _ in 0..20 {
            deep = Dynamic::from_array(vec![deep]);
        }
        assert!(plain_from(&deep, &Engine::new_raw()).is_err());
    }
}

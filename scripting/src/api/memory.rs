//! What a script keeps from one `plan` to the next.
//!
//! A script starts from nothing every time it is called: this is all it can hold on to. Plain data only -
//! numbers, text, lists and maps of them - and never a function or a handle on something of the host's: a game
//! is played again out of it, and can be saved with it.

use std::collections::BTreeMap;

use rhai::{Array, Dynamic, Engine, FLOAT, INT, Map};

use super::ScriptResult;

/// How many names a script keeps something under, at most.
const MOST_NAMES: usize = 256;
/// How deep the lists and maps it keeps go, at most: one that holds itself has no bottom.
const DEEPEST: usize = 16;

/// What a script asked to remember, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory(BTreeMap<String, Plain>);

impl Memory {
    /// Keep something in place of what was under its name, or forget it for `()`.
    pub fn keep(&mut self, name: String, value: Plain) -> ScriptResult<()> {
        if value == Plain::Nothing {
            self.0.remove(&name);
            return Ok(());
        }
        if self.0.len() >= MOST_NAMES && !self.0.contains_key(&name) {
            return Err(format!(
                "`{name}` cannot be remembered on top of {MOST_NAMES} other names: forget one with `()`"
            )
            .into());
        }
        self.0.insert(name, value);
        Ok(())
    }

    /// All of it, as `#{ goal: ... }`. A name there is nothing under reads as `()`.
    pub fn to_map(&self) -> Map {
        map_of(&self.0)
    }
}

/// Data that means the same in another game, and on another day.
#[derive(Clone, Debug, PartialEq)]
pub enum Plain {
    Nothing,
    Flag(bool),
    Count(INT),
    Figure(FLOAT),
    Text(String),
    List(Vec<Plain>),
    Map(BTreeMap<String, Plain>),
}

impl Plain {
    /// A script's value, or why it is not one to remember, in the words of the engine it runs on.
    pub fn from_dynamic(value: &Dynamic, engine: &Engine) -> ScriptResult<Self> {
        Self::read(value, engine, DEEPEST)
    }

    fn read(value: &Dynamic, engine: &Engine, depth: usize) -> ScriptResult<Self> {
        if value.is_unit() {
            return Ok(Self::Nothing);
        }
        if let Ok(flag) = value.as_bool() {
            return Ok(Self::Flag(flag));
        }
        if let Ok(count) = value.as_int() {
            return Ok(Self::Count(count));
        }
        if let Ok(figure) = value.as_float() {
            return Ok(Self::Figure(figure));
        }
        if value.is_string() {
            return Ok(Self::Text(value.to_string()));
        }
        let Some(depth) = depth.checked_sub(1) else {
            return Err(
                format!("lists and maps more than {DEEPEST} deep are not remembered").into(),
            );
        };
        if let Some(list) = value.read_lock::<Array>() {
            let list = list.iter().map(|value| Self::read(value, engine, depth));
            return Ok(Self::List(list.collect::<ScriptResult<_>>()?));
        }
        if let Some(map) = value.read_lock::<Map>() {
            let map = map
                .iter()
                .map(|(name, value)| Ok((name.to_string(), Self::read(value, engine, depth)?)));
            return Ok(Self::Map(map.collect::<ScriptResult<_>>()?));
        }
        Err(format!(
            "only numbers, text, lists and maps are remembered, not a {}",
            engine.map_type_name(value.type_name())
        )
        .into())
    }

    fn to_dynamic(&self) -> Dynamic {
        match self {
            Self::Nothing => Dynamic::UNIT,
            Self::Flag(flag) => (*flag).into(),
            Self::Count(count) => (*count).into(),
            Self::Figure(figure) => (*figure).into(),
            Self::Text(text) => text.as_str().into(),
            Self::List(list) => Dynamic::from_array(list.iter().map(Self::to_dynamic).collect()),
            Self::Map(map) => Dynamic::from_map(map_of(map)),
        }
    }
}

fn map_of(map: &BTreeMap<String, Plain>) -> Map {
    map.iter()
        .map(|(name, value)| (name.as_str().into(), value.to_dynamic()))
        .collect()
}

#[cfg(test)]
mod tests {
    use rhai::{Array, Dynamic, Engine, Map};

    use super::{MOST_NAMES, Memory, Plain};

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
        let plain =
            Plain::from_dynamic(&Dynamic::from_map(goal.clone()), &Engine::new_raw()).unwrap();
        memory.keep("goal".to_string(), plain).unwrap();
        let read = memory.to_map();
        assert_eq!(
            read["goal"].to_string(),
            Dynamic::from_map(goal).to_string()
        );
    }

    #[test]
    fn test_nothing_takes_the_place_of_what_there_was() {
        let mut memory = Memory::default();
        memory.keep("goal".to_string(), Plain::Count(3)).unwrap();
        memory.keep("goal".to_string(), Plain::Nothing).unwrap();
        assert_eq!(memory, Memory::default());
    }

    #[test]
    fn test_what_is_not_plain_or_has_no_end_is_refused() {
        #[derive(Clone)]
        struct Handle;
        let handle = Dynamic::from_array(vec![Dynamic::from(Handle)]);
        let refused = Plain::from_dynamic(&handle, &Engine::new_raw())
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
        assert!(Plain::from_dynamic(&deep, &Engine::new_raw()).is_err());
    }

    #[test]
    fn test_there_are_only_so_many_names() {
        let mut memory = Memory::default();
        for name in 0..MOST_NAMES {
            memory.keep(name.to_string(), Plain::Flag(true)).unwrap();
        }
        assert!(memory.keep("more".to_string(), Plain::Flag(true)).is_err());
        memory.keep("7".to_string(), Plain::Flag(false)).unwrap();
        memory.keep("7".to_string(), Plain::Nothing).unwrap();
        memory.keep("more".to_string(), Plain::Flag(true)).unwrap();
    }
}

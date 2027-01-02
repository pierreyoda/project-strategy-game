//! What a script keeps from one time it is called to the next.
//!
//! A script starts from nothing every time: this is all it can hold on to. Plain data only - numbers, text, lists
//! and maps of them - and never a function or a handle on something of the host's: a game is played again out of it,
//! and can be saved with it.

use std::collections::BTreeMap;

/// How many names something is kept under, at most.
const MOST_NAMES: usize = 256;

/// What a script asked to remember, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory(BTreeMap<String, Plain>);

impl Memory {
    /// Keep something in place of what was under its name, or forget it for `Plain::Nothing`. Refused past so many
    /// names.
    pub fn keep(&mut self, name: String, value: Plain) -> Result<(), String> {
        if value == Plain::Nothing {
            self.0.remove(&name);
            return Ok(());
        }
        if self.0.len() >= MOST_NAMES && !self.0.contains_key(&name) {
            return Err(format!(
                "`{name}` cannot be remembered on top of {MOST_NAMES} other names: forget one with `()`"
            ));
        }
        self.0.insert(name, value);
        Ok(())
    }

    /// All of it, by name.
    pub fn all(&self) -> &BTreeMap<String, Plain> {
        &self.0
    }
}

/// Data that means the same in another game, and on another day.
#[derive(Clone, Debug, PartialEq)]
pub enum Plain {
    Nothing,
    Flag(bool),
    Count(i64),
    Figure(f64),
    Text(String),
    List(Vec<Plain>),
    Map(BTreeMap<String, Plain>),
}

#[cfg(test)]
mod tests {
    use super::{MOST_NAMES, Memory, Plain};

    #[test]
    fn test_nothing_takes_the_place_of_what_there_was() {
        let mut memory = Memory::default();
        memory.keep("goal".to_string(), Plain::Count(3)).unwrap();
        memory.keep("goal".to_string(), Plain::Nothing).unwrap();
        assert_eq!(memory, Memory::default());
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

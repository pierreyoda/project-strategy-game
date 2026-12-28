//! The default AI against itself, on the map a duel is played on and with the very scripts the client sends.
//!
//! Ignored, for the time a batch of whole games takes. To see how it plays:
//!
//! `cargo test --release -p asterra_wasm_bridge duels -- --ignored --nocapture`
//!
//! `DUELS` games of at most `TURNS` turns, from the seed `SEED` on. Two versions of the scripts, or of the
//! engine, play the same games when the last column is the same.

use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    thread,
};

use asterra_core::{
    game::{ai::ControllerSlot, events::GameEvent, session::GameSession as CoreSession},
    simulation::ids::{EntityIndex, NationId},
};
use asterra_scripting::{ScriptEngine, ScriptSource};

use crate::{core::GameSession, default_scripts};

/// The map of a duel, like `DUEL_MAP` in the client.
const MAP: (i16, i16) = (60, 40);

/// How a game went.
struct Played {
    seed: u32,
    /// Who won, and on which turn; `None` for a game nobody won in time.
    won: Option<(NationId, u32)>,
    /// The orders each nation gave, by kind.
    orders: [BTreeMap<String, usize>; 2],
    /// The orders that were refused, and what the scripts had to say: neither is expected.
    refused: Vec<String>,
    said: Vec<String>,
    /// The same for two games only if every order was.
    print: u64,
}

/// The default scripts, as the client sends them.
fn scripts() -> serde_json::Value {
    let script = |name: &str, kind: &str, files: default_scripts::Files| {
        let files: Vec<serde_json::Value> = files
            .iter()
            .map(|(name, source)| serde_json::json!({ "name": name, "source": source }))
            .collect();
        serde_json::json!({ "name": name, "kind": kind, "files": files })
    };
    serde_json::json!([
        script("common", "module", default_scripts::COMMON),
        script("default", "scenario", default_scripts::DEFAULT_SCENARIO),
        script("default_ai", "ai", default_scripts::DEFAULT_AI),
    ])
}

fn play(seed: u32, turns: u32) -> Played {
    let settings = serde_json::json!({
        "seed": seed, "columns": MAP.0, "rows": MAP.1, "nations": 2, "layout": "duel", "scripts": scripts(),
    });
    let Ok(game) = GameSession::new_game(&settings.to_string()) else {
        panic!("the settings are valid");
    };
    let mut session: CoreSession = game.into_core();
    // the local player's nation too
    let sources: Vec<crate::wire::ScriptSourceWire> =
        serde_json::from_value(scripts()).expect("as they were sent");
    let sources: Vec<ScriptSource> = sources.into_iter().map(ScriptSource::from).collect();
    let engine = ScriptEngine::load(&sources).expect("they loaded once");
    let first = NationId::from_index(0);
    let controller = engine
        .controller_for(first, session.seed())
        .expect("there is an AI script");
    session.set_controller(first, ControllerSlot::Ai(Box::new(controller)));

    let mut played = Played {
        seed,
        won: None,
        orders: Default::default(),
        refused: Vec::new(),
        said: Vec::new(),
        print: 0,
    };
    while session.turn() <= turns && session.begin_turn().is_ok() {
        while session.is_resolving() {
            session.step(Default::default());
        }
        for event in session.drain_events() {
            match event {
                GameEvent::CommandRejected { nation, reason } => {
                    let turn = session.turn();
                    played.refused.push(format!("{turn}, {nation:?}: {reason}"));
                }
                GameEvent::ControllerLog {
                    nation, message, ..
                } => {
                    let turn = session.turn();
                    played.said.push(format!("{turn}, {nation:?}: {message}"));
                }
                _ => {}
            }
        }
    }
    played.won = session
        .outcome()
        .map(|outcome| (outcome.winner, outcome.turn));
    let mut hasher = DefaultHasher::new();
    for logged in session.command_log() {
        let order = format!("{:?}", logged.command);
        let kind = order.split([' ', '{', '(']).next().unwrap_or_default();
        *played.orders[logged.nation.index()]
            .entry(kind.to_string())
            .or_default() += 1;
        (logged.turn, logged.nation.index(), &order).hash(&mut hasher);
    }
    format!("{:?}", session.world().units()).hash(&mut hasher);
    played.print = hasher.finish();
    played
}

fn asked(name: &str, default: u32) -> u32 {
    let asked = std::env::var(name).ok();
    asked.map_or(default, |asked| asked.parse().expect("a number"))
}

#[test]
#[ignore = "whole games, to run in release and to read"]
fn duels_of_the_default_ai() {
    let (duels, turns, first) = (asked("DUELS", 8), asked("TURNS", 150), asked("SEED", 1));
    let cores = thread::available_parallelism().map_or(1, |cores| cores.get());
    // half of them: the computer has other things to do
    let side_by_side = (cores / 2).max(1) as u32;
    let mut all: Vec<Played> = Vec::new();
    for batch in (0..duels).collect::<Vec<_>>().chunks(side_by_side as usize) {
        thread::scope(|scope| {
            let games: Vec<_> = batch
                .iter()
                .map(|&game| scope.spawn(move || play(first + game, turns)))
                .collect();
            all.extend(games.into_iter().map(|game| game.join().expect("played")));
        });
    }

    for game in &all {
        let won = game.won.map_or("nobody".to_string(), |(nation, turn)| {
            format!("{} on turn {turn}", nation.index() + 1)
        });
        println!("{:>6}  won by {won:<18}  {:016x}", game.seed, game.print);
        for (nation, orders) in game.orders.iter().enumerate() {
            let orders: Vec<String> = orders
                .iter()
                .map(|(kind, n)| format!("{kind} {n}"))
                .collect();
            println!("          {}: {}", nation + 1, orders.join(", "));
        }
        for (what, lines) in [("refused", &game.refused), ("said", &game.said)] {
            for line in lines.iter().take(5) {
                println!("          {what} on {line}");
            }
            if lines.len() > 5 {
                println!("          {what}: {} more", lines.len() - 5);
            }
        }
    }
    let ended = all.iter().filter(|game| game.won.is_some()).count();
    let refused: usize = all.iter().map(|game| game.refused.len()).sum();
    println!("{ended} of {duels} games ended, {refused} orders refused");
}

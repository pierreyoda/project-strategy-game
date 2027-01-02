//! The default AI against itself, on the map a duel is played on and with the very scripts the client sends.
//!
//! Ignored, for the time a batch of whole games takes. To see how it plays:
//!
//! `cargo test --release -p asterra_wasm_bridge duels -- --ignored --nocapture`
//!
//! `DUELS` games of at most `TURNS` turns, from the seed `SEED` on. Two versions of the scripts, or of the
//! engine, play the same games when the last column is the same.
//!
//! The scripts are read as it runs, from the repository's `scripts/` or from the folder `SCRIPTS`; the second
//! nation plays by the AI of the folder `RIVAL`, if there is one: two sets of weights are compared that way. With
//! `EVERY=25`, how each nation stands is told every 25 turns. Of what the scripts say, `LINES` are shown.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    thread,
};

use asterra_core::{
    game::{
        ai::{ControllerSlot, NationView},
        commands::GameCommand,
        events::GameEvent,
        session::GameSession as CoreSession,
    },
    simulation::{
        fog::TileVisibility,
        ids::{EntityIndex, NationId, SimulationID, UnitId},
        nations::Nation,
        raiders::lairs,
        research::Research,
        resources::{Resource, ResourceDataStore},
    },
};
use asterra_scripting::{ScriptEngine, ScriptSource};

use crate::{
    core::GameSession,
    default_scripts::{DEFAULT_AI, DEFAULT_RAIDERS, DEFAULT_SCENARIO},
};

/// The map of a duel, like `DUEL_MAP` in the client.
const MAP: (i16, i16) = (46, 32);

/// How a game went.
struct Played {
    seed: u32,
    /// Who won, and on which turn; `None` for a game nobody won in time.
    won: Option<(NationId, u32)>,
    /// The orders each nation gave, by kind, and then each side of raiders.
    orders: Vec<BTreeMap<String, usize>>,
    /// The orders that were refused, and what the scripts had to say or left undone: neither is expected.
    refused: Vec<String>,
    said: Vec<String>,
    /// The events that happened to each nation, by what they are called, and the longest it went without any.
    happened: [BTreeMap<String, usize>; 2],
    quiet: [u32; 2],
    /// How many lairs there were as it started, and how many of them had someone on them.
    lairs: [usize; 2],
    /// The turns all lairs stood for, one after the other, and those each had someone on it.
    watched: [usize; 2],
    /// How many divisions of the two got to each tier, in order, and no further.
    seasoned: Vec<usize>,
    /// How the nations stood, when asked for.
    stood: Vec<String>,
    /// The same for two games only if every order was.
    print: u64,
}

/// Every script of a folder like the repository's `scripts/`, as the client sends them.
fn scripts(folder: &Path) -> serde_json::Value {
    let read = |of: &str| {
        // a folder made before the raiders were has none of theirs
        if of == "ai/raiders" && !folder.join(of).exists() {
            return Vec::new();
        }
        let entries = fs::read_dir(folder.join(of)).expect("a folder of scripts");
        let paths = entries.map(|entry| entry.expect("a file").path());
        let paths = paths.filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "rhai")
        });
        let files = paths.map(|path| {
            let file = path.file_stem().and_then(|file| file.to_str());
            let name = format!("{of}/{}", file.expect("a name"));
            let kind = match name.as_str() {
                DEFAULT_SCENARIO => "scenario",
                DEFAULT_AI => "ai",
                DEFAULT_RAIDERS => "raiders",
                _ => "module",
            };
            let source = fs::read_to_string(&path).expect("a script");
            serde_json::json!({ "name": name, "kind": kind, "source": source })
        });
        files.collect::<Vec<_>>()
    };
    let folders = [
        "common",
        "ai/common",
        "ai/default",
        "ai/raiders",
        "scenarios/default",
        "scenarios/default/events",
    ];
    folders.into_iter().flat_map(read).collect()
}

fn engine(folder: &Path) -> ScriptEngine {
    let sources: Vec<crate::wire::ScriptSourceWire> =
        serde_json::from_value(scripts(folder)).expect("as they are sent");
    let sources: Vec<ScriptSource> = sources.into_iter().map(ScriptSource::from).collect();
    ScriptEngine::load(&sources).unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
}

/// How a nation stands: what it holds, what it makes a turn, all it has, and what it knows.
fn standing(session: &CoreSession, nation: NationId) -> String {
    let world = session.world();
    let view = NationView::new(world, nation);
    let forecast = view.forecast();
    let stocks = [
        ("cr", Resource::Credits),
        ("me", Resource::Metals),
        ("sa", Resource::SmallArms),
        ("ve", Resource::Vehicles),
    ]
    .map(|(name, resource)| {
        let held = view
            .stockpile()
            .map_or(0, |stock| stock.quantity_of(resource));
        let change = forecast.stocks.get(&resource);
        let change = change.map_or(0, |turn| i64::from(turn.gained) - i64::from(turn.spent));
        format!("{name} {held}{change:+}")
    });
    let count = |of: Vec<&SimulationID>| {
        let mut counts = BTreeMap::<String, usize>::new();
        for id in of {
            *counts.entry(format!("{id}")).or_default() += 1;
        }
        let counts = counts.iter().map(|(id, n)| format!("{n} {id}"));
        counts.collect::<Vec<_>>().join(", ")
    };
    let settlements = view.own_settlements().map(|(id, seat)| {
        let people = forecast.people.iter().find(|told| told.settlement == id);
        let people = people.map_or(0, |told| told.people);
        format!("{} of {people}", seat.stage().name())
    });
    let research = view.research().map_or_else(String::new, |research| {
        let known = research.known().count();
        let points = forecast.research.hundredths() as f64 / 100.0;
        format!(" | knows {known}, {points} points a turn")
    });
    format!(
        "{} | {} | {} | {}{research}",
        stocks.join(" "),
        settlements.collect::<Vec<_>>().join(", "),
        count(view.own_buildings().map(|(_, it)| it.template()).collect()),
        count(view.own_units().map(|(_, it)| it.template()).collect()),
    )
}

/// How many lairs there are, and how many of them have one of their raiders on them.
fn lairs_held(session: &CoreSession) -> [usize; 2] {
    let world = session.world();
    let buildings = world.buildings().iter();
    let lairs = buildings.filter(|(_, building)| building.as_lair().is_some());
    lairs.fold([0, 0], |[all, held], (id, lair)| {
        let mut raiders = lairs::raiders_of(world, id);
        let is_held = raiders.any(|(_, unit)| unit.position() == lair.position());
        [all + 1, held + usize::from(is_held)]
    })
}

fn play(seed: u32, turns: u32, every: u32, folders: &[PathBuf; 2]) -> Played {
    // first, for what is wrong with a script to be told: the bridge only tells a browser
    let engines = folders.each_ref().map(|folder| engine(folder));
    let settings = serde_json::json!({
        "seed": seed, "columns": MAP.0, "rows": MAP.1, "nations": 2, "layout": "duel",
        "scripts": scripts(&folders[0]),
    });
    let Ok(game) = GameSession::new_game(&settings.to_string()) else {
        panic!("the settings are valid");
    };
    let mut session: CoreSession = game.into_core();
    // the local player's nation too
    let nations = [0, 1].map(NationId::from_index);
    for (nation, engine) in nations.into_iter().zip(&engines) {
        let controller = engine.controller_for(nation, session.seed());
        let controller = Box::new(controller.expect("there is an AI script"));
        session.set_controller(nation, ControllerSlot::Ai(controller));
    }

    let mut played = Played {
        seed,
        won: None,
        orders: vec![BTreeMap::new(); session.world().nations().iter().count()],
        refused: Vec::new(),
        said: Vec::new(),
        happened: Default::default(),
        quiet: [0; 2],
        lairs: lairs_held(&session),
        watched: [0; 2],
        seasoned: vec![0; session.world().tiers().iter().count()],
        stood: Vec::new(),
        print: 0,
    };
    let seats = nations.map(|nation| {
        let view = NationView::new(session.world(), nation);
        view.own_settlements()
            .next()
            .map(|(_, seat)| seat.position())
    });
    if let [Some(one), Some(other)] = seats {
        let apart = session.world().shape().distance(one, other);
        played.stood.push(format!("{apart} tiles apart"));
    }
    // the last turn something happened to each
    let mut last = [session.turn(); 2];
    // the best tier of each division there is
    let mut ranks = HashMap::<UnitId, usize>::new();
    // when each first knew of where the other lives
    let mut found = [None; 2];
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
                GameEvent::IncidentRaised { nation, number, .. } => {
                    let place = nation.index();
                    let holder = session.world().nations().get(nation);
                    let waiting = holder.and_then(|it| it.incidents().waiting_for(number));
                    let id = waiting.map_or("gone", |it| it.incident.name());
                    *played.happened[place].entry(id.to_string()).or_default() += 1;
                    let quiet = session.turn() - last[place];
                    played.quiet[place] = played.quiet[place].max(quiet);
                    last[place] = session.turn();
                }
                GameEvent::ControllerLog {
                    nation, message, ..
                } => {
                    let turn = session.turn();
                    let nation = nation.index() + 1;
                    played.said.push(format!("{turn}, {nation}: {message}"));
                }
                event => {
                    if let Some((nation, line)) = raided(&session, &event) {
                        let (turn, nation) = (session.turn(), nation.index() + 1);
                        played.stood.push(format!("{turn:>3} {nation}: {line}"));
                    }
                }
            }
        }
        for (counted, now) in played.watched.iter_mut().zip(lairs_held(&session)) {
            *counted += now;
        }
        let world = session.world();
        ranks.retain(|&id, &mut rank| {
            let still = world.units().get(id).is_some();
            if !still && let Some(count) = played.seasoned.get_mut(rank) {
                *count += 1;
            }
            still
        });
        for (id, unit) in world.units().iter() {
            if nations.contains(&unit.owner()) {
                let rank = world.tiers().rank_at(unit.experience());
                let best = ranks.entry(id).or_default();
                *best = rank.max(*best);
            }
        }
        for (nation, seat) in nations.into_iter().zip([seats[1], seats[0]]) {
            let view = NationView::new(session.world(), nation);
            let left = |research: &Research| {
                let mut technologies = view.technologies().iter();
                technologies.any(|technology| !research.knows(&technology.id))
            };
            let idle = |research: &&Research| research.queue().is_empty() && left(research);
            if view.research().filter(idle).is_some() {
                let (turn, nation) = (session.turn(), nation.index() + 1);
                played
                    .said
                    .push(format!("{turn}, {nation}: researches nothing"));
            }
            let known =
                seat.is_some_and(|seat| view.visibility(seat) != TileVisibility::Unexplored);
            if known && found[nation.index()].is_none() {
                found[nation.index()] = Some(session.turn());
                let turn = session.turn();
                let line = format!("{turn:>3} {}: found the other", nation.index() + 1);
                played.stood.push(line);
            }
        }
        if every > 0 && session.turn().is_multiple_of(every) {
            for nation in nations {
                played.stood.push(format!(
                    "{:>3} {}: {}",
                    session.turn(),
                    nation.index() + 1,
                    standing(&session, nation)
                ));
            }
        }
    }
    for rank in ranks.into_values() {
        if let Some(count) = played.seasoned.get_mut(rank) {
            *count += 1;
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

/// What raiders did, and to whom.
fn raided(session: &CoreSession, event: &GameEvent) -> Option<(NationId, String)> {
    let world = session.world();
    let side = |id: NationId| world.nations().get(id).map_or("?", Nation::name);
    Some(match event {
        GameEvent::LairFounded { nation, from, .. } => {
            (*nation, format!("a new lair of {}", side(*from)))
        }
        GameEvent::LairCleared {
            nation,
            from,
            level,
            came,
            ..
        } => (
            *nation,
            format!("cleared {} {level}: {came:?}", side(*from)),
        ),
        GameEvent::RaidGathering {
            nation,
            from,
            target,
            ..
        } => {
            let ordered = session.command_log().iter().rev();
            let size = ordered
                .filter(|logged| logged.nation == *from)
                .find_map(|logged| match &logged.command {
                    GameCommand::Raid { with, .. } => Some(with.len()),
                    _ => None,
                });
            let size = size.unwrap_or_default();
            let on = world.tile_coords(*target).and_then(|tile| world.tile(tile));
            let on = on.and_then(|tile| tile.artificial().settlement());
            let on = on.map_or("something else", |_| "a city");
            (*nation, format!("raid of {size} {} on {on}", side(*from)))
        }
        GameEvent::RaidOver {
            nation,
            from,
            beaten,
        } => (*nation, format!("raid over {}, {beaten}", side(*from))),
        GameEvent::SettlementSacked {
            nation,
            stolen,
            left,
            ..
        } => (*nation, format!("sacked {left} {stolen:?}")),
        GameEvent::OutpostRazed { nation, .. } => (*nation, "razed".to_string()),
        _ => return None,
    })
}

fn asked(name: &str, default: u32) -> u32 {
    let asked = std::env::var(name).ok();
    asked.map_or(default, |asked| asked.parse().expect("a number"))
}

#[test]
#[ignore = "whole games, to run in release and to read"]
fn duels_of_the_default_ai() {
    let (duels, turns, first) = (asked("DUELS", 8), asked("TURNS", 150), asked("SEED", 1));
    let (every, lines_told) = (asked("EVERY", 0), asked("LINES", 5) as usize);
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let usual = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts");
    let usual = folder("SCRIPTS").unwrap_or(usual);
    let folders = &[usual.clone(), folder("RIVAL").unwrap_or(usual)];
    let cores = thread::available_parallelism().map_or(1, |cores| cores.get());
    // half of them: the computer has other things to do
    let side_by_side = (cores / 2).max(1) as u32;
    let mut all: Vec<Played> = Vec::new();
    for batch in (0..duels).collect::<Vec<_>>().chunks(side_by_side as usize) {
        thread::scope(|scope| {
            let games: Vec<_> = batch
                .iter()
                .map(|&game| scope.spawn(move || play(first + game, turns, every, folders)))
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
            // nothing happens to raiders
            let Some(happened) = game.happened.get(nation) else {
                continue;
            };
            let happened = happened.iter();
            let happened: Vec<String> = happened.map(|(id, n)| format!("{id} {n}")).collect();
            if !happened.is_empty() {
                let quiet = game.quiet[nation];
                let happened = happened.join(", ");
                println!("             {happened}; {quiet} turns without any at most");
            }
        }
        for (what, lines) in [("refused", &game.refused), ("said", &game.said)] {
            for line in lines.iter().take(lines_told) {
                println!("          {what} on {line}");
            }
            if lines.len() > lines_told {
                println!("          {what}: {} more", lines.len() - lines_told);
            }
        }
        for line in &game.stood {
            println!("          {line}");
        }
    }
    let mut happened = BTreeMap::<&str, usize>::new();
    for (id, n) in all.iter().flat_map(|game| game.happened.iter().flatten()) {
        *happened.entry(id).or_default() += n;
    }
    for (id, n) in happened {
        println!("{n:>6} {id}");
    }
    let told = |of: fn(&Played) -> [usize; 2]| {
        let counts = all.iter().map(of);
        counts.fold([0, 0], |sum, now| [sum[0] + now[0], sum[1] + now[1]])
    };
    let [lairs, held] = told(|game| game.lairs);
    let [stood, watched] = told(|game| game.watched);
    println!(
        "{held} of {lairs} lairs had someone on them at first, and {watched} turns of {stood}"
    );
    let tiers = all.iter().map(|game| game.seasoned.len()).max();
    let reached = (0..tiers.unwrap_or_default()).map(|tier| {
        let counts = all.iter().flat_map(|game| game.seasoned.iter().skip(tier));
        counts.sum::<usize>().to_string()
    });
    let reached: Vec<String> = reached.collect();
    println!("divisions that got to each tier: {}", reached.join(", "));
    let ended = all.iter().filter(|game| game.won.is_some()).count();
    let refused: usize = all.iter().map(|game| game.refused.len()).sum();
    println!("{ended} of {duels} games ended, {refused} orders refused");
}

//! The field, for a script to play orders out on: see `asterra_ai::board` and `asterra_ai::search`.
//!
//! `view.board` is the field as the nation knows it. Nothing a script does with it is done in the game: what it finds
//! to do there, it orders.

use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, FnPtr, INT, Map, NativeCallContext};

use asterra_ai::{
    board::Board,
    search::{Action, Line, Step, Tally, best_turn},
};
use asterra_core::{
    game::state::TileIndex,
    hex_map::coordinates::CubeCoords,
    simulation::{
        experience::is_dug_in,
        ids::{NationId, UnitId},
        military::Unit,
        theatre::Theatre,
    },
};

use super::{
    ScriptResult, coords, entity_id,
    experience::tier_id,
    view::{forecast_figures, id, points, strength, template_name, tile},
};

/// The most turns gone on with after each unit.
const MOST_KEPT: INT = 64;

#[derive(Clone, Debug)]
pub struct ScriptBoard(Rc<Board>);

impl ScriptBoard {
    pub fn new(board: Board) -> Self {
        Self(Rc::new(board))
    }

    /// The units of its nation, or the others.
    fn units(&self, ours: bool) -> Array {
        let nation = self.0.nation();
        let units = self.0.units();
        units
            .filter(|(_, unit)| (unit.owner() == nation) == ours)
            .map(|told| unit_figures(&self.0, told))
            .collect()
    }

    fn spots(&self, unit: UnitId) -> Vec<(CubeCoords, u8)> {
        let shape = self.0.shape();
        let Some(reach) = self.0.reach(unit) else {
            return Vec::new();
        };
        let spots = reach.tiles.iter().zip(&reach.costs);
        spots
            .filter_map(|(&tile, &cost)| Some((shape.coords_at(tile)?, cost)))
            .collect()
    }

    /// Every way a unit has to attack someone this turn: from where it is, or from somewhere it can get to.
    fn attacks(&self, attacker: UnitId) -> Array {
        let Some(unit) = self.0.unit(attacker) else {
            return Array::new();
        };
        let shape = self.0.shape();
        let owner = unit.owner();
        let enemies = self.0.units().filter(|(_, unit)| unit.owner() != owner);
        let enemies: Vec<(UnitId, CubeCoords)> =
            enemies.map(|(id, unit)| (id, unit.position())).collect();
        let ways = self.spots(attacker).into_iter().flat_map(|(from, _)| {
            let next = enemies
                .iter()
                .filter(move |(_, at)| shape.distance(from, *at) == 1);
            next.map(move |&(enemy, _)| (from, enemy))
        });
        ways.map(|(from, enemy)| {
            action_figures(Action {
                to: (from != unit.position()).then_some(from),
                attack: Some(enemy),
            })
        })
        .collect()
    }

    /// The best turn some units could play, out of `#{ units, options, judge, keep }`.
    fn search(&self, context: &NativeCallContext, asked: &Map) -> ScriptResult<Dynamic> {
        let known = ["units", "options", "judge", "keep"];
        let asked = super::Fields::new("a search", asked, &known)?;
        let needed = |name: &str| {
            let value = asked.value(name);
            value.ok_or_else(|| format!("a search needs `{name}`"))
        };
        let function = |name: &str| -> ScriptResult<FnPtr> {
            let function = needed(name)?.clone().try_cast::<FnPtr>();
            function.ok_or_else(|| format!("a search's `{name}` is a function").into())
        };
        let units = needed("units")?.read_lock::<Array>();
        let units = units.ok_or("a search's `units` are a list of unit IDs")?;
        let units = units.iter().map(|unit| {
            let unit = unit.as_int();
            entity_id::<UnitId>(unit.map_err(|_| "a search's `units` are IDs")?, "unit")
        });
        let units: Vec<UnitId> = units.collect::<ScriptResult<_>>()?;
        let (options, judge) = (function("options")?, function("judge")?);
        let keep = needed("keep")?.as_int().unwrap_or(0);
        if !(1..=MOST_KEPT).contains(&keep) {
            return Err(format!("a search keeps from 1 to {MOST_KEPT} turns").into());
        }

        let (best, score) = best_turn(
            &self.0,
            &units,
            keep as usize,
            |line, unit| {
                let board = Self::new(line.board.clone());
                let figures = line
                    .board
                    .unit(unit)
                    .map(|told| unit_figures(&line.board, (unit, told)));
                let args = (board, figures.unwrap_or(Dynamic::UNIT));
                let told: Array = options.call_within_context(context, args)?;
                told.iter().map(action_from).collect::<ScriptResult<_>>()
            },
            |line| {
                let args = (Self::new(line.board.clone()), self.tally_figures(line));
                judge.call_within_context::<INT>(context, args)
            },
        )?;
        let mut told = Map::new();
        told.insert("score".into(), score.into());
        let steps = best.steps.iter().map(step_figures).collect();
        told.insert("steps".into(), Dynamic::from_array(steps));
        told.insert("tally".into(), self.tally_figures(&best));
        told.insert("board".into(), Dynamic::from(Self::new(best.board)));
        Ok(Dynamic::from_map(told))
    }

    /// `#{ lost: 130, inflicted: 210, destroyed: 0, driven_off: 66, taken: [#{ tile, from }], steps: [...] }`.
    fn tally_figures(&self, line: &Line) -> Dynamic {
        let Tally {
            lost,
            inflicted,
            destroyed,
            driven_off,
            taken,
        } = &line.tally;
        let shape = self.0.shape();
        let mut figures = Map::new();
        figures.insert("lost".into(), (*lost).into());
        figures.insert("inflicted".into(), (*inflicted).into());
        figures.insert("destroyed".into(), (*destroyed).into());
        figures.insert("driven_off".into(), (*driven_off).into());
        let taken = taken.iter().filter_map(|&at| {
            let mut prize = Map::new();
            prize.insert("tile".into(), tile(shape.coords_at(at)?));
            prize.insert("from".into(), self.owner_of(at));
            Some(Dynamic::from_map(prize))
        });
        figures.insert("taken".into(), Dynamic::from_array(taken.collect()));
        let steps = line.steps.iter().map(step_figures).collect();
        figures.insert("steps".into(), Dynamic::from_array(steps));
        Dynamic::from_map(figures)
    }

    /// Whose the settlement or the outpost on a tile is, `()` without any.
    fn owner_of(&self, at: TileIndex) -> Dynamic {
        let posts = self.0.posts().map(|post| (post.tile, post.owner));
        let mut held = self.0.seats().chain(posts);
        let held: Option<(_, NationId)> = held.find(|&(tile, _)| tile == at);
        held.map_or(Dynamic::UNIT, |(_, owner)| id(owner).into())
    }
}

fn unit_figures(board: &Board, (unit_id, unit): (UnitId, &Unit)) -> Dynamic {
    let mut figures = Map::new();
    figures.insert("id".into(), id(unit_id).into());
    figures.insert("tile".into(), tile(unit.position()));
    figures.insert("owner".into(), id(unit.owner()).into());
    figures.insert("template".into(), template_name(unit.template()).into());
    figures.insert("movement_left".into(), points(unit.movement_left()).into());
    figures.insert("strength".into(), strength(unit.strength()));
    figures.insert("has_attacked".into(), unit.has_attacked().into());
    figures.insert("dug_in".into(), is_dug_in(board, unit).into());
    let tier = tier_id(board.tiers(), unit.experience());
    figures.insert("tier".into(), tier.into());
    figures.insert(
        "turns_unsupplied".into(),
        INT::from(unit.turns_unsupplied()).into(),
    );
    Dynamic::from_map(figures)
}

/// `#{ to: tile, attack: 12 }`, either being `()` for a unit that does not.
fn action_figures(action: Action) -> Dynamic {
    let mut figures = Map::new();
    figures.insert("to".into(), action.to.map_or(Dynamic::UNIT, tile));
    let attack = action.attack.map(|target| id(target).into());
    figures.insert("attack".into(), attack.unwrap_or(Dynamic::UNIT));
    Dynamic::from_map(figures)
}

fn action_from(told: &Dynamic) -> ScriptResult<Action> {
    let map = told.read_lock::<Map>();
    let map = map.ok_or_else(|| format!("an option is `#{{ to, attack }}`, not {told}"))?;
    let given = |name: &str| map.get(name).filter(|value| !value.is_unit());
    let to = given("to").map(|to| {
        let to = to.read_lock::<Map>();
        coords::from_map(&*to.ok_or("an option's `to` is a tile")?)
    });
    let attack = given("attack").map(|target| {
        let target = target.as_int();
        entity_id::<UnitId>(
            target.map_err(|_| "an option's `attack` is a unit ID")?,
            "unit",
        )
    });
    Ok(Action {
        to: to.transpose()?,
        attack: attack.transpose()?,
    })
}

/// `#{ unit: 3, path: [...], attack: 12 }`: what `orders.move_unit` and `orders.attack_unit` take.
fn step_figures(step: &Step) -> Dynamic {
    let mut figures = Map::new();
    figures.insert("unit".into(), id(step.unit).into());
    let path = step.path.iter().copied().map(tile).collect();
    figures.insert("path".into(), Dynamic::from_array(path));
    let attack = step.attack.map(|target| id(target).into());
    figures.insert("attack".into(), attack.unwrap_or(Dynamic::UNIT));
    Dynamic::from_map(figures)
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<ScriptBoard>("Board")
        // its nation's, those in someone else's charge included
        .register_get("mine", |board: &mut ScriptBoard| board.units(true))
        // the others' in sight
        .register_get("theirs", |board: &mut ScriptBoard| board.units(false))
        .register_fn(
            "unit",
            // `()` for one that is not there, or no longer
            |board: &mut ScriptBoard, unit: INT| -> ScriptResult<Dynamic> {
                let unit = entity_id::<UnitId>(unit, "unit")?;
                let told = board
                    .0
                    .unit(unit)
                    .map(|told| unit_figures(&board.0, (unit, told)));
                Ok(told.unwrap_or(Dynamic::UNIT))
            },
        )
        .register_fn(
            "reachable",
            |board: &mut ScriptBoard, unit: INT| -> ScriptResult<Array> {
                let spots = board.spots(entity_id::<UnitId>(unit, "unit")?).into_iter();
                Ok(spots
                    .map(|(at, cost)| {
                        let mut spot = Map::new();
                        spot.insert("tile".into(), tile(at));
                        spot.insert("cost".into(), points(cost).into());
                        Dynamic::from_map(spot)
                    })
                    .collect())
            },
        )
        .register_fn(
            "attacks",
            // every option it has to attack: `[#{ to, attack }]`, `to` being `()` from where it stands
            |board: &mut ScriptBoard, unit: INT| -> ScriptResult<Array> {
                Ok(board.attacks(entity_id::<UnitId>(unit, "unit")?))
            },
        )
        .register_fn(
            "forecast",
            // like the view's, from where the units are on the board
            |board: &mut ScriptBoard, unit: INT, target: INT| -> ScriptResult<Dynamic> {
                let unit = entity_id::<UnitId>(unit, "unit")?;
                let target = entity_id::<UnitId>(target, "unit")?;
                let told = board.0.forecast(unit, target).ok().flatten();
                Ok(told.as_ref().map_or(Dynamic::UNIT, forecast_figures))
            },
        )
        .register_fn(
            "play",
            // one more unit having played `#{ to, attack }`, as an option of a search is: `#{ board, step, tally }`,
            // or `()` when it cannot do that
            |board: &mut ScriptBoard, unit: INT, action: Map| -> ScriptResult<Dynamic> {
                let unit = entity_id::<UnitId>(unit, "unit")?;
                let action = action_from(&Dynamic::from_map(action))?;
                let Some(line) = Line::new((*board.0).clone()).with(unit, action) else {
                    return Ok(Dynamic::UNIT);
                };
                let mut played = Map::new();
                played.insert("step".into(), step_figures(&line.steps[0]));
                played.insert("tally".into(), board.tally_figures(&line));
                let board = ScriptBoard::new(line.board);
                played.insert("board".into(), Dynamic::from(board));
                Ok(Dynamic::from_map(played))
            },
        )
        .register_fn(
            "search",
            // the best turn some units could play: `#{ score, steps, tally, board }`, without any step when none
            // is better than doing nothing. `options(board, unit)` lists what a unit may do, `judge(board, tally)`
            // says how good a turn looks so far, and `keep` how many are gone on with after each unit
            |context: NativeCallContext,
             board: &mut ScriptBoard,
             asked: Map|
             -> ScriptResult<Dynamic> { board.search(&context, &asked) },
        );
}

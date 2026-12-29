//! A figure for every tile, for a script to work out and to look into: see `asterra_ai::tile_map`.
//!
//! Made by the view - `view.tile_map()`, `view.ways_from(...)` - which knows the map. A handle, like the orders: what
//! a function does to one it was given is done to it. `map.copy()` makes another.

use std::{
    cell::{Ref, RefCell},
    rc::Rc,
};

use rhai::{Array, Dynamic, Engine, INT, Map};

use asterra_ai::tile_map::{Fading, TileMap};
use asterra_core::hex_map::coordinates::CubeCoords;

use super::{ScriptResult, coords};

#[derive(Clone, Debug)]
pub struct ScriptTileMap(Rc<RefCell<TileMap>>);

impl ScriptTileMap {
    pub fn new(map: TileMap) -> Self {
        Self(Rc::new(RefCell::new(map)))
    }

    pub fn read(&self) -> Ref<'_, TileMap> {
        self.0.borrow()
    }

    fn add(&mut self, other: &Self, percent: INT) -> ScriptResult<()> {
        let percent = figure(percent)?;
        // it may be added to itself
        let other = other.0.borrow().clone();
        self.0.borrow_mut().add(&other, percent);
        Ok(())
    }
}

/// A figure of a script's, within what a map holds.
pub fn figure(value: INT) -> ScriptResult<i32> {
    i32::try_from(value).map_err(|_| format!("{value} is too much for a tile map").into())
}

/// Some tiles, as a script lists them.
pub fn tiles_from(tiles: &Array) -> ScriptResult<Vec<CubeCoords>> {
    let read = |tile: &Dynamic| {
        let map = tile.read_lock::<Map>();
        let map = map.ok_or_else(|| format!("a tile was expected, not {tile}"))?;
        coords::from_map(&map)
    };
    tiles.iter().map(read).collect()
}

fn fading(whole: INT, nothing: INT) -> ScriptResult<Fading> {
    if whole >= nothing {
        return Err(format!(
            "a figure is whole up to {whole} and gone from {nothing} on: it has to be gone further"
        )
        .into());
    }
    Ok(Fading {
        whole: figure(whole)?,
        nothing: figure(nothing)?,
    })
}

/// `#{ tile: ..., figure: 12 }`, or `()`.
fn found(found: Option<(CubeCoords, i32)>) -> Dynamic {
    found.map_or(Dynamic::UNIT, |(tile, figure)| {
        let mut found = Map::new();
        found.insert("tile".into(), Dynamic::from_map(coords::to_map(tile)));
        found.insert("figure".into(), INT::from(figure).into());
        Dynamic::from_map(found)
    })
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<ScriptTileMap>("TileMap")
        .register_fn("copy", |map: &mut ScriptTileMap| {
            ScriptTileMap::new(map.read().clone())
        })
        .register_fn(
            "at",
            // `()` where there is nothing to tell, and off the map
            |map: &mut ScriptTileMap, tile: Map| -> ScriptResult<Dynamic> {
                let figure = map.read().at(coords::from_map(&tile)?);
                Ok(figure.map_or(Dynamic::UNIT, |figure| INT::from(figure).into()))
            },
        )
        .register_fn(
            "set",
            |map: &mut ScriptTileMap, tile: Map, value: INT| -> ScriptResult<()> {
                let (tile, value) = (coords::from_map(&tile)?, figure(value)?);
                map.0.borrow_mut().set(tile, Some(value));
                Ok(())
            },
        )
        .register_fn(
            "stamp",
            // around a tile: whole up to so many tiles from it, then less and less, down to nothing
            |map: &mut ScriptTileMap,
             tile: Map,
             value: INT,
             whole: INT,
             nothing: INT|
             -> ScriptResult<()> {
                let (tile, value) = (coords::from_map(&tile)?, figure(value)?);
                let fading = fading(whole, nothing)?;
                map.0.borrow_mut().stamp(tile, value, fading);
                Ok(())
            },
        )
        .register_fn(
            "stamp",
            // likewise by the distances of another map, as `view.ways_from` tells them
            |map: &mut ScriptTileMap,
             ways: ScriptTileMap,
             value: INT,
             whole: INT,
             nothing: INT|
             -> ScriptResult<()> {
                let (value, fading) = (figure(value)?, fading(whole, nothing)?);
                let ways = ways.0.borrow().clone();
                map.0.borrow_mut().stamp_along(&ways, value, fading);
                Ok(())
            },
        )
        .register_fn(
            "add",
            |map: &mut ScriptTileMap, other: ScriptTileMap| -> ScriptResult<()> {
                map.add(&other, 100)
            },
        )
        .register_fn(
            "add",
            // so many percent of the other: below zero to take it off
            |map: &mut ScriptTileMap, other: ScriptTileMap, percent: INT| -> ScriptResult<()> {
                map.add(&other, percent)
            },
        )
        .register_fn(
            "gathered",
            // what the figures around each tile come to together, up to so many tiles away: nothing counts for none
            |map: &mut ScriptTileMap, radius: INT| -> ScriptResult<ScriptTileMap> {
                let radius = u32::try_from(radius)
                    .map_err(|_| format!("figures are gathered from 0 tiles on, not {radius}"))?;
                Ok(ScriptTileMap::new(map.read().gathered(radius)))
            },
        )
        .register_fn(
            "clamp",
            |map: &mut ScriptTileMap, least: INT, most: INT| -> ScriptResult<()> {
                let (least, most) = (figure(least)?, figure(most)?);
                map.0.borrow_mut().clamp(least, most);
                Ok(())
            },
        )
        .register_fn(
            "fill",
            // wherever there is nothing to tell
            |map: &mut ScriptTileMap, value: INT| -> ScriptResult<()> {
                map.0.borrow_mut().fill(figure(value)?);
                Ok(())
            },
        )
        .register_fn(
            "keep_where",
            // nothing left to tell wherever another has nothing
            |map: &mut ScriptTileMap, other: ScriptTileMap| {
                let other = other.0.borrow().clone();
                map.0.borrow_mut().keep_where(&other);
            },
        )
        .register_fn("highest", |map: &mut ScriptTileMap| {
            found(map.read().highest())
        })
        .register_fn(
            "highest",
            // among some tiles, the first of them on a tie
            |map: &mut ScriptTileMap, tiles: Array| -> ScriptResult<Dynamic> {
                let tiles = tiles_from(&tiles)?;
                Ok(found(map.read().highest_among(tiles)))
            },
        );
}

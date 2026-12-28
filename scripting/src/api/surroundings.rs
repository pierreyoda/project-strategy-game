//! What a scenario sees of the planet as it places a nation's units: the ground, counted from the capital.
//!
//! The same questions as an AI script's view, answered the same way, so that a module's functions take either.
//! There is no fog, as nobody has seen anything yet; and `axial(0, 0)` is the capital, so that a tile found
//! here is a unit's `at` as it is.

use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, ImmutableString, Map};

use asterra_core::{
    game::state::World,
    hex_map::{
        coordinates::{CUBE_COORDS_CACHED_DIRECTIONS, CubeCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
        vegetation::Vegetation,
    },
};

use super::{
    ScriptResult, coords,
    view::{entry_points, terrain_name, tile},
};

/// The planet around a capital. A copy of its ground: a script holds no world.
#[derive(Clone)]
pub struct Surroundings(Rc<Ground>);

struct Ground {
    shape: RectangularHexMapShape,
    capital: CubeCoords,
    /// By tile index.
    kinds: Vec<(TerrainKind, Vegetation)>,
}

impl Surroundings {
    pub fn new(world: &World, capital: CubeCoords) -> Self {
        let shape = world.shape();
        let tiles = shape.coords().filter_map(|coords| world.tile(coords));
        let kinds = tiles.map(|tile| (tile.natural().terrain(), tile.natural().vegetation()));
        Self(Rc::new(Ground {
            shape,
            capital,
            kinds: kinds.collect(),
        }))
    }

    /// The ground of a tile, unless it is beyond the poles.
    fn kind(&self, from_capital: &Map) -> ScriptResult<Option<(TerrainKind, Vegetation)>> {
        let at = self.0.capital + coords::from_map(from_capital)?;
        let index = self.0.shape.index_of(at);
        Ok(index.and_then(|index| self.0.kinds.get(index as usize).copied()))
    }
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Surroundings>("Surroundings")
        .register_fn(
            "neighbors",
            |view: &mut Surroundings, at: Map| -> ScriptResult<Array> {
                let at = coords::from_map(&at)?;
                let Ground { shape, capital, .. } = *view.0;
                let around = CUBE_COORDS_CACHED_DIRECTIONS.map(|direction| at + direction);
                let around = around.into_iter();
                Ok(around
                    .filter(|&next| shape.wrap(capital + next).is_some())
                    .map(tile)
                    .collect())
            },
        )
        .register_fn(
            "terrain",
            |view: &mut Surroundings, at: Map| -> ScriptResult<ImmutableString> {
                Ok(terrain_name(view.kind(&at)?.map(|(terrain, _)| terrain)).into())
            },
        )
        .register_fn(
            "entry_cost",
            |view: &mut Surroundings, at: Map| -> ScriptResult<Dynamic> {
                Ok(entry_points(view.kind(&at)?))
            },
        );
}

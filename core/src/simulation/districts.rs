//! Districts: the building slots a settlement lays out on the tiles around it.
//!
//! A district is a state of its tile, like its owner, rather than an entity of its own: it lives
//! on the tile's artificial layer, and only ever on the two rings around its settlement, which
//! therefore reach every district it has. Laying one out costs what the scenario's rules say,
//! paid at once, and takes their turns; once laid out, it is where a building that extracts nothing
//! may stand. An extractor stands on its deposit instead, district or not.
//!
//! A settlement fills the ring next to it first. Once no tile of it can take a district any more, it
//! grows into the second one, tile by tile: each district claims the ground it is laid out on. An outpost
//! may have taken some of that one by then.

use std::fmt::Debug;

use crate::{game::state::World, hex_map::coordinates::CubeCoords};

use super::{
    buildings::Works,
    economy::ConstructionCosts,
    effects::{Effects, Project},
    fog::TileVisibility,
    ids::{NationId, SettlementId},
    settlements::SettlementStage,
};

/// How far from its settlement a district is laid out at most: on the second ring around it.
pub const DISTRICT_REACH: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct District {
    settlement: SettlementId,
    /// The laying out under way; `None` once the district can be built on.
    works: Option<Works>,
}

impl District {
    /// A district just ordered: its works under way for `turns`.
    pub fn order(settlement: SettlementId, turns: u16) -> Self {
        Self {
            settlement,
            works: Some(Works::new(turns)),
        }
    }

    /// A district already laid out, as a scenario's setup or a test places one.
    pub fn laid_out(settlement: SettlementId) -> Self {
        Self {
            settlement,
            works: None,
        }
    }

    pub fn settlement(&self) -> SettlementId {
        self.settlement
    }

    pub fn works(&self) -> Option<&Works> {
        self.works.as_ref()
    }

    /// Whether its works are done: a building can be ordered on it.
    pub fn is_laid_out(&self) -> bool {
        self.works.is_none()
    }

    /// One turn of works. Returns whether they completed, which is when it can be built on.
    pub fn advance_works(&mut self) -> bool {
        let done = self.works.as_mut().is_some_and(Works::advance);
        if done {
            self.works = None;
        }
        done
    }
}

/// A settlement about to lay out a district, as the scenario's rules weigh it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictSite {
    pub settlement: SettlementId,
    /// The level it was raised to: a capital's too, its role being `capital`.
    pub stage: SettlementStage,
    pub capital: bool,
    /// The districts it has, those still being laid out included.
    pub districts: u8,
    /// Its people, across its population groups.
    pub population: u32,
}

/// What laying out a district costs, and takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistrictTerms {
    pub cost: ConstructionCosts,
    /// At least 1.
    pub turns: u16,
}

impl DistrictTerms {
    /// The terms as a settlement under `effects` has them.
    pub fn under(&self, effects: &Effects) -> Self {
        Self {
            cost: effects.cost(Project::District, &self.cost),
            turns: effects.turns(Project::District, self.turns),
        }
    }
}

/// How far a settlement lays districts out as things stand: on the ring next to it, and on the second
/// one once the first has no tile left that could take one. Water never could, nor what a rival holds
/// or something else is built on, a mine say; a district being laid out has taken its tile already.
pub fn reach_of(world: &World, settlement: SettlementId) -> u32 {
    let Some(seat) = world.settlements().get(settlement) else {
        return 0;
    };
    let has_room = world
        .shape()
        .neighbors(seat.position())
        .any(|tile| ground_refusal(world, seat.owner(), tile).is_none());
    if has_room { 1 } else { DISTRICT_REACH }
}

/// Why a settlement cannot lay a district out on a tile; `None` when it can, its terms aside.
pub fn site_refusal(
    world: &World,
    settlement: SettlementId,
    tile: CubeCoords,
) -> Option<&'static str> {
    let Some(seat) = world.settlements().get(settlement) else {
        return Some("there is no such settlement");
    };
    if world.tile(tile).is_none() {
        return Some("the tile is off the map");
    }
    let distance = world.shape().distance(seat.position(), tile);
    if !(1..=DISTRICT_REACH).contains(&distance) {
        return Some("a district is laid out within two tiles of its settlement");
    }
    if let Some(reason) = ground_refusal(world, seat.owner(), tile) {
        return Some(reason);
    }
    if distance > reach_of(world, settlement) {
        return Some("the tiles next to the settlement come first");
    }
    None
}

/// The tiles a settlement could lay its next district out on, its terms aside, in tile order.
pub fn sites_of(world: &World, settlement: SettlementId) -> Vec<CubeCoords> {
    let Some(seat) = world.settlements().get(settlement) else {
        return Vec::new();
    };
    world
        .tiles_within(seat.position(), reach_of(world, settlement))
        .into_iter()
        .filter_map(|index| world.tile_coords(index))
        .filter(|&tile| ground_refusal(world, seat.owner(), tile).is_none())
        .collect()
}

/// Why a tile can take no district of a nation's, wherever its settlements are. The ground is its own
/// or nobody's: a district claims it.
fn ground_refusal(world: &World, nation: NationId, tile: CubeCoords) -> Option<&'static str> {
    let Some((index, ground)) = world.tile_index(tile).zip(world.tile(tile)) else {
        return Some("the tile is off the map");
    };
    // first: nothing else is said of ground it has never seen
    let unexplored = world
        .fog_of(nation)
        .is_none_or(|fog| fog.visibility(index as usize) == TileVisibility::Unexplored);
    if unexplored {
        return Some("the tile is unexplored");
    }
    let artificial = ground.artificial();
    if artificial.owner().is_some_and(|owner| owner != nation) {
        return Some("the tile is a rival's land");
    }
    if ground.natural().terrain().is_water() {
        return Some("a district cannot be laid out on water");
    }
    if artificial.district().is_some() {
        return Some("a district is already laid out on the tile");
    }
    if artificial.settlement().is_some() || !artificial.buildings().is_empty() {
        return Some("the tile is already built on");
    }
    None
}

/// The scenario's rule for what a settlement's next district costs: a script's function in a game,
/// a plain struct in a test.
///
/// It is handed the site and nothing else, so that it can neither read nor change the world: the
/// same site gives the same terms, and a playthrough replays from its seed and its commands.
pub trait DistrictRules: Debug {
    /// The terms of the site's next district, or why it cannot have one.
    fn terms(&self, site: &DistrictSite) -> Result<DistrictTerms, String>;
}

#[cfg(test)]
mod tests {
    use crate::simulation::ids::{EntityIndex, SettlementId};

    use super::District;

    #[test]
    fn test_an_ordered_district_can_be_built_on_once_its_works_are_done() {
        let mut district = District::order(SettlementId::from_index(0), 2);
        assert!(!district.is_laid_out());
        assert_eq!(district.works().map(|works| works.turns_left()), Some(2));

        assert!(!district.advance_works(), "one turn of two");
        assert!(district.advance_works(), "and the last");
        assert!(district.is_laid_out());
        assert_eq!(district.works(), None);
        assert!(!district.advance_works(), "nothing left to advance");
    }
}

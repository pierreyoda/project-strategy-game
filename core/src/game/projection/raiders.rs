//! What a nation is shown of raiders: the raids there are against it, and the lairs it knows of.

use std::collections::BTreeMap;

use crate::{
    game::{
        GameTurnScalar,
        state::{TileIndex, World},
    },
    simulation::{
        ids::{BuildingId, NationId},
        incidents::consequences::Consequence,
        raiders::{
            self,
            lairs::{self, Loot, raiders_of},
            raids::{self, Bearing},
            truces,
        },
        storage::Storage,
    },
};

use super::Viewer;

/// A raid on the viewer, like `raids::RaidAhead`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaidMeta {
    /// Whose it is.
    pub from: u16,
    /// The tile of the settlement or the outpost it is after.
    pub target: TileIndex,
    /// Where it comes from, seen from there.
    pub side: Bearing,
    /// The turns left before it sets out: none once it has.
    pub sets_out_in: GameTurnScalar,
    /// The tile of the lair it comes from, for a viewer that explored it.
    pub lair: Option<TileIndex>,
    /// How many raiders it counts, for a viewer that watches them gather there.
    pub count: Option<u32>,
}

/// A lair on ground the viewer explored.
#[derive(Clone, Debug, PartialEq)]
pub struct LairMeta {
    /// The building it is.
    pub building: u32,
    /// How many raiders one of its level sends at once, at most.
    pub sends: u8,
    /// What the viewer would find there, as far as it has room for it: with what was stolen, if it sees any of it.
    pub finds: Vec<Consequence>,
    /// What goes on there, which only shows while it is in sight.
    pub seen: Option<SeenLair>,
}

/// What shows of a lair in sight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenLair {
    /// What it has gathered, and the most it keeps.
    pub strength: u32,
    pub keeps: u32,
    /// The turns before it rises a level, if it ever does.
    pub rises_in: Option<u16>,
    /// The raiders in sight that stay around it, by their templates.
    pub guards: BTreeMap<String, u32>,
    /// What its raiders stole.
    pub loot: Storage,
}

/// The raids on the viewer.
pub(super) fn raids_on(world: &World, viewer: Viewer) -> Vec<RaidMeta> {
    let raids = raids::told_to(world, viewer.nation);
    raids
        .filter_map(|raid| {
            Some(RaidMeta {
                from: raid.from.raw(),
                target: world.tile_index(raid.target)?,
                side: raid.side,
                sets_out_in: raid.sets_out_in,
                lair: raid.lair.and_then(|lair| world.tile_index(lair)),
                count: raid.count,
            })
        })
        .collect()
}

/// The raiders that leave the viewer alone, each for how many turns still.
pub(super) fn truces_of(world: &World, viewer: Viewer) -> BTreeMap<u16, GameTurnScalar> {
    let truces = truces::truces_of(world, viewer.nation);
    truces
        .map(|(raiders, turns)| (raiders.raw(), turns))
        .collect()
}

/// The lairs the viewer knows of, in ID order.
pub(super) fn lairs_known_to(world: &World, viewer: Viewer) -> Vec<LairMeta> {
    let buildings = world.buildings().iter();
    buildings
        .filter_map(|(id, lair)| {
            let gathered = lair.as_lair()?;
            let level = lairs::level_of(world, lair)?;
            let tile = world.tile_index(lair.position())?;
            if !viewer.knows(world, tile) {
                return None;
            }
            let is_seen = viewer.watches(world, tile);
            let loot = if is_seen { Loot::Counted } else { Loot::Left };
            Some(LairMeta {
                building: id.raw(),
                sends: level.sends,
                finds: lairs::found_in(world, viewer.nation, lair, loot),
                seen: is_seen.then(|| SeenLair {
                    strength: gathered.strength(),
                    keeps: level.keeps,
                    rises_in: level
                        .rises_after
                        .map(|turns| turns.saturating_sub(gathered.age())),
                    guards: guards_in_sight(world, viewer, id),
                    loot: gathered.loot().clone(),
                }),
            })
        })
        .collect()
}

fn guards_in_sight(world: &World, viewer: Viewer, lair: BuildingId) -> BTreeMap<String, u32> {
    let mut guards = BTreeMap::new();
    for (_, unit) in raiders_of(world, lair).filter(|(_, unit)| !unit.is_raiding()) {
        let tile = world.tile_index(unit.position());
        if tile.is_some_and(|tile| viewer.watches(world, tile)) {
            let name = unit.template().name().to_string();
            *guards.entry(name).or_default() += 1;
        }
    }
    guards
}

/// Which side of raiders a nation is, by the name it is defined by: none, for one that plays to win.
pub(super) fn side_of(world: &World, nation: NationId) -> Option<String> {
    let definition = world.nations().get(nation)?.definition();
    raiders::are_raiders(world, nation).then(|| definition.name().to_string())
}

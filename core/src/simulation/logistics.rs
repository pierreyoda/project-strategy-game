//! Supply: how far a nation's settlements reach across the land, and what being out of it does.
//!
//! It spreads the way a unit moves, by the entry cost of the ground, so hills and forests shorten it
//! and water stops it, while a road carries it further. A logistics node it reaches carries it on, with a range of its own. Worked out
//! for all in the turn's logistics phase, and for a rival played by an AI again as its own turn begins,
//! the others having moved since. It is good until the next time: what a nation reads during its turn is
//! what that turn is played on.

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{TileIndex, World, WorldMut},
    },
    simulation::{
        combat,
        fog::{TileBitSet, TileVisibility},
        ids::{BuildingId, EntityIndex, NationId, UnitId},
        military::UnitTemplate,
        movement::{IMPASSABLE, POINT, crossing_cost},
        outposts,
        raiders::lairs::lairs_of,
        roads::{self, EDGES},
    },
};

/// The turns in a row out of supply from which a unit is slowed down. Before that, it only stops
/// recovering its suppressed companies.
pub const TURNS_BEFORE_SLOWED: u8 = 2;

/// The tiles each nation supplies, as of the last logistics phase. Kept apart from the nations, like
/// the fog of war: a view of the world, rebuilt wholesale every turn.
#[derive(Debug)]
pub struct SupplyMap {
    tiles_count: usize,
    nations: Vec<TileBitSet>,
}

impl SupplyMap {
    pub fn new(tiles_count: usize) -> Self {
        Self {
            tiles_count,
            nations: Vec::new(),
        }
    }

    /// Make sure every nation up to `nation` has a record.
    pub fn register(&mut self, nation: NationId) {
        while self.nations.len() <= nation.index() {
            self.nations.push(TileBitSet::with_len(self.tiles_count));
        }
    }

    pub fn of(&self, nation: NationId) -> Option<&TileBitSet> {
        self.nations.get(nation.index())
    }

    /// Replace what a nation supplies, returning what it did before.
    fn replace(&mut self, nation: NationId, area: TileBitSet) -> Option<TileBitSet> {
        let known = self.nations.get_mut(nation.index())?;
        Some(std::mem::replace(known, area))
    }
}

/// The tiles in supply of `nation`, as things stand on the map: around its settlements, and around
/// the nodes that carry it on.
///
/// Everywhere, in a scenario whose settlements have no supply range: one played without supply.
///
/// What a rival's fort stops depends on whether it works, and so on that rival's own supply: it is
/// read as of the last time supply was worked out, for all nations' to be settled together.
pub fn supply_area(world: &World, nation: NationId) -> TileBitSet {
    let mut area = TileBitSet::with_len(world.tiles_count());
    if !world.settlement_levels().supply_matters() {
        for index in 0..world.tiles_count() {
            area.insert(index);
        }
        return area;
    }

    // supply does not cross a tile a rival's unit stands on or holds, or a rival's fort watches, nor leave one
    let mut blocked = outposts::strongholds_against(world, nation);
    blocked.extend(combat::stopping_supply(
        world,
        nation,
        combat::zones_against(world, nation),
    ));
    blocked.extend(
        world
            .units()
            .iter()
            .filter(|(_, unit)| unit.owner() != nation)
            .filter_map(|(_, unit)| world.tile_index(unit.position())),
    );
    let relays = relays_of(world, nation);
    let mut spread = Spread::new(world, &blocked, &relays);
    // raiders have no settlement: it starts from their lairs
    for (_, lair) in lairs_of(world, nation) {
        let range = outposts::level_of(world, lair).and_then(|level| level.supply);
        if let Some((index, range)) = world.tile_index(lair.position()).zip(range) {
            spread.start(index, range);
        }
    }
    for (id, settlement) in world.settlements().iter() {
        if settlement.owner() == nation
            && let Some(range) = world.settlement_level(id).and_then(|level| level.supply)
            && let Some(index) = world.tile_index(settlement.position())
        {
            spread.start(index, range);
        }
    }
    spread.run();
    for (index, left) in spread.left.iter().enumerate() {
        if left.is_some() {
            area.insert(index);
        }
    }
    area
}

/// The nodes of a nation that carry supply on, and how far each does. Not those in supply, which is
/// what is being worked out: those that would work, were they reached.
fn relays_of(world: &World, nation: NationId) -> BTreeMap<TileIndex, u8> {
    let effects = world.effects_across(nation);
    world
        .buildings()
        .iter()
        .filter(|(_, building)| building.owner() == nation && building.is_outpost())
        .filter_map(|(_, building)| {
            let level = outposts::able_to_work(world, building)?;
            let range = level.under(&effects).supply?;
            Some((world.tile_index(building.position())?, range))
        })
        .collect()
}

/// The tiles a node on `tile`, carrying supply `range` points on, would bring into supply for
/// `viewer`, in tile order: those its other nodes would reach from there included.
///
/// As far as the viewer knows, like `movement::reachable`: only the rivals' units it sees and the forts
/// it knows of are in the way, and nothing is said of ground it never explored, nor of what is past it.
pub fn supply_brought(
    world: &World,
    viewer: NationId,
    tile: TileIndex,
    range: u8,
) -> Vec<TileIndex> {
    let visibility = |index: usize| {
        world
            .fog_of(viewer)
            .map_or(TileVisibility::Unexplored, |fog| fog.visibility(index))
    };
    let mut blocked = outposts::known_strongholds(world, viewer);
    blocked.extend(combat::stopping_supply(
        world,
        viewer,
        combat::known_zones(world, viewer),
    ));
    blocked.extend(
        (0..world.tiles_count())
            .filter(|&index| visibility(index) == TileVisibility::Unexplored)
            .map(|index| index as TileIndex),
    );
    blocked.extend(
        world
            .units()
            .iter()
            .filter(|(_, unit)| unit.owner() != viewer)
            .filter_map(|(_, unit)| world.tile_index(unit.position()))
            .filter(|&index| visibility(index as usize) == TileVisibility::Visible),
    );
    let relays = relays_of(world, viewer);
    let mut spread = Spread::new(world, &blocked, &relays);
    if (tile as usize) < world.tiles_count() {
        spread.start(tile, range);
        spread.run();
    }
    (0..world.tiles_count() as TileIndex)
        .filter(|&index| spread.left[index as usize].is_some())
        .filter(|&index| {
            let supplied = world.supply_of(viewer);
            !supplied.is_some_and(|area| area.contains(index as usize))
        })
        .collect()
}

/// Supply on its way across the map: the half points it has left on every tile reached so far. Ranges
/// come in as whole points.
struct Spread<'a> {
    world: &'a World,
    blocked: &'a BTreeSet<TileIndex>,
    /// The nodes that carry supply on, and how far each does.
    relays: &'a BTreeMap<TileIndex, u8>,
    left: Vec<Option<u16>>,
    /// The tiles to spread from, those with the most left first.
    frontier: BinaryHeap<(u16, TileIndex)>,
}

impl<'a> Spread<'a> {
    fn new(
        world: &'a World,
        blocked: &'a BTreeSet<TileIndex>,
        relays: &'a BTreeMap<TileIndex, u8>,
    ) -> Self {
        Self {
            world,
            blocked,
            relays,
            left: vec![None; world.tiles_count()],
            frontier: BinaryHeap::new(),
        }
    }

    /// Have supply start from a tile, for `range` points around it.
    fn start(&mut self, index: TileIndex, range: u8) {
        self.reach(index, in_halves(range));
    }

    /// Supply gets to a tile with this much left, unless more already had. A node there gives it its
    /// own range, if that is more.
    fn reach(&mut self, index: TileIndex, left: u16) {
        if self.blocked.contains(&index) {
            return;
        }
        let left = self
            .relays
            .get(&index)
            .map_or(left, |&range| in_halves(range).max(left));
        let known = &mut self.left[index as usize];
        if known.is_none_or(|known| known < left) {
            *known = Some(left);
            self.frontier.push((left, index));
        }
    }

    fn run(&mut self) {
        while let Some((left, index)) = self.frontier.pop() {
            if self.left[index as usize] != Some(left) {
                continue;
            }
            let world = self.world;
            let Some((coords, from)) = world
                .tile_coords(index)
                .and_then(|coords| Some((coords, world.tile(coords)?)))
            else {
                continue;
            };
            for edge in EDGES {
                let Some((next, onto)) = roads::across(world.shape(), coords, edge)
                    .and_then(|next| world.tile_index(next).zip(world.tile(next)))
                else {
                    continue;
                };
                let cost = crossing_cost(from, edge, onto);
                // in full, unlike a unit's last step: a range is a promise, not an effort
                if cost != IMPASSABLE && u16::from(cost) <= left {
                    self.reach(next, left - u16::from(cost));
                }
            }
        }
    }
}

fn in_halves(range: u8) -> u16 {
    u16::from(range) * u16::from(POINT)
}

/// Work out what every nation supplies, until the next time, and tell each of its outposts cut off or
/// back in supply. Only the tiles whose supply changed are marked.
pub fn resupply(world: &mut WorldMut<'_>, events: &mut EventBuffer) {
    let nations: Vec<NationId> = world.world().nations().ids().collect();
    resupply_nations(world, &nations, events);
}

/// `resupply`, for some nations only: one about to play, whose rivals moved since.
pub fn resupply_nations(world: &mut WorldMut<'_>, nations: &[NationId], events: &mut EventBuffer) {
    let state = world.world();
    // all of them before any is replaced: none depends on the order the nations come in
    let areas: Vec<(NationId, TileBitSet)> = nations
        .iter()
        .map(|&nation| (nation, supply_area(state, nation)))
        .collect();
    let supplied: Vec<(BuildingId, NationId, bool)> = state
        .buildings()
        .iter()
        .filter(|(_, building)| building.is_outpost() && nations.contains(&building.owner()))
        .map(|(id, building)| {
            let supplied = state.supplies(building.owner(), building.position());
            (id, building.owner(), supplied)
        })
        .collect();

    for (nation, area) in areas {
        let Some(before) = world.supply_mut().replace(nation, area) else {
            continue;
        };
        let changed: Vec<usize> = world
            .world()
            .supply_of(nation)
            .map(|area| area.symmetric_difference(&before).collect())
            .unwrap_or_default();
        for index in changed {
            world.mark_tile_index(index as TileIndex);
        }
    }

    for (building, nation, before) in supplied {
        let state = world.world();
        let supplied = state
            .buildings()
            .get(building)
            .is_some_and(|outpost| state.supplies(nation, outpost.position()));
        match (before, supplied) {
            (true, false) => events.push(GameEvent::OutpostCutOff { nation, building }),
            (false, true) => events.push(GameEvent::OutpostResupplied { nation, building }),
            _ => {}
        }
    }
}

/// Count the turns each of a nation's units has gone without supply, by where it begins this one. One that
/// went unpaid gets none, wherever it is, and one that lives off the land wants for nothing.
pub fn count_turns_unsupplied(world: &mut WorldMut<'_>, nation: NationId) {
    let counts: Vec<(UnitId, u8)> = world
        .world()
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() == nation)
        .filter_map(|(id, unit)| {
            let state = world.world();
            let template = state.unit_template(unit.template());
            let supplied = template.is_some_and(UnitTemplate::lives_off_the_land)
                || state.supplies(unit.owner(), unit.position());
            let count = if supplied && !unit.unpaid() {
                0
            } else {
                unit.turns_unsupplied().saturating_add(1)
            };
            (count != unit.turns_unsupplied()).then_some((id, count))
        })
        .collect();
    for (id, count) in counts {
        if let Some(unit) = world.unit_mut(id) {
            unit.set_turns_unsupplied(count);
        }
    }
}

/// The movement points a unit gets for its turn, out of the `points` its template gives: half of
/// them, rounded up, once it has gone without supply for a while.
pub fn movement_supplied(points: u8, turns_unsupplied: u8) -> u8 {
    if turns_unsupplied >= TURNS_BEFORE_SLOWED {
        points.div_ceil(2)
    } else {
        points
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        game::{
            commands::GameCommand,
            projection::tile_flags,
            session::GameSession,
            state::World,
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
            vegetation::Vegetation,
        },
        simulation::{
            ids::{NationId, SimulationID, UnitId},
            military::{Unit, UnitTemplate, damage_unit},
            nations::Nation,
            settlements::{Settlement, SettlementLevel, SettlementLevels},
            strength::{Damage, Recovery},
        },
    };

    use super::{POINT, movement_supplied};

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    fn rider() -> UnitTemplate {
        UnitTemplate::new(
            SimulationID::new_abstract_id("rider"),
            "rider".to_string(),
            3,
            2,
            4,
            Recovery::All,
        )
    }

    /// Two nations on a 24 by 9 plain, the first settled on (4, 4) and supplying 3 points around it.
    fn plain(terrain: impl Fn(i16, i16) -> TerrainKind) -> (World, NationId, NationId) {
        let shape = RectangularHexMapShape::new(24, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let kinds: Vec<TerrainKind> = shape
            .coords()
            .map(|coords| {
                let offset = OffsetCoords::from(coords);
                terrain(offset.col(), offset.row())
            })
            .collect();
        world.paint_terrain(&kinds);
        world.register_unit_template(rider());
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(3),
            ..SettlementLevel::default()
        }]));
        let [first, second] = ["first", "second"].map(|name| {
            world.register_nation(Nation::new(
                SimulationID::new_abstract_id(name),
                name.to_string(),
            ))
        });
        (world, first, second)
    }

    fn settle(world: &mut World, nation: NationId, col: i16, row: i16) {
        let mut changes = crate::game::journal::TurnChanges::new();
        crate::game::state::WorldMut::new(world, &mut changes)
            .insert_settlement(Settlement::found("Seat".to_string(), nation, at(col, row)));
    }

    fn place(world: &mut World, nation: NationId, col: i16, row: i16) -> UnitId {
        world.place_unit(Unit::recruit(&rider(), nation, at(col, row)))
    }

    fn play_turn(session: &mut GameSession) {
        session.begin_turn().expect("nothing holds the turn back");
        while !matches!(
            session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }

    fn supplied(session: &GameSession, nation: NationId, col: i16, row: i16) -> bool {
        session.world().supplies(nation, at(col, row))
    }

    #[test]
    fn test_supply_reaches_as_far_as_its_range_and_no_further_than_the_ground_allows() {
        let (mut world, first, second) = plain(|col, row| match (col, row) {
            (5, _) => TerrainKind::Hills,
            (2, _) => TerrainKind::ShallowWater,
            _ => TerrainKind::Flat,
        });
        let mut vegetation = vec![Vegetation::None; world.tiles_count()];
        vegetation[world.tile_index(at(4, 3)).unwrap() as usize] = Vegetation::Forest;
        world.paint_vegetation(&vegetation);
        settle(&mut world, first, 4, 4);
        let session = GameSession::new(world, 7, first);

        assert!(supplied(&session, first, 4, 4), "the settlement itself");
        assert!(supplied(&session, first, 6, 4), "2 for the hill, 1 past it");
        assert!(!supplied(&session, first, 7, 4), "a fourth point");
        assert!(supplied(&session, first, 3, 4));
        assert!(!supplied(&session, first, 2, 4), "water");
        assert!(!supplied(&session, first, 1, 4), "nor across it");
        assert!(!supplied(&session, second, 4, 4), "a rival's own only");
    }

    #[test]
    fn test_a_rivals_unit_stops_supply_and_one_on_the_settlement_all_of_it() {
        // a corridor one tile wide
        let corridor = |_: i16, row: i16| match row {
            4 => TerrainKind::Flat,
            _ => TerrainKind::ShallowWater,
        };
        let (mut world, first, second) = plain(corridor);
        settle(&mut world, first, 4, 4);
        place(&mut world, second, 6, 4);
        let session = GameSession::new(world, 7, first);
        assert!(supplied(&session, first, 5, 4));
        assert!(!supplied(&session, first, 6, 4), "the tile it holds");
        assert!(!supplied(&session, first, 7, 4), "and what lies past it");

        let (mut world, first, second) = plain(corridor);
        settle(&mut world, first, 4, 4);
        place(&mut world, second, 4, 4);
        let session = GameSession::new(world, 7, first);
        assert!(!supplied(&session, first, 5, 4), "overrun");
    }

    #[test]
    fn test_a_scenario_that_says_nothing_of_supply_is_played_without() {
        let (mut world, first, _) = plain(|_, _| TerrainKind::Flat);
        world.set_settlement_levels(SettlementLevels::default());
        let unit = place(&mut world, first, 20, 4);
        let mut session = GameSession::new(world, 7, first);
        for _ in 0..3 {
            play_turn(&mut session);
        }
        assert!(supplied(&session, first, 20, 4));
        let unit = session.world().units().get(unit).unwrap();
        assert_eq!(
            (unit.turns_unsupplied(), unit.movement_left()),
            (0, 3 * POINT)
        );
    }

    #[test]
    fn test_a_unit_out_of_supply_stops_recovering_then_slows_down_until_it_is_back() {
        let (mut world, first, _) = plain(|_, _| TerrainKind::Flat);
        settle(&mut world, first, 4, 4);
        let near = place(&mut world, first, 5, 4);
        let far = place(&mut world, first, 8, 4);
        for unit in [near, far] {
            let mut changes = crate::game::journal::TurnChanges::new();
            let mut events = crate::game::events::EventBuffer::new();
            damage_unit(
                &mut crate::game::state::WorldMut::new(&mut world, &mut changes),
                unit,
                Damage {
                    suppressed: 2,
                    lost: 0,
                },
                &mut events,
            );
        }
        let mut session = GameSession::new(world, 7, first);
        let look = |session: &GameSession, unit: UnitId| {
            let unit = session.world().units().get(unit).unwrap();
            (
                unit.turns_unsupplied(),
                unit.strength().suppressed(),
                // whole points, as long as there is no road
                unit.movement_left() / POINT,
            )
        };

        play_turn(&mut session);
        assert_eq!(look(&session, near), (0, 0, 3), "supplied: it recovers");
        assert_eq!(look(&session, far), (1, 2, 3), "cut off: it does not");
        play_turn(&mut session);
        assert_eq!(look(&session, far), (2, 2, 2), "half of 3, rounded up");

        // back within reach, it is itself again
        session
            .submit(GameCommand::MoveUnit {
                unit: far,
                path: vec![at(7, 4)],
            })
            .expect("a step closer");
        play_turn(&mut session);
        assert_eq!(look(&session, far), (0, 0, 3));
    }

    #[test]
    fn test_a_viewer_is_shown_its_own_supply_on_ground_it_explored_and_never_a_rivals() {
        let (mut world, first, second) = plain(|_, _| TerrainKind::Flat);
        settle(&mut world, first, 4, 4);
        // a rival looking on from next door
        place(&mut world, second, 6, 4);
        let session = GameSession::new(world, 7, first);
        let shown = |viewer: NationId| -> Vec<usize> {
            let snapshot = session.snapshot(viewer);
            (0..snapshot.tile_flags.len())
                .filter(|&index| snapshot.tile_flags[index] & tile_flags::SUPPLIED != 0)
                .collect()
        };

        let own = shown(first);
        let fog = session.world().fog_of(first).unwrap();
        assert!(!own.is_empty());
        assert!(own.iter().all(|&index| fog.explored().contains(index)));
        assert!(
            own.len() < session.world().supply_of(first).unwrap().iter().count(),
            "it reaches past what the nation has seen, which is not given away"
        );
        assert!(shown(second).is_empty());
    }

    #[test]
    fn test_a_unit_never_loses_its_last_movement_point_to_supply() {
        assert_eq!(movement_supplied(1, u8::MAX), 1);
        assert_eq!(movement_supplied(4, 1), 4);
        assert_eq!(movement_supplied(4, 2), 2);
    }
}

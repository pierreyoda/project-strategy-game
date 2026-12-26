//! Roads: what links a tile to the next, for units and supply to go along at half a point a tile
//! whatever the ground.
//!
//! A road is a state of the tiles it goes through rather than an entity of its own: each tile holds
//! the edges its roads leave by, and the tile across holds the matching one. It is the link that makes
//! the road, so two of them side by side are not one. Nobody owns a road, and everybody goes along it.
//!
//! Streets are the roads a settlement has within itself: from each of its districts to its seat, for
//! free. They are worked out from the districts, and kept apart from the roads that were laid.
//!
//! See `planning` for where a road may go, and `works` for how it gets laid.

#[cfg(test)]
mod laying_tests;
pub mod planning;
pub mod works;

use std::collections::BTreeMap;

use crate::{
    game::state::{TileIndex, World, WorldMut},
    hex_map::{
        coordinates::{CUBE_COORDS_CACHED_DIRECTIONS, CubeCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
    },
};

/// An edge of a hex, from 0 to 5: north-east first, then clockwise.
///
/// It is the bit it has in a tile's exits, and the order the roads' art is named in.
pub type Edge = usize;

pub const EDGES: std::ops::Range<Edge> = 0..6;

/// The edges a tile's roads leave by: the bit `1 << edge` of each.
pub type Exits = u8;

/// Where each edge's direction is among `CUBE_COORDS_CACHED_DIRECTIONS`, which start from the east and
/// go the other way round.
const DIRECTIONS: [usize; 6] = [1, 0, 5, 4, 3, 2];

/// The same edge, from the tile across it.
pub fn opposite(edge: Edge) -> Edge {
    (edge + 3) % 6
}

/// The tile across an edge, `None` beyond the poles.
pub fn across(shape: RectangularHexMapShape, tile: CubeCoords, edge: Edge) -> Option<CubeCoords> {
    shape.wrap(tile + CUBE_COORDS_CACHED_DIRECTIONS[DIRECTIONS[edge]])
}

/// The edge between two tiles, both on the map; `None` when they are not next to one another.
pub fn edge_between(
    shape: RectangularHexMapShape,
    from: CubeCoords,
    to: CubeCoords,
) -> Option<Edge> {
    EDGES
        .into_iter()
        .find(|&edge| across(shape, from, edge) == Some(to))
}

/// Whether a road goes from a tile to the one across an edge, a street or one that was laid.
pub fn is_linked(world: &World, tile: CubeCoords, edge: Edge) -> bool {
    world
        .tile(tile)
        .is_some_and(|tile| tile.artificial().exits() & (1 << edge) != 0)
}

/// Lay a road from a tile to the one across an edge: both hold it.
pub fn link(world: &mut WorldMut<'_>, tile: CubeCoords, edge: Edge) {
    let Some(next) = across(world.world().shape(), tile, edge) else {
        return;
    };
    for (coords, edge) in [(tile, edge), (next, opposite(edge))] {
        if let Some(tile) = world.tile_mut(coords) {
            tile.artificial_mut().add_road(edge);
        }
    }
}

/// Whether a street goes through a tile: a settlement or a finished district, and never on a mountain.
fn is_paved(world: &World, tile: CubeCoords) -> bool {
    world.tile(tile).is_some_and(|tile| {
        let artificial = tile.artificial();
        artificial.owner().is_some()
            && tile.natural().terrain() != TerrainKind::Mountains
            && (artificial.settlement().is_some()
                || artificial
                    .district()
                    .is_some_and(|district| district.is_laid_out()))
    })
}

/// The edges a district tries for its street, in order. Of two that lead nearer its settlement, always
/// side by side, exactly one is even: taking it first has neighbors share a junction rather than each
/// get its own.
const STREET_EDGES: [Edge; 6] = [0, 2, 4, 1, 3, 5];

/// The streets of every settlement: a single one from each of its districts, to the next site on the
/// shortest way there. Linking all neighbors instead would make a grid of roundabouts out of a
/// settlement that filled up.
fn streets_of(world: &World) -> BTreeMap<TileIndex, Exits> {
    let shape = world.shape();
    let owner = |tile: CubeCoords| world.tile(tile).and_then(|tile| tile.artificial().owner());
    let mut streets = BTreeMap::new();
    let mut steps: BTreeMap<TileIndex, u32> = BTreeMap::new();
    let mut reached: Vec<(TileIndex, CubeCoords)> = Vec::new();
    for (_, settlement) in world.settlements().iter() {
        let seat = settlement.position();
        if let Some(index) = world.tile_index(seat)
            && is_paved(world, seat)
        {
            steps.insert(index, 0);
            reached.push((index, seat));
        }
    }
    // the list grows as it is gone through, nearest first
    let mut next = 0;
    while let Some(&(index, tile)) = reached.get(next) {
        next += 1;
        let step = steps[&index];
        let neighbors: Vec<Option<(TileIndex, CubeCoords)>> = EDGES
            .map(|edge| {
                let neighbor = across(shape, tile, edge)?;
                let index = world.tile_index(neighbor)?;
                (owner(neighbor) == owner(tile)).then_some((index, neighbor))
            })
            .collect();
        for &(index, neighbor) in neighbors.iter().flatten() {
            if !steps.contains_key(&index) && is_paved(world, neighbor) {
                steps.insert(index, step + 1);
                reached.push((index, neighbor));
            }
        }
        let nearer = STREET_EDGES.into_iter().find_map(|edge| {
            let (index, _) = neighbors[edge]?;
            (steps.get(&index)? + 1 == step).then_some((edge, index))
        });
        if let Some((edge, towards)) = nearer {
            *streets.entry(index).or_default() |= 1 << edge;
            *streets.entry(towards).or_default() |= 1 << opposite(edge);
        }
    }
    streets
}

/// Bring the streets up to date with the districts, marking the tiles they changed on: once a
/// settlement is founded or a district finished, and when a game starts.
pub fn pave_streets(world: &mut WorldMut<'_>) {
    let state = world.world();
    let streets = streets_of(state);
    let changed: Vec<(CubeCoords, Exits)> = state
        .shape()
        .coords()
        .enumerate()
        .filter_map(|(index, coords)| {
            let exits = streets
                .get(&(index as TileIndex))
                .copied()
                .unwrap_or_default();
            let before = state.tile(coords)?.artificial().streets();
            (exits != before).then_some((coords, exits))
        })
        .collect();
    for (coords, exits) in changed {
        if let Some(tile) = world.tile_mut(coords) {
            tile.artificial_mut().set_streets(exits);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{EDGES, Exits, across, edge_between, is_linked, link, opposite, pave_streets};
    use crate::{
        game::{
            commands::GameCommand,
            journal::TurnChanges,
            session::GameSession,
            state::{World, WorldMut},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
        },
        simulation::{
            districts::District,
            ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
            military::{Unit, UnitTemplate},
            movement,
            nations::Nation,
            settlements::{Settlement, SettlementLevel, SettlementLevels},
            strength::Recovery,
        },
    };

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    /// What a test puts on a tile.
    #[derive(Clone, Copy, PartialEq)]
    enum Site {
        Bare,
        /// The first nation's settlement: one per map.
        Seat,
        District,
        /// A district on a mountain.
        Peak,
        UnderWay,
        Rivals,
    }
    use Site::{Bare, Peak, Rivals, Seat, UnderWay};

    /// A map `columns` wide, row by row from north to south, its streets paved.
    fn world_of(columns: i16, sites: &[Site]) -> World {
        let shape = RectangularHexMapShape::new(columns, sites.len() as i16 / columns);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for (coords, site) in shape.coords().zip(sites) {
            let mut tile = HexMapTile::from_properties(120);
            if *site == Peak {
                tile.natural_mut().set_terrain(TerrainKind::Mountains);
            }
            tiles.insert(coords, tile);
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let [first, second] = ["first", "second"].map(|name| {
            world.register_nation(Nation::new(
                SimulationID::new_abstract_id(name),
                name.to_string(),
            ))
        });
        write(&mut world, |gate| {
            let seat = sites.iter().position(|&site| site == Seat).unwrap();
            let seat = gate.world().tile_coords(seat as u32).unwrap();
            let settlement = gate.insert_settlement(Settlement::found("S".into(), first, seat));
            for (coords, &site) in shape.coords().zip(sites) {
                put(gate, coords, site, settlement, second);
            }
            pave_streets(gate);
        });
        world
    }

    fn put(
        gate: &mut WorldMut<'_>,
        coords: CubeCoords,
        site: Site,
        settlement: SettlementId,
        rival: NationId,
    ) {
        let district = match site {
            Bare | Seat => return,
            UnderWay => District::order(settlement, 2),
            Site::District | Peak | Rivals => District::laid_out(settlement),
        };
        let owner = match site {
            Rivals => rival,
            _ => NationId::from_index(0),
        };
        let ground = gate.tile_mut(coords).unwrap().artificial_mut();
        ground.set_owner(Some(owner));
        ground.set_district(Some(district));
    }

    fn write<T>(world: &mut World, write: impl FnOnce(&mut WorldMut<'_>) -> T) -> (T, Vec<u32>) {
        let mut changes = TurnChanges::new();
        let result = write(&mut WorldMut::new(world, &mut changes));
        (result, changes.tiles().collect())
    }

    fn streets(world: &World) -> Vec<Exits> {
        world
            .shape()
            .coords()
            .map(|coords| world.tile(coords).unwrap().artificial().exits())
            .collect()
    }

    #[test]
    fn test_edges_go_clockwise_from_the_north_east_as_the_art_counts_them() {
        let shape = RectangularHexMapShape::new(6, 5);
        // the client's `EDGE_STEPS`
        for (tile, around) in [
            ((2, 2), [(2, 1), (3, 2), (2, 3), (1, 3), (1, 2), (1, 1)]),
            ((2, 1), [(3, 0), (3, 1), (3, 2), (2, 2), (1, 1), (2, 0)]),
            // and around the back of the map
            ((5, 1), [(0, 0), (0, 1), (0, 2), (5, 2), (4, 1), (5, 0)]),
        ] {
            let tile = at(tile.0, tile.1);
            for (edge, (col, row)) in around.into_iter().enumerate() {
                let next = at(col, row);
                assert_eq!(across(shape, tile, edge), Some(next), "edge {edge}");
                assert_eq!(edge_between(shape, tile, next), Some(edge));
                assert_eq!(edge_between(shape, next, tile), Some(opposite(edge)));
            }
        }
        assert_eq!(across(shape, at(2, 0), 0), None, "beyond the pole");
        assert_eq!(edge_between(shape, at(2, 2), at(4, 2)), None);
        assert_eq!(edge_between(shape, at(2, 2), at(2, 2)), None);
    }

    #[test]
    fn test_streets_join_a_settlement_to_the_districts_around_it() {
        for center in [7, 12] {
            let mut sites = [Site::District; 25];
            sites[center] = Seat;
            assert_eq!(streets(&world_of(5, &sites))[center], 63);

            let shape = RectangularHexMapShape::new(5, 5);
            let seat = shape.coords().nth(center).unwrap();
            for exits in 0..64 {
                let mut sites = [Bare; 25];
                sites[center] = Seat;
                for edge in EDGES.filter(|edge| exits & (1 << edge) != 0) {
                    let next = across(shape, seat, edge).unwrap();
                    sites[shape.coords().position(|tile| tile == next).unwrap()] = Site::District;
                }
                assert_eq!(streets(&world_of(5, &sites))[center], exits);
            }
        }
    }

    #[test]
    fn test_each_district_of_two_full_rings_gets_one_street_towards_its_settlement() {
        let shape = RectangularHexMapShape::new(9, 9);
        for center in [40, 49] {
            let seat = shape.coords().nth(center).unwrap();
            let sites: Vec<Site> = shape
                .coords()
                .map(|tile| match shape.distance(seat, tile) {
                    0 => Seat,
                    1 | 2 => Site::District,
                    _ => Bare,
                })
                .collect();
            let exits: Vec<Vec<usize>> = streets(&world_of(9, &sites))
                .into_iter()
                .map(|exits| EDGES.filter(|edge| exits & (1 << edge) != 0).collect())
                .collect();
            assert_eq!(exits.iter().flatten().count(), 2 * 18);
            assert_eq!(exits[center], [0, 1, 2, 3, 4, 5]);
            // the seat's junction and three others, for eighteen districts
            assert_eq!(exits.iter().filter(|of| of.len() >= 3).count(), 4);
            // no street turns back on itself past the district it serves
            assert!(
                exits
                    .iter()
                    .all(|of| !matches!(of[..], [a, b] if b - a == 1 || b - a == 5))
            );
        }
    }

    #[test]
    fn test_streets_go_around_mountains_and_leave_a_district_on_one_without() {
        let district = Site::District;
        assert_eq!(
            streets(&world_of(5, &[Seat, Peak, district, Bare, Bare])),
            [0; 5]
        );
        // the far one goes by the row below
        let sites = [Seat, Peak, district, Bare, district, district, Bare, Bare];
        assert_eq!(streets(&world_of(4, &sites)), [4, 0, 8, 0, 34, 17, 0, 0]);
    }

    #[test]
    fn test_streets_go_around_the_back_of_the_map_and_to_nothing_unfinished_or_foreign() {
        let sites = [Seat, UnderWay, Rivals, Site::District, Bare, Site::District];
        assert_eq!(streets(&world_of(6, &sites)), [16, 0, 0, 0, 0, 2]);
    }

    #[test]
    fn test_paving_follows_the_districts_and_marks_only_what_changed() {
        let mut world = world_of(5, &[Seat, Site::District, UnderWay, Site::District, Bare]);
        assert_eq!(streets(&world), [2, 16, 0, 0, 0]);
        let (_, marked) = write(&mut world, pave_streets);
        assert_eq!(marked, [0; 0], "nothing to repaint");

        write(&mut world, |gate| {
            let ground = gate.tile_mut(at(2, 0)).unwrap().artificial_mut();
            ground.district_mut().unwrap().advance_works();
            assert!(ground.district_mut().unwrap().advance_works());
        });
        let (_, marked) = write(&mut world, pave_streets);
        assert_eq!(streets(&world), [2, 18, 18, 16, 0]);
        assert_eq!(marked, [1, 2, 3]);

        // the one in the middle changes hands
        write(&mut world, |gate| {
            let ground = gate.tile_mut(at(1, 0)).unwrap().artificial_mut();
            ground.set_owner(Some(NationId::from_index(1)));
        });
        let (_, marked) = write(&mut world, pave_streets);
        assert_eq!(streets(&world), [0; 5]);
        assert_eq!(marked, [0, 1, 2, 3]);
    }

    /// A map 12 tiles by 5, hills but for its third row, where the first nation's settlement stands at
    /// (0, 2), supplying 3 points around it - and a scout of 2 points on (1, 2), who sees all of it.
    fn hilly_session(roads: &[&[(i16, i16)]]) -> (GameSession, UnitId) {
        let mut sites = [Bare; 60];
        sites[24] = Seat;
        let mut world = world_of(12, &sites);
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(3),
            ..SettlementLevel::default()
        }]));
        let template = UnitTemplate::new(
            SimulationID::new_abstract_id("test:scout"),
            "scout".to_string(),
            2,
            12,
            4,
            Recovery::UpTo(1),
        );
        let unit = Unit::recruit(&template, NationId::from_index(0), at(1, 2));
        world.register_unit_template(template);
        let (scout, _) = write(&mut world, |gate| {
            for coords in gate.world().shape().coords().collect::<Vec<_>>() {
                if OffsetCoords::from(coords).row() != 2 {
                    let ground = gate.tile_mut(coords).unwrap().natural_mut();
                    ground.set_terrain(TerrainKind::Hills);
                }
            }
            for road in roads {
                lay(gate, road);
            }
            gate.insert_unit(unit)
        });
        (GameSession::new(world, 7, NationId::from_index(0)), scout)
    }

    fn lay(gate: &mut WorldMut<'_>, road: &[(i16, i16)]) {
        for step in road.windows(2) {
            let [from, to] = [step[0], step[1]].map(|(col, row)| at(col, row));
            let edge = edge_between(gate.world().shape(), from, to).expect("a step");
            link(gate, from, edge);
        }
    }

    /// Where a walk leaves the scout, and the half points it has left there.
    fn walk(session: &mut GameSession, scout: UnitId, path: &[(i16, i16)]) -> (OffsetCoords, u8) {
        session
            .submit(GameCommand::MoveUnit {
                unit: scout,
                path: path.iter().map(|&(col, row)| at(col, row)).collect(),
            })
            .expect("the walk is within its points");
        let unit = session.world().units().get(scout).unwrap();
        (unit.position().into(), unit.movement_left())
    }

    #[test]
    fn test_a_unit_goes_along_a_road_at_half_a_point_a_tile_whatever_the_ground() {
        // up into the hills, and west around the back of the map
        let road = [(1, 2), (0, 1), (11, 1), (10, 1), (9, 1)];
        let (mut session, scout) = hilly_session(&[&road]);
        let reach = movement::reachable(session.world(), NationId::from_index(0), scout).unwrap();
        for (step, &(col, row)) in road.iter().enumerate() {
            let tile = session.world().tile_index(at(col, row)).unwrap();
            let position = reach.tiles.binary_search(&tile).expect("within reach");
            assert_eq!(usize::from(reach.costs[position]), step);
        }
        assert_eq!(
            walk(&mut session, scout, &road[1..]),
            (OffsetCoords::new(9, 1), 0)
        );
    }

    #[test]
    fn test_half_a_point_is_enough_to_step_off_a_road_into_the_hills() {
        let (mut session, scout) = hilly_session(&[&[(1, 2), (2, 2), (3, 2), (4, 2)]]);
        let path = [(2, 2), (3, 2), (4, 2)];
        assert_eq!(walk(&mut session, scout, &path).1, 1);
        assert_eq!(
            walk(&mut session, scout, &[(4, 1)]),
            (OffsetCoords::new(4, 1), 0)
        );
    }

    #[test]
    fn test_roads_side_by_side_are_not_linked() {
        // one along the plain and one along the hills north of it
        let roads: [&[(i16, i16)]; 2] = [&[(1, 2), (2, 2)], &[(1, 1), (2, 1)]];
        let (mut session, scout) = hilly_session(&roads);
        assert!(is_linked(session.world(), at(2, 2), 4));
        assert!(!is_linked(session.world(), at(2, 2), 0), "nor with (2, 1)");
        assert_eq!(walk(&mut session, scout, &[(2, 2)]).1, 3);
        // the hill's own two points, for what it has left
        assert_eq!(walk(&mut session, scout, &[(2, 1)]).1, 0);
    }

    #[test]
    fn test_supply_goes_twice_as_far_along_a_road_as_over_a_plain() {
        let supplied = |session: &GameSession, col, row| {
            session
                .world()
                .supplies(NationId::from_index(0), at(col, row))
        };
        let (session, _) = hilly_session(&[]);
        assert!(supplied(&session, 3, 2) && !supplied(&session, 4, 2));
        assert!(supplied(&session, 9, 2) && !supplied(&session, 8, 2));

        let road: Vec<(i16, i16)> = (0..8).map(|col| (col, 2)).collect();
        let (session, _) = hilly_session(&[&road]);
        assert!(supplied(&session, 6, 2) && !supplied(&session, 7, 2));
        // off the road, the hills take what they always do, in full
        assert!(supplied(&session, 2, 1) && !supplied(&session, 4, 1));
        assert!(!supplied(&session, 8, 2), "the other way is as it was");
    }
}

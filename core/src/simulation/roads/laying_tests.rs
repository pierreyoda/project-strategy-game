//! Laying roads, order to finish: a `Field` is a map drawn in letters, played through a session.

use std::collections::BTreeMap;

use super::{
    edge_between, is_linked,
    planning::{GroundRefusal, RoadGround, RoadPlan, RoadRefusal, RoadRules, RoadSurvey},
};
use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        journal::TurnChanges,
        projection::RoadsMeta,
        session::GameSession,
        state::{TileIndex, World, WorldMut},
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
        military::{Unit, UnitTemplate},
        nations::Nation,
        resources::{Resource, ResourceDataStore, ResourceQuantity},
        settlements::Settlement,
        strength::Recovery,
    },
};

type Spot = (i16, i16);

fn at((col, row): Spot) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

struct Field {
    session: GameSession,
    first: NationId,
    second: NationId,
    rival: UnitId,
}

impl Field {
    /// `.` is plain, `h` hills, `f` a forest on a plain, `i` rough ice, `^` mountains, `~` water, `S` the
    /// first nation's settlement, `R` the second's. The first has seen the whole map, but for `?`: plains
    /// out of its sight. A scout of the second's stands on its settlement.
    fn new(rows: &[&str]) -> Self {
        Self::at_a_pace(rows, 1)
    }

    fn at_a_pace(rows: &[&str], tiles_per_turn: u8) -> Self {
        let shape = RectangularHexMapShape::new(rows[0].len() as i16, rows.len() as i16);
        let letters: Vec<char> = rows.iter().flat_map(|row| row.chars()).collect();
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for (coords, letter) in shape.coords().zip(&letters) {
            let mut tile = HexMapTile::from_properties(120);
            let ground = tile.natural_mut();
            ground.set_terrain(match letter {
                'h' => TerrainKind::Hills,
                'i' => TerrainKind::RoughIce,
                '^' => TerrainKind::Mountains,
                '~' => TerrainKind::DeepWater,
                _ => TerrainKind::Flat,
            });
            if *letter == 'f' {
                ground.set_vegetation(Vegetation::Forest);
            }
            tiles.insert(coords, tile);
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.set_road_rules(RoadRules {
            cost: [(Resource::Credits, 20), (Resource::Metals, 10)].into(),
            rough: 2,
            tiles_per_turn,
        });
        let scout = UnitTemplate::new(
            SimulationID::new_abstract_id("test:scout"),
            "scout".to_string(),
            2,
            0,
            4,
            Recovery::UpTo(1),
        );
        let [first, second] = ["first", "second"].map(|name| {
            let mut nation = Nation::new(SimulationID::new_abstract_id(name), name.to_string());
            nation.resources_mut().replenish(Resource::Credits, 1000);
            nation.resources_mut().replenish(Resource::Metals, 1000);
            world.register_nation(nation)
        });
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let mut rival = None;
        for (coords, letter) in shape.coords().zip(&letters) {
            let owner = match letter {
                'S' => first,
                'R' => second,
                _ => continue,
            };
            gate.insert_settlement(Settlement::found("Seat".to_string(), owner, coords));
            if owner == second {
                rival = Some(gate.insert_unit(Unit::recruit(&scout, second, coords)));
            }
        }
        world.register_unit_template(scout);
        let mut field = Self {
            session: GameSession::new(world, 7, first),
            first,
            second,
            rival: rival.expect("a rival on the map"),
        };
        let seen: Vec<usize> = (0..letters.len())
            .filter(|&index| letters[index] != '?')
            .collect();
        field.session.write(|world| {
            let fog = world.fog_mut(first).unwrap();
            seen.iter().for_each(|&index| fog.reveal(index));
        });
        field
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn index(&self, spot: Spot) -> TileIndex {
        self.world().tile_index(at(spot)).unwrap()
    }

    fn spots(&self, path: &[TileIndex]) -> Vec<Spot> {
        path.iter()
            .map(|&tile| {
                let offset = OffsetCoords::from(self.world().tile_coords(tile).unwrap());
                (offset.col(), offset.row())
            })
            .collect()
    }

    fn survey(&self) -> RoadSurvey {
        RoadSurvey::of(self.world(), self.first).expect("the scenario has roads")
    }

    fn route(&self, stops: &[Spot]) -> Result<RoadPlan, RoadRefusal> {
        let stops: Vec<TileIndex> = stops.iter().map(|&stop| self.index(stop)).collect();
        self.survey().route(&stops)
    }

    fn lay(&mut self, path: &[Spot]) -> Result<(), CommandRejection> {
        self.session.submit(GameCommand::LayRoad {
            path: path.iter().copied().map(at).collect(),
        })
    }

    /// Order the route through some stops, as the road tool does.
    fn lay_route(&mut self, stops: &[Spot]) -> RoadPlan {
        let plan = self.route(stops).expect("a way there");
        let path = self.spots(&plan.path);
        self.lay(&path).expect("what the preview showed");
        plan
    }

    fn play_turn(&mut self) -> Vec<String> {
        self.session.begin_turn().expect("nothing in the way");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        let events = self.session.drain_events().into_iter();
        events
            .filter_map(|event| match event {
                GameEvent::Log { message, .. } => Some(message),
                _ => None,
            })
            .collect()
    }

    fn held(&self) -> (ResourceQuantity, ResourceQuantity) {
        let nation = self.world().nations().get(self.first).unwrap();
        let [credits, metals] = [Resource::Credits, Resource::Metals]
            .map(|resource| nation.resources().quantity_of(resource));
        (credits, metals)
    }

    /// How many steps of a path a road goes along, from its start.
    fn laid(&self, path: &[Spot]) -> usize {
        path.windows(2)
            .take_while(|step| {
                let [from, to] = [at(step[0]), at(step[1])];
                let edge = edge_between(self.world().shape(), from, to).expect("a step");
                is_linked(self.world(), from, edge)
            })
            .count()
    }

    fn told(&self, viewer: NationId, of: NationId) -> Option<RoadsMeta> {
        let mut nations = self.session.snapshot(viewer).meta.nations.into_iter();
        nations.find(|nation| nation.id == of.raw()).unwrap().roads
    }

    fn turns_left(&self) -> Vec<(u16, u16)> {
        let roads = self.told(self.first, self.first).expect("its own");
        let works = roads.works.iter();
        works
            .map(|works| (works.turns_left, works.turns_total))
            .collect()
    }
}

fn refused(reason: &'static str) -> Result<(), CommandRejection> {
    Err(CommandRejection::IllegalPlacement { reason })
}

/// Water around the poles, for a map the ways of go neither around.
const STRAIT: [&str; 3] = ["~~~~~~~~~~", "S.hfi....R", "~~~~~~~~~~"];

#[test]
fn test_a_road_is_paid_at_once_and_laid_a_tile_a_turn_each_of_use_as_soon() {
    let mut field = Field::new(&STRAIT);
    let path = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)];
    let plan = field.lay_route(&[(0, 1), (4, 1)]);
    assert_eq!(field.spots(&plan.path), path);
    // a plain, then hills, a forest and ice at double the price
    assert_eq!((plan.tiles, plan.turns), (4, 4));
    let cost: BTreeMap<_, _> = [(Resource::Credits, 140), (Resource::Metals, 70)].into();
    assert_eq!(plan.cost, cost);
    assert_eq!(field.held(), (860, 930));
    // 1, 2, 2 and 3 points, in halves
    assert_eq!((plan.walk_before, plan.walk_after), (16, 4));

    assert_eq!(field.laid(&path), 0);
    for turn in 1..=4 {
        assert_eq!(field.turns_left(), [(5 - turn, 4)]);
        let told = field.play_turn();
        assert_eq!(field.laid(&path), usize::from(turn));
        assert_eq!(told.contains(&"A road is finished.".to_string()), turn == 4);
    }
    assert_eq!(field.turns_left(), []);
    assert_eq!(field.held(), (860, 930), "and nothing once it is laid");
    assert_eq!(
        field.route(&[(0, 1), (4, 1)]),
        Err(RoadRefusal::NothingToLay)
    );
}

#[test]
fn test_no_road_is_ever_laid_on_a_mountain_nor_on_water() {
    let mut field = Field::new(&["S.^..R", "..^~..", "......"]);
    assert_eq!(
        field.lay(&[(0, 0), (1, 0), (2, 0), (3, 0)]),
        refused("a road cannot cross mountains")
    );
    assert_eq!(
        field.lay(&[(0, 0), (1, 0), (2, 0)]),
        refused("a road cannot cross mountains"),
        "nor does it end on one"
    );
    assert_eq!(
        field.route(&[(0, 0), (3, 1)]),
        Err(RoadRefusal::Ground {
            tile: field.index((3, 1)),
            refusal: GroundRefusal::Water
        })
    );
    assert_eq!(field.held(), (1000, 1000), "nothing was paid");
    let ground = field.survey().ground().to_vec();
    let of = |spot| ground[field.index(spot) as usize];
    assert_eq!(of((0, 0)), RoadGround::Start);
    assert_eq!(of((1, 0)), RoadGround::Open);
    assert_eq!(of((2, 0)), RoadGround::Refused(GroundRefusal::Mountains));
    assert_eq!(of((5, 0)), RoadGround::Refused(GroundRefusal::RivalLand));
}

#[test]
fn test_a_route_goes_around_mountains_or_says_there_is_no_way() {
    let field = Field::new(&["~~~~~~~", "S.^..~R", "~~..~~~"]);
    let plan = field.route(&[(0, 1), (4, 1)]).unwrap();
    assert_eq!(
        field.spots(&plan.path),
        [(0, 1), (1, 1), (2, 2), (3, 2), (3, 1), (4, 1)]
    );
    let walled = Field::new(&["~~~~~~~", "S.^..~R", "~~~~~~~"]);
    assert_eq!(walled.route(&[(0, 1), (4, 1)]), Err(RoadRefusal::NoWay));
}

#[test]
fn test_a_route_takes_the_cheapest_way_then_the_shortest() {
    // over a hill or around it is the same price, but not as long
    let field = Field::new(&["......", "Sh..~R", "~~~~~~"]);
    let plan = field.route(&[(0, 1), (2, 1)]).unwrap();
    assert_eq!(field.spots(&plan.path), [(0, 1), (1, 1), (2, 1)]);
    // over two is dearer than around them
    let field = Field::new(&["......", "Shh.~R", "~~~~~~"]);
    let plan = field.route(&[(0, 1), (3, 1)]).unwrap();
    assert_eq!(
        field.spots(&plan.path),
        [(0, 1), (1, 0), (2, 0), (3, 0), (3, 1)]
    );
    assert_eq!(plan.cost[&Resource::Credits], 80);
}

#[test]
fn test_a_route_passes_by_its_stops_and_pays_for_a_tile_once() {
    let field = Field::new(&["......", "S...~R", "......"]);
    let plan = field.route(&[(0, 1), (2, 0), (3, 1)]).unwrap();
    assert!(plan.path.contains(&field.index((2, 0))));
    // there and back
    let plan = field.route(&[(0, 1), (2, 1), (1, 1)]).unwrap();
    assert_eq!(field.spots(&plan.path), [(0, 1), (1, 1), (2, 1), (1, 1)]);
    assert_eq!((plan.tiles, plan.turns), (2, 2));
    assert_eq!(plan.cost[&Resource::Metals], 20);
}

#[test]
fn test_a_road_starts_from_what_stands_or_from_a_road_and_goes_step_by_step() {
    let mut field = Field::new(&STRAIT);
    let start = "a road starts from a settlement, a building or another road";
    assert_eq!(field.lay(&[(1, 1), (2, 1)]), refused(start));
    assert_eq!(field.route(&[(1, 1), (2, 1)]), Err(RoadRefusal::NoStart));
    assert_eq!(
        field.lay(&[(0, 1), (2, 1)]),
        refused("the road skips a tile")
    );
    assert_eq!(
        field.lay(&[(0, 1)]),
        refused("a road goes from a tile to another")
    );
    assert_eq!(
        field.lay(&[]),
        refused("a road goes from a tile to another")
    );
    assert_eq!(
        field.lay(&[(0, 1), (0, -1)]),
        refused("the road leaves the map")
    );

    field.lay(&[(0, 1), (1, 1)]).unwrap();
    assert_eq!(field.lay(&[(1, 1), (2, 1)]), refused(start), "not laid yet");
    field.play_turn();
    field.lay(&[(1, 1), (2, 1)]).expect("from a road now");
}

#[test]
fn test_a_road_too_dear_is_refused_whole() {
    let mut field = Field::new(&STRAIT);
    let first = field.first;
    field.session.write(|world| {
        let stock = world.nation_mut(first).unwrap().resources_mut();
        stock.consume(Resource::Metals, 965);
    });
    assert_eq!(
        field.lay(&[(0, 1), (1, 1), (2, 1), (3, 1)]),
        Err(CommandRejection::InsufficientResources {
            resource: Resource::Metals,
            missing: 15
        })
    );
    assert_eq!((field.held(), field.turns_left()), ((1000, 35), vec![]));
}

#[test]
fn test_a_road_goes_along_those_there_are_for_free_and_joins_them_with_its_last_tile() {
    let mut field = Field::new(&["......~R", "S......~", "......~~"]);
    let road = [(0, 1), (1, 1), (2, 1), (3, 1)];
    field.lay(&road).unwrap();
    for _ in 0..3 {
        field.play_turn();
    }
    let held = field.held();
    // from the settlement again: it follows the road, then leaves it
    let plan = field.lay_route(&[(0, 1), (5, 1)]);
    assert_eq!((plan.tiles, plan.turns), (2, 2));
    assert_eq!(field.held(), (held.0 - 40, held.1 - 20));
    // half a point along the road there is, two halves a tile after it
    assert_eq!((plan.walk_before, plan.walk_after), (3 + 4, 5));
    field.play_turn();
    assert_eq!(
        field.laid(&[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]),
        4
    );

    // a loop back onto the road, whose last link comes with its last tile
    let mut field = Field::new(&["......~R", "S......~", "......~~"]);
    field.lay(&road).unwrap();
    for _ in 0..3 {
        field.play_turn();
    }
    let bend = [(1, 1), (2, 0), (3, 0), (3, 1)];
    field.lay(&bend).unwrap();
    assert_eq!(field.turns_left(), [(2, 2)]);
    field.play_turn();
    assert_eq!(field.laid(&bend), 1);
    field.play_turn();
    assert_eq!(field.laid(&bend), 3);
}

#[test]
fn test_two_roads_side_by_side_are_joined_for_free_in_a_turn() {
    let mut field = Field::new(&["......~R", "S......~", "......~~"]);
    field.lay(&[(0, 1), (1, 0), (2, 0)]).unwrap();
    field.lay(&[(0, 1), (1, 1), (2, 1)]).unwrap();
    assert_eq!(field.turns_left(), [(2, 2), (2, 2)], "both at once");
    for _ in 0..2 {
        field.play_turn();
    }
    let held = field.held();
    let plan = field.lay_route(&[(2, 0), (1, 1)]);
    assert_eq!((plan.tiles, plan.turns, plan.cost.len()), (0, 1, 0));
    assert_eq!(field.held(), held);
    field.play_turn();
    assert_eq!(field.laid(&[(2, 0), (1, 1)]), 1);
}

#[test]
fn test_a_road_over_one_under_way_is_not_paid_twice_nor_any_faster() {
    let mut field = Field::new(&STRAIT);
    field.lay_route(&[(0, 1), (3, 1)]);
    let held = field.held();
    let survey = field.route(&[(0, 1), (3, 1)]);
    assert_eq!(survey, Err(RoadRefusal::NothingToLay), "it is on its way");
    let plan = field.lay_route(&[(0, 1), (5, 1)]);
    assert_eq!((plan.tiles, plan.turns), (2, 5));
    assert_eq!(field.held(), (held.0 - 60, held.1 - 30));
    let path = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1)];
    for turn in 1..=5 {
        assert_eq!(field.turns_left().last(), Some(&(6 - turn, 5)));
        field.play_turn();
        assert_eq!(field.laid(&path), usize::from(turn));
    }
    assert_eq!(field.turns_left(), []);
}

#[test]
fn test_the_scenario_sets_how_fast_roads_are_laid() {
    let mut field = Field::at_a_pace(&STRAIT, 3);
    let path = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1)];
    let plan = field.lay_route(&[(0, 1), (5, 1)]);
    assert_eq!(plan.turns, 2);
    field.play_turn();
    assert_eq!((field.laid(&path), field.turns_left()), (3, vec![(1, 2)]));
    field.play_turn();
    assert_eq!((field.laid(&path), field.turns_left()), (5, vec![]));
}

#[test]
fn test_works_wait_for_a_rivals_unit_to_leave_and_end_at_a_rivals_land() {
    let mut field = Field::new(&STRAIT);
    let (rival, second) = (field.rival, field.second);
    let stand = |field: &mut Field, spot: Spot| {
        let place =
            |world: &mut WorldMut<'_>| world.unit_mut(rival).unwrap().set_position(at(spot));
        field.session.write(place);
    };
    let path = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)];
    field.lay(&path).unwrap();
    stand(&mut field, (2, 1));
    for _ in 0..3 {
        field.play_turn();
    }
    assert_eq!((field.laid(&path), field.turns_left()), (1, vec![(3, 4)]));
    stand(&mut field, (9, 1));
    field.play_turn();
    assert_eq!(field.laid(&path), 2);

    let held = field.held();
    field.session.write(|world| {
        let ground = world.tile_mut(at((3, 1))).unwrap().artificial_mut();
        ground.set_owner(Some(second));
    });
    let told = field.play_turn();
    assert!(told.contains(&"A road stops short: a rival holds the land ahead.".to_string()));
    assert_eq!((field.laid(&path), field.turns_left()), (2, vec![]));
    assert_eq!(field.held(), held, "nothing comes back");
}

#[test]
fn test_unexplored_ground_is_neither_crossed_nor_told_of() {
    // the only way is out of sight, over plains or not
    let mut field = Field::new(&["~~~~~~~~~~", "S..?..~~R~", "~~~~~~~~~~"]);
    assert_eq!(field.route(&[(0, 1), (5, 1)]), Err(RoadRefusal::NoWay));
    let path = [(0, 1), (1, 1), (2, 1), (3, 1)];
    let unseen = refused("a road cannot go over unexplored ground");
    assert_eq!(field.lay(&path), unseen);
    let before = field.survey().ground().to_vec();

    // a mountain and a rival's road there change nothing of it
    let second = field.second;
    field.session.write(|world| {
        let tile = world.tile_mut(at((3, 1))).unwrap();
        tile.natural_mut().set_terrain(TerrainKind::Mountains);
        tile.artificial_mut().set_owner(Some(second));
    });
    assert_eq!(field.survey().ground(), before);
    assert_eq!(field.lay(&path), unseen);
}

#[test]
fn test_many_short_roads_are_laid_no_faster_than_a_long_one() {
    let mut field = Field::new(&STRAIT);
    for end in 1..=4 {
        let plan = field.lay_route(&[(0, 1), (end, 1)]);
        assert_eq!((plan.tiles, plan.turns), (1, end as u16));
    }
    let path = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)];
    for turn in 1..=4 {
        field.play_turn();
        assert_eq!(field.laid(&path), turn);
    }
    assert_eq!(field.turns_left(), []);
}

#[test]
fn test_a_rivals_works_are_not_told_of() {
    let mut field = Field::new(&STRAIT);
    field.lay_route(&[(0, 1), (3, 1)]);
    let own = field.told(field.first, field.first).unwrap();
    assert_eq!(own.works[0].front, field.index((1, 1)));
    assert_eq!(own.rules.rough, 2);
    assert_eq!(field.told(field.second, field.first), None);
    assert_eq!(field.told(field.first, field.second), None);
}

#[test]
fn test_a_scenario_without_roads_lays_none() {
    let mut field = Field::new(&STRAIT);
    let mut world = World::new(
        field.world().shape(),
        HexMap::from_tiles(HexMapStorage::new()),
    );
    let nation = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("first"),
        "first".to_string(),
    ));
    assert!(RoadSurvey::of(&world, nation).is_none());
    field.session = GameSession::new(world, 7, nation);
    assert_eq!(
        field.lay(&[(0, 1), (1, 1)]),
        refused("the scenario has no roads")
    );
}

/// Whatever the ground, the stops and the roads already under way: an order costs and takes what its
/// preview said, and goes over nothing it should not.
#[test]
fn test_an_order_always_does_as_its_preview_said() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut draw = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let (mut laid, mut refused) = (0, 0);
    for game in 0..150 {
        let mut letters: Vec<char> = (0..72)
            .map(|_| ['.', '.', '.', 'h', 'f', 'i', '^', '^', '~', '?'][draw(10)])
            .collect();
        (letters[37], letters[71]) = ('S', 'R');
        let rows: Vec<String> = letters.chunks(12).map(|row| row.iter().collect()).collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let mut field = Field::at_a_pace(&rows, 1 + (game % 3) as u8);
        let mut expected = Vec::new();
        for _ in 0..4 {
            let mut stops = vec![field.index((1, 3))];
            stops.extend((0..1 + draw(2)).map(|_| draw(72) as TileIndex));
            let Ok(plan) = field.survey().route(&stops) else {
                refused += 1;
                continue;
            };
            let held = field.held();
            let path = field.spots(&plan.path);
            field.lay(&path).expect("what the preview showed");
            let [credits, metals] = [Resource::Credits, Resource::Metals]
                .map(|resource| plan.cost.get(&resource).copied().unwrap_or_default());
            assert_eq!(field.held(), (held.0 - credits, held.1 - metals));
            expected.push((path, plan.turns));
            laid += 1;
        }
        let last = expected.iter().map(|&(_, turns)| turns).max().unwrap_or(0);
        for turn in 1..=last {
            field.play_turn();
            for (path, turns) in &expected {
                let done = field.laid(path) + 1 == path.len();
                assert!(
                    done || turn < *turns,
                    "{rows:?} {path:?}: late on turn {turn}"
                );
            }
            let left = expected.iter().filter(|&&(_, turns)| turns > turn).count();
            assert_eq!(field.turns_left().len(), left, "{rows:?}");
        }
        for (coords, letter) in field.world().shape().coords().zip(&letters) {
            let exits = field.world().tile(coords).unwrap().artificial().exits();
            assert!(exits == 0 || !matches!(letter, '^' | '~'), "{rows:?}");
        }
    }
    assert!(laid > 150 && refused > 50, "{laid} laid, {refused} refused");
}

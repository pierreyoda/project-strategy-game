//! Two nations side by side, the first of which loses what it has to the second.

use super::{outpost, settlement};
use crate::{
    game::{
        journal::TurnChanges,
        state::{World, WorldMut},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        districts::District,
        ids::{BuildingId, NationId, SettlementId, SimulationID},
        incidents::Subject,
        nations::Nation,
        outposts::{self, OutpostLevel},
        settlements::Settlement,
    },
};

const CAMP: &str = "camp";
const DEPOT: &str = "depot";
const MINE: &str = "mine";

fn at((col, row): (i16, i16)) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

struct Country {
    world: World,
    changes: TurnChanges,
    first: NationId,
    second: NationId,
}

impl Country {
    fn new() -> Self {
        let shape = RectangularHexMapShape::new(30, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        for id in [CAMP, DEPOT, MINE] {
            let opening = OutpostLevel {
                opens: true,
                ..OutpostLevel::default()
            };
            let level = BuildingLevel {
                cost: [].into(),
                turns: 1,
                maintenance: [].into(),
                production: [].into(),
                housing: 0,
                stores: [].into(),
                sprite: id.to_string(),
                outpost: (id == CAMP).then_some(opening),
            };
            let template = BuildingTemplate::new(named(id), id.to_string(), None, vec![level]);
            world.register_building_template(if id == DEPOT {
                template.beside(named(CAMP))
            } else {
                template
            });
        }
        let [first, second] = ["First", "Second"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        Self {
            world,
            changes: TurnChanges::new(),
            first,
            second,
        }
    }

    fn gate(&mut self) -> WorldMut<'_> {
        WorldMut::new(&mut self.world, &mut self.changes)
    }

    /// A settlement with so many people, on the ring around it.
    fn settle(&mut self, nation: NationId, seat: (i16, i16), people: u32) -> SettlementId {
        let mut gate = self.gate();
        let founded = Settlement::found("Seat".to_string(), nation, at(seat));
        let id = gate.insert_settlement(founded);
        gate.set_population(id, people);
        let ring: Vec<CubeCoords> = gate.world().shape().neighbors(at(seat)).collect();
        for tile in ring {
            let ground = gate.tile_mut(tile).unwrap().artificial_mut();
            if ground.owner().is_none() {
                ground.set_owner(Some(nation));
            }
        }
        id
    }

    fn lay_out(&mut self, settlement: SettlementId, tile: (i16, i16)) {
        let nation = self.world.settlements().get(settlement).unwrap().owner();
        let mut gate = self.gate();
        let ground = gate.tile_mut(at(tile)).unwrap().artificial_mut();
        ground.set_owner(Some(nation));
        ground.set_district(Some(District::laid_out(settlement)));
    }

    /// A building that stands already.
    fn build(&mut self, id: &str, nation: NationId, seat: Seat, tile: (i16, i16)) -> BuildingId {
        let mut gate = self.gate();
        let ordered = Building::order(named(id), nation, seat, at(tile), 1);
        let building = gate.insert_building(ordered);
        gate.building_mut(building).unwrap().advance_works();
        if !matches!(seat, Seat::Settlement(_)) {
            outposts::settle_in(&mut gate, building);
            outposts::open_land(&mut gate, building);
        }
        building
    }

    fn owner(&self, tile: (i16, i16)) -> Option<NationId> {
        self.world.tile(at(tile)).unwrap().artificial().owner()
    }

    /// Who has a building, and the settlement it belongs to.
    fn holds(&self, building: BuildingId) -> Option<(NationId, Option<SettlementId>)> {
        let building = self.world.buildings().get(building)?;
        Some((building.owner(), building.settlement()))
    }

    fn land(&self, nation: NationId) -> usize {
        let shape = self.world.shape();
        shape
            .coords()
            .filter(|&coords| self.world.tile(coords).unwrap().artificial().owner() == Some(nation))
            .count()
    }
}

#[test]
fn test_a_settlement_goes_with_its_land_its_districts_and_its_buildings() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let seat = country.settle(first, (6, 4), 900);
    let theirs = country.settle(second, (20, 4), 500);
    // on the ring around it, and on the one after that
    country.lay_out(seat, (7, 4));
    country.lay_out(seat, (8, 4));
    let works = country.build(MINE, first, seat.into(), (8, 4));

    country.changes = TurnChanges::new();
    settlement(&mut country.gate(), seat, second);

    let taken = country.world.settlements().get(seat).unwrap();
    assert_eq!(taken.owner(), second);
    assert_eq!(country.world.population_of(taken), 900, "all as it was");
    assert_eq!(country.holds(works), Some((second, Some(seat))));
    for tile in [(6, 4), (5, 4), (7, 4), (8, 4)] {
        assert_eq!(country.owner(tile), Some(second), "{tile:?}");
    }
    assert_eq!(country.land(first), 0);
    let district = country.world.tile(at((8, 4))).unwrap().artificial();
    assert_eq!(district.district().map(District::settlement), Some(seat));

    let nations = country.world.nations();
    let [old, new] = [first, second].map(|nation| nations.get(nation).unwrap());
    assert_eq!((old.settlements(), old.capital()), (&[][..], None));
    assert_eq!(new.settlements(), [theirs, seat]);
    assert_eq!(new.capital(), Some(theirs), "it has one already");

    // a client is told of all of it
    let index = |tile| country.world.tile_index(at(tile)).unwrap();
    let marked: Vec<u32> = country.changes.tiles().collect();
    assert!(
        [(5, 4), (6, 4), (8, 4)]
            .iter()
            .all(|&tile| marked.contains(&index(tile)))
    );
    assert_eq!(country.changes.settlements().collect::<Vec<_>>(), [seat]);
    assert_eq!(country.changes.buildings().collect::<Vec<_>>(), [works]);
    assert_eq!(country.changes.nations().count(), 2);
}

#[test]
fn test_the_land_of_its_other_settlements_stays_and_the_largest_is_the_capital() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let capital = country.settle(first, (6, 4), 900);
    let near = country.settle(first, (9, 4), 100);
    let far = country.settle(first, (20, 4), 300);
    let capital_of = |country: &Country| {
        let nations = country.world.nations();
        nations.get(first).unwrap().capital()
    };
    assert_eq!(capital_of(&country), Some(capital));
    // laid out by the one, though the other is closer
    country.lay_out(capital, (8, 4));

    settlement(&mut country.gate(), capital, second);
    assert_eq!(country.owner((7, 4)), Some(second), "next to it");
    assert_eq!(country.owner((8, 4)), Some(second), "its own district");
    assert_eq!(country.owner((10, 4)), Some(first), "next to the other");
    assert_eq!(capital_of(&country), Some(far), "more people live there");
    let old = country.world.nations().get(first).unwrap();
    assert_eq!(old.settlements(), [near, far]);
}

#[test]
fn test_an_extractor_on_an_outposts_land_stays_with_the_outposts_nation() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let near = country.settle(first, (6, 4), 900);
    let far = country.settle(first, (20, 4), 300);
    country.build(CAMP, first, Seat::Alone, (11, 4));
    let mine = country.build(MINE, first, near.into(), (12, 4));

    settlement(&mut country.gate(), near, second);
    assert_eq!(country.holds(mine), Some((first, Some(far))));
    assert_eq!(country.owner((12, 4)), Some(first));

    // with no other to belong to, it goes along
    settlement(&mut country.gate(), far, second);
    assert_eq!(country.holds(mine), Some((second, Some(far))));
    assert_eq!(country.owner((12, 4)), Some(second));
    assert_eq!(country.owner((10, 4)), Some(first), "the outpost's still");
}

#[test]
fn test_an_outpost_goes_with_what_stands_beside_it_and_on_its_land() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let seat = country.settle(first, (4, 4), 900);
    let theirs = country.settle(second, (22, 4), 500);
    let camp = country.build(CAMP, first, Seat::Alone, (12, 4));
    let depot = country.build(DEPOT, first, Seat::Beside(camp), (13, 4));
    let mine = country.build(MINE, first, seat.into(), (11, 4));

    outpost(&mut country.gate(), camp, second);
    assert_eq!(country.holds(camp), Some((second, None)));
    assert_eq!(country.holds(depot), Some((second, None)));
    assert_eq!(country.holds(mine), Some((second, Some(theirs))));
    for tile in [(11, 4), (12, 4), (13, 4)] {
        assert_eq!(country.owner(tile), Some(second), "{tile:?}");
    }
    assert_eq!(country.owner((5, 4)), Some(first), "its settlement's");

    // the land is the outpost's still: it is let go of with it
    country.gate().remove_building(mine);
    country.gate().remove_building(depot);
    country.gate().remove_building(camp);
    assert_eq!(country.owner((11, 4)), None);
}

#[test]
fn test_an_extractor_goes_with_the_land_of_an_outpost_whose_new_nation_has_no_settlement() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let seat = country.settle(first, (4, 4), 900);
    let camp = country.build(CAMP, first, Seat::Alone, (12, 4));
    let mine = country.build(MINE, first, seat.into(), (11, 4));

    outpost(&mut country.gate(), camp, second);
    assert_eq!(country.holds(mine), None, "it has nowhere to belong to");
    assert_eq!(country.owner((11, 4)), Some(second));
}

#[test]
fn test_what_was_to_happen_in_a_settlement_does_not_go_with_it() {
    let mut country = Country::new();
    let (first, second) = (country.first, country.second);
    let [lost, kept] = [(4, 4), (12, 4)].map(|seat| country.settle(first, seat, 100));
    let mut gate = country.gate();
    let incidents = gate.nation_mut(first).unwrap().incidents_mut();
    for id in [lost, kept] {
        incidents.clock((7, first), &named("riot"), Subject::Settlement(id));
    }
    settlement(&mut gate, lost, second);
    let forget = |nation, id| {
        let incidents = country.world.nations().get(nation).unwrap().incidents();
        incidents.clone().forget(Subject::Settlement(id))
    };
    assert!(!forget(first, lost) && !forget(second, lost));
    assert!(forget(first, kept), "nothing changed for the other");
}

#[test]
fn test_what_is_handed_to_its_own_nation_does_not_move() {
    let mut country = Country::new();
    let first = country.first;
    let seat = country.settle(first, (4, 4), 900);
    let camp = country.build(CAMP, first, Seat::Alone, (12, 4));
    country.changes = TurnChanges::new();

    settlement(&mut country.gate(), seat, first);
    outpost(&mut country.gate(), camp, first);
    assert!(country.changes.is_empty());
}

//! What a mayor's traits do to the town they run, played through a session: a `Town` of the first nation's,
//! whose mayor has the effects it is given.

use std::collections::BTreeMap;

use super::{
    mayors::MayorRules,
    names::{Culture, LeaderNames},
    rules::PeopleRules,
    traits::{Trait, TraitKind},
};
use crate::{
    game::{
        ai::NationView,
        commands::GameCommand,
        journal::TurnChanges,
        projection::SettlementHoldings,
        session::GameSession,
        state::{World, WorldMut},
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate},
        districts::{District, DistrictRules, DistrictSite, DistrictTerms},
        economy::{self, NationForecast},
        effects::{Effects, Modifier, Project, Stat},
        fog::TileVisibility,
        ids::{BuildingId, NationId, SettlementId, SimulationID},
        nations::Nation,
        resources::{
            Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit, ResourceQuantity,
        },
        settlements::{Settlement, SettlementLevel, SettlementLevels},
    },
};

const SEED: u64 = 20_261_226;
const TOWN: (i16, i16) = (9, 9);

fn at((col, row): (i16, i16)) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn named(name: &str) -> SimulationID {
    SimulationID::new_abstract_id(name)
}

#[derive(Debug)]
struct FlatRate;

impl DistrictRules for FlatRate {
    fn terms(&self, _site: &DistrictSite) -> Result<DistrictTerms, String> {
        Ok(DistrictTerms {
            cost: [(Resource::Credits, 80)].into(),
            turns: 3,
        })
    }
}

/// A trait for each source of effects.
fn defined(sources: &[Effects]) -> Vec<Trait> {
    sources
        .iter()
        .enumerate()
        .map(|(index, effects)| Trait {
            id: named(&format!("trait {index}")),
            name: format!("Trait {index}"),
            kind: TraitKind::Ability,
            effects: effects.clone(),
            excludes: Vec::new(),
            weight: 1,
        })
        .collect()
}

fn effects<const N: usize>(moves: [(Stat, Modifier); N]) -> Effects {
    moves.into_iter().collect()
}

fn template(name: &str, deposit: Option<Resource>, levels: Vec<BuildingLevel>) -> BuildingTemplate {
    BuildingTemplate::new(named(name), name.to_string(), deposit, levels)
}

fn level<const N: usize, const M: usize>(
    maintenance: [(Resource, ResourceQuantity); N],
    production: [(Resource, ResourceQuantity); M],
) -> BuildingLevel {
    BuildingLevel {
        cost: [(Resource::Credits, 200), (Resource::Metals, 50)].into(),
        turns: 3,
        maintenance: maintenance.into(),
        production: production.into(),
        housing: 0,
        stores: Default::default(),
        outpost: None,
        sprite: String::new(),
    }
}

/// A town on open plains, with a district on each side of it, metals at `MINE` and a spring at `PUMP`.
struct Town {
    session: GameSession,
    nation: NationId,
    id: SettlementId,
}

const EAST: (i16, i16) = (10, 9);
const WEST: (i16, i16) = (8, 9);
const MINE: (i16, i16) = (9, 8);
const PUMP: (i16, i16) = (9, 10);

impl Town {
    /// Run by a mayor with a trait for each of `sources`; by nobody without any.
    fn under(sources: &[Effects]) -> Self {
        let shape = RectangularHexMapShape::new(19, 19);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            let mut tile = HexMapTile::from_properties(120);
            tile.natural_mut().set_terrain(TerrainKind::Flat);
            tiles.insert(coords, tile);
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let (credits, metals, food, water) = (
            Resource::Credits,
            Resource::Metals,
            Resource::Food,
            Resource::Water,
        );
        let power = Resource::Electricity;
        world.register_building_template(template(
            "workshop",
            None,
            vec![
                level([(metals, 2), (power, 1)], [(credits, 12)]),
                level([(metals, 4), (power, 2)], [(credits, 22)]),
            ],
        ));
        world.register_building_template(template(
            "plant",
            None,
            vec![level([(credits, 5)], [(power, 6)])],
        ));
        world.register_building_template(template(
            "mine",
            Some(metals),
            vec![level([], [(metals, 5)])],
        ));
        world.register_building_template(template(
            "pump",
            Some(water),
            vec![level([], [(water, 4)])],
        ));
        for (resource, stock, recharge, tile) in [(metals, 300, 0, MINE), (water, 0, 5, PUMP)] {
            let mut held = ResourceDataStorage::new();
            held.replenish(resource, stock);
            if recharge > 0 {
                held.set_income(resource, recharge);
            }
            world.place_deposit(ResourceDeposit::new(named("deposit"), at(tile), held, 600));
        }
        world.set_district_rules(Box::new(FlatRate));
        world.set_settlement_levels(SettlementLevels::new(vec![
            SettlementLevel {
                housing: 9_000,
                power_demand: 2,
                supply: Some(5),
                ..SettlementLevel::default()
            },
            SettlementLevel {
                people: 100,
                cost: [(credits, 500)].into(),
                turns: 4,
                housing: 20_000,
                power_demand: 4,
                supply: Some(5),
                ..SettlementLevel::default()
            },
        ]));
        world.set_people_rules(PeopleRules {
            per_food: 1_000,
            per_water: 2_000,
            per_credit: 400,
            per_research: 1_000,
            growth: 4,
            leaving: 5,
            fewest: 10,
            district_housing: 500,
            founders: 1_000,
        });
        if !sources.is_empty() {
            for defined in defined(sources) {
                world.register_trait(defined);
            }
            let rules = MayorRules {
                traits: vec![vec![TraitKind::Ability]; sources.len()],
            };
            world.set_mayor_rules(rules, SEED);
            let culture = Culture {
                id: named("settlers"),
                places: vec!["Landfall".to_string()],
                leaders: LeaderNames {
                    women: vec!["Ada".to_string()],
                    men: vec!["Ada".to_string()],
                    last: vec!["Reyes".to_string()],
                },
            };
            world.set_cultures([culture], SEED);
        }

        let mut nation = Nation::new(named("first"), "First".to_string());
        nation.set_culture(Some(named("settlers")));
        for resource in [credits, metals, food, water] {
            nation.resources_mut().replenish(resource, 5_000);
        }
        let nation = world.register_nation(nation);
        // before the session starts, for it to see around the town from the first turn
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let id = gate.insert_settlement(Settlement::found("Town".to_string(), nation, at(TOWN)));
        gate.set_population(id, 5_000);
        for coords in shape.coords() {
            if shape.distance(coords, at(TOWN)) <= 1 {
                let tile = gate.tile_mut(coords).unwrap().artificial_mut();
                tile.set_owner(Some(nation));
            }
        }
        for tile in [EAST, WEST] {
            let tile = gate.tile_mut(at(tile)).unwrap().artificial_mut();
            tile.set_district(Some(District::laid_out(id)));
        }
        let session = GameSession::new(world, SEED, nation);
        Self {
            session,
            nation,
            id,
        }
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    /// Have a building of it work already, at its first level.
    fn built(&mut self, name: &str, tile: (i16, i16)) -> BuildingId {
        let (owner, settlement) = (self.nation, self.id);
        self.session.write(|world: &mut WorldMut<'_>| {
            let id =
                world.insert_building(Building::order(named(name), owner, settlement, at(tile), 1));
            world.building_mut(id).unwrap().advance_works();
            id
        })
    }

    fn order(&mut self, command: GameCommand) {
        self.session.submit(command).expect("a legal order");
    }

    fn end_turn(&mut self) {
        self.session.begin_turn().expect("nothing is short");
        for _ in 0..256 {
            if let TurnProgress::Done { .. } = self.session.step(StepBudget::default()) {
                return;
            }
        }
        panic!("the turn never finished");
    }

    fn held(&self) -> BTreeMap<Resource, ResourceQuantity> {
        let resources = self.world().nations().get(self.nation).unwrap().resources();
        [
            Resource::Credits,
            Resource::Metals,
            Resource::Food,
            Resource::Water,
        ]
        .map(|resource| (resource, resources.quantity_of(resource)))
        .into()
    }

    fn forecast(&self) -> NationForecast {
        economy::forecast(self.world(), self.nation)
    }

    /// What its player is shown of it.
    fn holdings(&self) -> SettlementHoldings {
        let settlements = self.session.snapshot(self.nation).meta.settlements;
        settlements[0].holdings.clone().expect("its own")
    }
}

/// Every figure there is, moved one way or another.
fn everything() -> Effects {
    effects([
        (Stat::Production(Resource::Credits), Modifier::percent(10)),
        (Stat::Production(Resource::Metals), Modifier::percent(20)),
        (Stat::Production(Resource::Electricity), Modifier::units(1)),
        (Stat::Maintenance(Resource::Credits), Modifier::percent(-20)),
        (Stat::Cost(Project::Building), Modifier::percent(-10)),
        (Stat::Cost(Project::District), Modifier::percent(-25)),
        (Stat::Cost(Project::Level), Modifier::percent(10)),
        (Stat::Turns(Project::Building), Modifier::units(-1)),
        (Stat::Turns(Project::District), Modifier::units(1)),
        (Stat::Turns(Project::Level), Modifier::units(-1)),
        (Stat::Taxes, Modifier::percent(10)),
        (Stat::Meals(Resource::Food), Modifier::percent(-10)),
        (Stat::Growth, Modifier::units(1)),
        (Stat::Housing, Modifier::percent(15)),
        (Stat::Electricity, Modifier::units(-1)),
        (Stat::Supply, Modifier::units(2)),
        (Stat::Sight, Modifier::units(1)),
    ])
}

#[test]
fn test_a_town_nobody_runs_goes_by_what_the_scenario_defines() {
    let town = Town::under(&[]);
    assert!(town.world().mayor_of(town.id).is_none());
    assert_eq!(town.world().effects_on(town.id), Effects::default());
    let holdings = town.holdings();
    assert_eq!(holdings.mayor, None);
    assert_eq!(holdings.level.rules.housing, 9_000);
    assert_eq!(holdings.building_figures["workshop"][0].turns, 3);
}

#[test]
fn test_what_its_player_is_shown_is_what_its_orders_cost_and_take() {
    let mut town = Town::under(&[everything()]);
    let holdings = town.holdings();
    assert_eq!(holdings.mayor.as_ref().unwrap().name, "Ada Reyes");
    let figures = holdings.building_figures["workshop"].clone();
    assert_eq!(
        (figures[0].cost.clone(), figures[0].turns),
        ([(Resource::Credits, 180), (Resource::Metals, 45)].into(), 2)
    );
    let (_, next) = town.world().next_settlement_level(town.id).unwrap();
    assert_eq!((next.cost[&Resource::Credits], next.turns), (550, 3));
    assert_eq!((next.housing, next.power_demand), (23_000, 3));
    assert_eq!(holdings.next_level.unwrap().rules, next);
    let district = town.world().district_terms(town.id).unwrap();
    assert_eq!((district.cost[&Resource::Credits], district.turns), (60, 4));

    let spent = |town: &mut Town, command| {
        let before = town.held();
        town.order(command);
        let after = town.held();
        [Resource::Credits, Resource::Metals].map(|held| before[&held] - after[&held])
    };
    let workshop = GameCommand::ConstructBuilding {
        template: named("workshop"),
        tile: at(EAST),
    };
    assert_eq!(spent(&mut town, workshop), [180, 45]);
    let (id, building) = town.world().buildings().iter().next().unwrap();
    assert_eq!(building.works().unwrap().turns_total(), 2);
    town.session.write(|world| {
        let building = world.building_mut(id).unwrap();
        while building.works().is_some() {
            building.advance_works();
        }
    });
    let upgrade = GameCommand::UpgradeBuilding { building: id };
    assert_eq!(spent(&mut town, upgrade), [180, 45]);
    let district = GameCommand::LayOutDistrict {
        settlement: town.id,
        tile: at(MINE),
    };
    assert_eq!(spent(&mut town, district), [60, 0]);
    let raised = GameCommand::UpgradeSettlement {
        settlement: town.id,
    };
    assert_eq!(spent(&mut town, raised), [550, 0]);
    let works = town.world().settlements().get(town.id).unwrap().works();
    assert_eq!(works.unwrap().turns_total(), 3);
}

#[test]
fn test_every_turn_is_what_was_forecast_and_nothing_is_lost_to_rounding() {
    let mut town = Town::under(&[everything()]);
    town.built("workshop", EAST);
    town.built("plant", WEST);
    town.built("mine", MINE);
    town.built("pump", PUMP);
    let grid = town.forecast().grid;
    assert_eq!(
        (grid.supply, grid.settlements),
        (7, 1),
        "a unit more, a unit less"
    );

    let start = town.held();
    let mut taxes = 0;
    for turn in 0..20 {
        let forecast = town.forecast();
        taxes += forecast.people[0].taxes;
        let expected: BTreeMap<Resource, ResourceQuantity> = town
            .held()
            .into_iter()
            .map(|(resource, held)| {
                let stock = forecast.stocks[&resource];
                (resource, held + stock.gained - stock.spent)
            })
            .collect();
        assert_eq!(forecast.grid, grid, "electricity is the same every turn");
        town.end_turn();
        assert_eq!(town.held(), expected, "turn {turn}");
    }
    let made = |resource| i64::from(town.held()[&resource]) - i64::from(start[&resource]);
    // 13.2 credits less 4 a turn, the taxes aside; 6 metals less 2
    assert_eq!(made(Resource::Credits) - i64::from(taxes), 264 - 80);
    assert_eq!(made(Resource::Metals), 20 * (6 - 2));
}

#[test]
fn test_a_mine_run_better_empties_its_deposit_sooner_and_a_spring_gives_no_more_than_it_has() {
    let mut town = Town::under(&[effects([
        (Stat::Production(Resource::Metals), Modifier::percent(50)),
        (Stat::Production(Resource::Water), Modifier::percent(50)),
    ])]);
    town.built("mine", MINE);
    town.built("pump", PUMP);
    let deposit_left = |town: &Town| {
        let deposits = town.world().deposits();
        let (_, metals) = deposits.iter().next().unwrap();
        (metals.amount(), metals.turns_left())
    };
    let water = |town: &Town| town.forecast().stocks[&Resource::Water].gained;
    assert_eq!(water(&town), 5, "of the 6 it could pump");
    let mut lasts = Vec::new();
    for _ in 0..10 {
        town.end_turn();
        lasts.push(deposit_left(&town).1.unwrap());
    }
    assert_eq!(deposit_left(&town).0, 300 - 75, "7 and a half a turn");
    assert_eq!(
        lasts,
        [39, 38, 37, 36, 35, 34, 33, 32, 31, 30],
        "a turn less every turn"
    );
}

#[test]
fn test_what_several_traits_do_adds_up() {
    let taxes = |percent| effects([(Stat::Taxes, Modifier::percent(percent))]);
    let town = Town::under(&[taxes(10), taxes(-4), taxes(20)]);
    let mayor = town.world().mayor_of(town.id).unwrap();
    assert_eq!(mayor.traits().len(), 3, "each of them once");
    assert_eq!(town.world().effects_on(town.id), taxes(26));
}

#[test]
fn test_a_town_supplies_and_sees_as_far_as_its_mayor_has_it() {
    let reach = |town: Town| {
        let view = NationView::new(town.world(), town.nation);
        let east = |away: i16| at((TOWN.0 + away, TOWN.1));
        let seen = |away| view.visibility(east(away)) == TileVisibility::Visible;
        let supplied = |away| town.world().supplies(town.nation, east(away));
        let furthest = |is: &dyn Fn(i16) -> bool| (0..9).take_while(|&away| is(away)).last();
        (furthest(&seen).unwrap(), furthest(&supplied).unwrap())
    };
    assert_eq!(reach(Town::under(&[])), (2, 5));
    assert_eq!(reach(Town::under(&[everything()])), (3, 7));
}

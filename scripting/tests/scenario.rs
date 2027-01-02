//! A scenario script: the templates it defines, and the nation it answers for each slot.

mod common;

use asterra_core::game::{
    rng::{GameRng, RngPurpose},
    state::World,
};
use asterra_core::hex_map::{
    HexMap, HexMapStorage,
    coordinates::{CubeCoords, OffsetCoords},
    shape::RectangularHexMapShape,
    terrain::TerrainKind,
    tile::HexMapTile,
};
use asterra_core::simulation::{
    buildings::BuildingTemplate,
    combat::{Armor, ByOdds, CombatRules, Cover, Shortage},
    conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
    districts::{DistrictRules, DistrictSite, DistrictTerms},
    economy::ConstructionCosts,
    effects::{Effects, Modifier, Project, Stat},
    ids::{EntityIndex, NationId, SettlementId, SimulationID, WithSimulationID},
    outposts::{OutpostLevel, OutpostRules},
    people::{
        rules::PeopleRules,
        traits::{Trait, TraitKind},
    },
    research::{Research, Technology, Unlock},
    resources::{Resource, ResourceDataStore, ResourceQuantity},
    roads::planning::RoadRules,
    settlements::{SettlementLevels, SettlementStage},
    strength::Recovery,
};
use asterra_scripting::{
    ScriptEngine, ScriptError, ScriptKind, ScriptLimits, ScriptSource, StartingUnit,
};

use common::{DEFAULT_SCENARIO, default_scenario, with_modules};

const SCRIPT_NAME: &str = "under_test";

/// Hooks that answer something valid, for scripts that test anything but them.
const HOOKS: &str = r#"
    fn nation(slot) { #{ definition: `nation_${slot}`, name: `Nation ${slot}` } }
    fn starting_units(slot, view, rng) { [] }
"#;

fn scenario(source: &str) -> ScriptSource {
    ScriptSource::new(SCRIPT_NAME, ScriptKind::Scenario, source)
}

fn load(source: &str) -> Result<ScriptEngine, ScriptError> {
    ScriptEngine::load(&[scenario(source)])
}

/// The units a slot starts with, its capital the `*` of a planet drawn with a character a tile: `~` water,
/// `^` mountains, `n` hills and any other flat.
fn starting_units(
    engine: &ScriptEngine,
    slot: usize,
    rows: &[&str],
    seed: u64,
) -> Result<Vec<StartingUnit>, ScriptError> {
    let shape = RectangularHexMapShape::new(rows[0].len() as i16, rows.len() as i16);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let drawn = rows.concat();
    let kinds = drawn.chars().map(|drawn| match drawn {
        '~' => TerrainKind::ShallowWater,
        '^' => TerrainKind::Mountains,
        'n' => TerrainKind::Hills,
        _ => TerrainKind::Flat,
    });
    world.paint_terrain(&kinds.collect::<Vec<_>>());
    let capital = drawn.find('*').expect("a capital") as u32;
    let capital = shape.coords_at(capital).unwrap();
    let rng = GameRng::new(seed, RngPurpose::StartingUnits(NationId::from_index(slot)));
    let scenario = engine.scenario().expect("a scenario was given");
    scenario.starting_units(slot, &world, capital, rng)
}

/// The message of a runtime error, for asserting on what it says.
fn failure<T>(result: Result<T, ScriptError>) -> String {
    match result {
        Err(ScriptError::Runtime { script, message }) => {
            assert_eq!(script, SCRIPT_NAME);
            message
        }
        Err(other) => panic!("expected a runtime error, got {other:?}"),
        Ok(_) => panic!("expected a runtime error, it went through"),
    }
}

#[test]
fn test_the_default_scenario_defines_the_divisions_and_the_buildings() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()]))
        .expect("the default scenario loads");
    let scenario = engine.scenario().expect("a scenario was given");

    let units: Vec<String> = scenario
        .unit_templates()
        .map(|template| {
            format!(
                "{} {} {} {} {:?} {}/{}{}{}",
                template.r#type(),
                template.movement(),
                template.sight(),
                template.companies(),
                template.recovery(),
                template.attack(),
                template.defence(),
                if template.is_armored() {
                    " armored"
                } else {
                    ""
                },
                if template.climbs() { " climbs" } else { "" }
            )
        })
        .collect();
    assert_eq!(
        units,
        [
            "infantry_division 2 2 8 UpTo(3) 2/2",
            "mountaineer_division 2 3 6 UpTo(2) 3/2 climbs",
            "recon_division 5 4 4 UpTo(2) 2/3",
            "motorized_division 4 3 5 UpTo(2) 4/3",
            "light_tank_division 3 2 5 UpTo(2) 5/3 armored",
            "heavy_tank_division 2 2 5 UpTo(2) 6/4 armored",
            // the raiders', which nobody raises
            "bandit_band 3 2 4 UpTo(2) 2/1",
            "bandit_gun_trucks 5 3 4 UpTo(2) 3/2",
            "alien_swarm 3 2 6 UpTo(3) 2/1 climbs",
            "alien_brute 2 2 5 UpTo(2) 5/3 armored",
        ]
    );
    // what each takes every turn, and what raising one asks
    let bill = |bill: &ConstructionCosts| bill.clone().into_iter().collect::<Vec<_>>();
    let paid: Vec<_> = scenario
        .unit_templates()
        .filter_map(|template| {
            // none for the raiders'
            let raised = template.recruitment()?;
            Some((
                bill(template.upkeep()),
                bill(&raised.cost),
                raised.people,
                raised.turns,
            ))
        })
        .collect();
    let (arms, vehicles) = (Resource::SmallArms, Resource::Vehicles);
    let credits = |amount| vec![(Resource::Credits, amount)];
    assert_eq!(
        paid,
        [
            (
                credits(1),
                vec![(Resource::Credits, 120), (arms, 3_000)],
                1_000,
                5
            ),
            (
                credits(2),
                vec![(Resource::Credits, 180), (arms, 2_250)],
                750,
                6
            ),
            (
                credits(1),
                vec![(Resource::Credits, 120), (arms, 1_200), (vehicles, 8)],
                400,
                4
            ),
            (
                credits(2),
                vec![(Resource::Credits, 165), (arms, 2_400), (vehicles, 15)],
                800,
                6
            ),
            (
                credits(3),
                vec![(Resource::Credits, 200), (arms, 1_800), (vehicles, 30)],
                600,
                7
            ),
            (
                credits(4),
                vec![(Resource::Credits, 300), (arms, 1_500), (vehicles, 40)],
                500,
                8
            ),
        ]
    );
    // the raiders' are nobody's to raise
    let raisable = || {
        let templates = scenario.unit_templates();
        templates.filter(|template| template.recruitment().is_some())
    };
    // a company is replaced for a whole share of all that
    for template in raisable() {
        let companies = u32::from(template.companies());
        let raised = template.recruitment().unwrap();
        for amount in raised.cost.values().copied().chain([raised.people]) {
            assert_eq!(amount % companies, 0, "{}", template.r#type());
        }
    }
    // small arms go by the people who carry them, three each
    for template in raisable() {
        let raised = template.recruitment().unwrap();
        let taken = raised.cost[&arms];
        assert_eq!(taken, 3 * raised.people, "{}", template.r#type());
    }
    // disbanded, each gives back half of its equipment, and nothing else
    for template in raisable() {
        let mut equipment = template.recruitment().unwrap().cost.clone();
        equipment.retain(|resource, amount| {
            *amount /= 2;
            *resource == arms || *resource == vehicles
        });
        assert_eq!(*template.returned(), equipment, "{}", template.r#type());
    }
    let recruits =
        SettlementStage::LEVELS.map(|stage| scenario.settlement_levels().of(stage).recruits_above);
    assert_eq!(recruits, [None, Some(1_000), Some(1_000), Some(1_000)]);
    let mut buildings: Vec<BuildingTemplate> = scenario.building_templates().collect();
    let lairs = buildings.split_off(buildings.len() - 2);
    let lairs: Vec<&str> = lairs.iter().map(BuildingTemplate::r#type).collect();
    assert_eq!(lairs, ["bandit_camp", "alien_nest"], "the raiders'");
    let [
        mine,
        water_pump,
        solar_plant,
        oil_well,
        oil_plant,
        uranium_mine,
        fission_reactor,
        workshop,
        recycling_plant,
        research_lab,
        farm,
        habitat,
        outposts @ ..,
        oil_silo,
        small_arms_factory,
        vehicle_factory,
    ] = buildings.as_slice()
    else {
        panic!("twelve buildings, the outposts and what goes with them, got {buildings:?}");
    };

    let points = research_lab.levels().iter();
    let points: Vec<_> = points
        .map(|level| level.production[&Resource::Research])
        .collect();
    assert_eq!(points, [5, 10, 16]);

    assert_eq!(mine.r#type(), "mine");
    assert_eq!(mine.deposit(), Some(Resource::Metals), "it extracts");
    assert_eq!(mine.max_level(), 3);
    let first = mine.first_level();
    assert_eq!(
        first.cost,
        [(Resource::Credits, 200), (Resource::Metals, 100)].into()
    );
    assert_eq!(first.production, [(Resource::Metals, 7)].into());
    // every level of an extractor produces what it extracts
    assert!(mine.levels().iter().all(|level| {
        level
            .production
            .get(&Resource::Metals)
            .is_some_and(|&n| n > 0)
    }));

    assert_eq!(water_pump.r#type(), "water_pump");
    assert_eq!(water_pump.deposit(), Some(Resource::Water), "it extracts");
    assert_eq!(water_pump.max_level(), 3);
    assert!(water_pump.levels().iter().all(|level| {
        level
            .production
            .get(&Resource::Water)
            .is_some_and(|&n| n > 0)
    }));

    // each level of an extractor draws electricity, and each level of a plant makes some
    for extractor in [mine, water_pump] {
        let draws: Vec<ResourceQuantity> = extractor
            .levels()
            .iter()
            .map(|level| level.power_demand())
            .collect();
        assert_eq!(draws, [1, 2, 3], "{}", extractor.r#type());
    }
    let makes: Vec<ResourceQuantity> = solar_plant
        .levels()
        .iter()
        .map(|level| level.power_supply())
        .collect();
    assert_eq!(makes, [3, 5, 8]);
    let levels = scenario.settlement_levels();
    let figures = SettlementStage::LEVELS.map(|stage| {
        let level = levels.of(stage);
        let price = |resource| level.cost.get(&resource).copied().unwrap_or(0);
        (
            (
                level.people,
                price(Resource::Credits),
                price(Resource::Metals),
                level.turns,
            ),
            (
                level.housing,
                (
                    level.districts.from,
                    level.districts.to,
                    level.districts.per,
                ),
                level.power_demand,
                level.supply,
            ),
        )
    });
    assert_eq!(
        figures,
        [
            ((0, 0, 0, 1), (1_500, (1, 2, 500), 1, Some(5))),
            ((1_000, 300, 150, 4), (3_000, (4, 6, 1_500), 2, Some(5))),
            ((5_000, 800, 400, 6), (8_000, (7, 10, 4_000), 4, Some(5))),
            (
                (20_000, 2_000, 1_000, 10),
                (20_000, (11, 18, 4_000), 8, Some(5))
            ),
        ]
    );
    let rules = scenario.people_rules();
    assert_eq!(
        rules,
        PeopleRules {
            per_food: 1_000,
            per_water: 2_000,
            per_credit: 400,
            per_research: 1_000,
            growth: 4,
            leaving: 5,
            fewest: 10,
            district_housing: 500,
            founders: 100,
        }
    );
    assert_eq!(
        scenario.road_rules(),
        Some(RoadRules {
            cost: [(Resource::Credits, 20), (Resource::Metals, 10)].into(),
            rough: 2,
            tiles_per_turn: 1,
        })
    );
    // raising a settlement always lets one more district in, whatever people have come before, and its
    // people let in all that its level takes before there are enough of them for the next one
    for stage in SettlementStage::LEVELS {
        let level = levels.of(stage);
        if let Some((next, terms)) = levels.after(stage) {
            assert_eq!(level.districts_with(terms.people), level.districts.to);
            assert!(
                terms.districts_with(terms.people) > level.districts.to,
                "{next:?}"
            );
        }
    }
    // up to all the ground there is, both rings of it
    assert_eq!(levels.of(SettlementStage::City).districts.to, 6 + 12);

    // each level holds the people the next one takes, but for a city, which takes habitats
    for stage in SettlementStage::LEVELS {
        let level = levels.of(stage);
        let holds = level.housing + rules.district_housing * u32::from(level.districts.to);
        if let Some((next, terms)) = levels.after(stage) {
            assert!(
                holds >= terms.people || next == SettlementStage::City,
                "{next:?}"
            );
        }
    }

    // what each outpost does, by level, and the electricity it draws
    let figures: Vec<(&str, Vec<(OutpostLevel, ResourceQuantity)>)> = outposts
        .iter()
        .map(|outpost| {
            let levels = outpost.levels().iter().map(|level| {
                (
                    level.outpost.expect("it is an outpost"),
                    level.power_demand(),
                )
            });
            (outpost.r#type(), levels.collect())
        })
        .collect();
    let watching = OutpostLevel::default();
    let carrying = |supply| OutpostLevel {
        supply: Some(supply),
        ..watching
    };
    assert_eq!(
        figures,
        [
            (
                "extraction_node",
                vec![(
                    OutpostLevel {
                        opens: true,
                        ..watching
                    },
                    1
                )]
            ),
            (
                "logistics_node",
                vec![(carrying(5), 0), (carrying(8), 1), (carrying(10), 2)]
            ),
            (
                "observation_post",
                vec![(
                    OutpostLevel {
                        sight: 5,
                        ..watching
                    },
                    0
                )]
            ),
            (
                "fort",
                vec![(
                    OutpostLevel {
                        sight: 3,
                        stops_rivals: true,
                        shelters: 2,
                        ..watching
                    },
                    0
                )]
            ),
        ]
    );

    // there is only so much room for oil, and a silo next to a logistics node makes some more
    assert_eq!(
        scenario.storage(),
        [(Resource::Oil, 100), (arms, 3_000), (vehicles, 30)].into()
    );
    assert_eq!(
        (oil_silo.r#type(), oil_silo.stands_beside()),
        (
            "oil_silo",
            Some(&SimulationID::new_abstract_id("logistics_node"))
        )
    );
    let figures = oil_silo.levels().iter().map(|level| {
        let paid = |bill: &ConstructionCosts| bill.clone().into_iter().collect::<Vec<_>>();
        (
            paid(&level.cost),
            level.turns,
            paid(&level.maintenance),
            paid(&level.stores),
        )
    });
    let (credits, metals, oil) = (Resource::Credits, Resource::Metals, Resource::Oil);
    assert_eq!(
        figures.collect::<Vec<_>>(),
        [
            (
                vec![(credits, 200), (metals, 100)],
                3,
                vec![(credits, 2)],
                vec![(oil, 150)]
            ),
            (
                vec![(credits, 300), (metals, 150)],
                3,
                vec![(credits, 3)],
                vec![(oil, 300)]
            ),
            (
                vec![(credits, 450), (metals, 250)],
                4,
                vec![(credits, 4)],
                vec![(oil, 500)]
            ),
        ]
    );

    // and by a fort, the factories turn metals into equipment, and keep some more of it: what one makes,
    // of how many metals, and how much more there is room for
    for (factory, id, made, levels) in [
        (
            small_arms_factory,
            "small_arms_factory",
            arms,
            [(300, 3, 3_000), (525, 5, 6_000), (750, 7, 9_000)],
        ),
        (
            vehicle_factory,
            "vehicle_factory",
            vehicles,
            [(1, 5, 30), (2, 9, 60), (3, 13, 90)],
        ),
    ] {
        assert_eq!(factory.r#type(), id);
        let fort = SimulationID::new_abstract_id("fort");
        assert_eq!(factory.stands_beside(), Some(&fort));
        let figures: Vec<_> = factory
            .levels()
            .iter()
            .map(|level| {
                assert!(level.power_demand() > 0 && level.maintenance.contains_key(&credits));
                let made = [&level.production, &level.stores].map(|goods| goods[&made]);
                (made[0], level.maintenance[&metals], made[1])
            })
            .collect();
        assert_eq!(figures, levels);
    }

    assert_eq!(solar_plant.deposit(), None, "it extracts nothing");
    assert_eq!(solar_plant.max_level(), 3);

    // what else comes out of the ground, for the plants that burn it
    for (extractor, id, resource) in [
        (oil_well, "oil_well", Resource::Oil),
        (uranium_mine, "uranium_mine", Resource::Uranium),
    ] {
        assert_eq!(extractor.r#type(), id);
        assert_eq!(extractor.deposit(), Some(resource), "it extracts");
        assert!(extractor.levels().iter().all(|level| {
            level.production.get(&resource).is_some_and(|&n| n > 0) && level.power_demand() > 0
        }));
    }
    for (plant, id, fuel) in [
        (oil_plant, "oil_plant", Resource::Oil),
        (fission_reactor, "fission_reactor", Resource::Uranium),
    ] {
        assert_eq!(plant.r#type(), id);
        assert_eq!(plant.deposit(), None, "it extracts nothing");
        assert!(plant.levels().iter().all(|level| {
            level.maintenance.get(&fuel).is_some_and(|&n| n > 0) && level.power_supply() > 0
        }));
    }
    // and what turns electricity into something else
    for (industry, id, made) in [
        (workshop, "workshop", Resource::Credits),
        (recycling_plant, "recycling_plant", Resource::Metals),
        (farm, "farm", Resource::Food),
    ] {
        assert_eq!(industry.r#type(), id);
        assert_eq!(industry.deposit(), None, "it extracts nothing");
        assert!(industry.levels().iter().all(|level| {
            level.production.get(&made).is_some_and(|&n| n > 0) && level.power_demand() > 0
        }));
    }

    // a farm feeds, for some water; a habitat houses, and nothing else does
    let figures = |template: &BuildingTemplate, resource| -> Vec<(ResourceQuantity, u32)> {
        let levels = template.levels().iter();
        levels
            .map(|level| {
                let made = level.production.get(&resource).copied().unwrap_or(0);
                (made, level.housing)
            })
            .collect()
    };
    assert_eq!(figures(farm, Resource::Food), [(6, 0), (11, 0), (17, 0)]);
    assert!(
        farm.levels()
            .iter()
            .all(|level| level.maintenance.contains_key(&Resource::Water))
    );
    assert_eq!(habitat.r#type(), "habitat");
    assert_eq!(habitat.deposit(), None);
    assert_eq!(
        figures(habitat, Resource::Food),
        [(0, 2_000), (0, 5_000), (0, 10_000)]
    );
    assert!(
        habitat
            .levels()
            .iter()
            .all(|level| level.production.is_empty() && level.power_demand() > 0)
    );
    assert!(
        buildings[..11]
            .iter()
            .flat_map(|template| template.levels())
            .all(|level| level.housing == 0)
    );

    for template in &buildings {
        if !template.is_outpost() {
            assert_eq!(template.max_level(), 3, "{}", template.r#type());
        }
        let sprites: Vec<&str> = template
            .levels()
            .iter()
            .map(|level| level.sprite.as_str())
            .collect();
        let expected: Vec<String> = (1..=template.max_level())
            .map(|n| match template.r#type() {
                // TODO: until it has its own art
                "research_lab" => format!("workshop_{n}"),
                own => format!("{own}_{n}"),
            })
            .collect();
        assert_eq!(sprites, expected, "the client's naming, by default");
        assert!(template.levels().iter().all(|level| level.turns >= 1));
    }
}

#[test]
fn test_the_default_scenario_has_all_but_the_basics_learned() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("loads");
    let scenario = engine.scenario().unwrap();
    let technologies = scenario.technologies();
    let named = SimulationID::new_abstract_id;
    // what raiders have is theirs alone, and nothing to learn
    let (raiders, _) = scenario.raiders().unwrap();
    let sides = || raiders.sides.values();

    // every second and third level of what is built, by one technology each, and of the first ones the lab's alone
    let mut free = Vec::new();
    let mut levels = 0;
    let built = scenario
        .building_templates()
        .filter(|template| sides().all(|side| side.lair != *template.id()));
    for template in built {
        for level in 1..=template.max_level() {
            let unlock = Unlock::Building {
                template: template.id().clone(),
                level,
            };
            match technologies.unlocking(&unlock) {
                Some(_) => levels += 1,
                None => free.push((template.r#type().to_string(), level)),
            }
        }
    }
    assert!(free.iter().all(|&(_, level)| level == 1), "{free:?}");
    assert!(!free.contains(&("research_lab".to_string(), 1)));
    let raised = scenario
        .unit_templates()
        .filter(|template| sides().all(|side| !side.units.contains_key(template.id())));
    let units = raised.filter(|template| {
        let template = template.id().clone();
        technologies.unlocking(&Unlock::Unit { template }).is_none()
    });
    let units: Vec<String> = units.map(|it| it.r#type().to_string()).collect();
    assert_eq!(units, ["infantry_division", "recon_division"]);

    // each does a single thing, and nothing is unlocked that there is none of
    let unlocks: Vec<&Unlock> = technologies.iter().flat_map(|it| &it.unlocks).collect();
    assert_eq!(unlocks.len(), levels + 4);
    for technology in technologies.iter() {
        let brought = technology.unlocks.len() + technology.effects.iter().count();
        assert_eq!(brought, 1, "{}", technology.name);
    }

    // a nation of a few hundred people learns to build a lab in a dozen turns
    let lab = technologies.get(&named("scientific_method")).unwrap();
    assert_eq!((lab.tier, lab.cost), (1, 10));
    let points = scenario.people_rules().research(800);
    assert_eq!(points.hundredths(), 80);
    // the furthest there is takes close to half of the others, and all of them take a while
    let nobody = Research::default();
    let last = technologies.route_to(&nobody, &named("total_mobilization"));
    assert_eq!(last.last(), Some(&named("total_mobilization")));
    assert_eq!(last.len(), 20);
    let costs: u32 = technologies.iter().map(|technology| technology.cost).sum();
    assert_eq!((technologies.iter().count(), costs), (46, 11_240));
}

#[test]
fn test_the_default_scenario_opens_a_market() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("loads");
    let rules = engine.scenario().unwrap().market_rules().expect("a market");
    let goods: Vec<_> = rules
        .goods
        .iter()
        .map(|(&resource, good)| (resource, good.lot, good.buy, good.sell))
        .collect();
    assert_eq!(
        goods,
        [
            (Resource::Metals, 10, 52, 28),
            (Resource::Oil, 5, 40, 10),
            (Resource::Uranium, 1, 40, 10),
            (Resource::SmallArms, 100, 25, 3),
            (Resource::Vehicles, 1, 110, 15),
        ]
    );
    let rates = [rules.step, rules.lowest, rules.highest].map(|rate| rate.thousandths());
    assert_eq!(rates, [20, 200, 3000]);
    assert_eq!(rules.recovery, 5);

    let without = load(HOOKS).expect("a scenario may do without");
    assert_eq!(without.scenario().unwrap().market_rules(), None);
}

/// The art a scripted sprite key is drawn with: `client/raw-assets/entities/buildings*/{key}.png`,
/// whatever AssetPack tags the folder carries.
fn building_art() -> std::collections::BTreeSet<String> {
    let entities =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../client/raw-assets/entities");
    let folder = std::fs::read_dir(&entities)
        .expect("the client's raw assets")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("buildings"))
        })
        .expect("a buildings folder in the client's raw assets");
    std::fs::read_dir(folder)
        .expect("the buildings folder")
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".png").map(str::to_string))
        .collect()
}

#[test]
fn test_every_sprite_the_default_scenario_names_has_its_art() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()]))
        .expect("the default scenario loads");
    let art = building_art();
    for template in engine.scenario().unwrap().building_templates() {
        for (index, level) in template.levels().iter().enumerate() {
            assert!(
                art.contains(&level.sprite),
                "level {} of `{}` is drawn as `{}`, which client/raw-assets/entities/buildings*/ has no \
                 PNG for",
                index + 1,
                template.id(),
                level.sprite
            );
        }
    }
}

#[test]
fn test_a_building_level_names_its_sprite_or_takes_its_types() {
    let engine = load(&format!(
        r#"
        scenario.define_building_template(#{{
            id: "deep_mine",
            type: "mine",
            levels: [#{{ turns: 1 }}, #{{ turns: 2 }}, #{{ turns: 3, sprite: "mine_2" }}]
        }});
        {HOOKS}
        "#
    ))
    .expect("loads");
    let template = engine
        .scenario()
        .unwrap()
        .building_templates()
        .next()
        .unwrap();
    let sprites: Vec<&str> = template
        .levels()
        .iter()
        .map(|level| level.sprite.as_str())
        .collect();
    // by the type, not the ID: the art is the type's; and a level may reuse another's
    assert_eq!(sprites, ["mine_1", "mine_2", "mine_2"]);
    let turns: Vec<u16> = template.levels().iter().map(|level| level.turns).collect();
    assert_eq!(turns, [1, 2, 3]);
    assert!(
        template.levels().iter().all(|level| level.cost.is_empty()),
        "none, left out"
    );
}

#[test]
fn test_the_default_scenario_answers_for_every_slot() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()]))
        .expect("the default scenario loads");
    let scenario = engine.scenario().expect("a scenario was given");

    let setup = scenario.nation(2).expect("slot 2");
    assert_eq!(setup.nation.name(), "Nation 3");
    assert_eq!(
        setup.nation.definition(),
        &SimulationID::new_abstract_id("nation_2")
    );
    assert_eq!((setup.capital, setup.population), (None, 800));
    assert_eq!(
        setup.nation.culture(),
        Some(&SimulationID::new_abstract_id("settlers"))
    );
    let resources = setup.nation.resources();
    assert_eq!(resources.quantity_of(Resource::Credits), 1000);
    assert_eq!(resources[&Resource::Food].income(), Some(4));
    assert_eq!(resources.quantity_of(Resource::SmallArms), 3_000);
    assert_eq!(setup.nation.power_supply(), 4);
    assert!(
        !resources.contains_key(&Resource::Electricity),
        "its income of electricity is no stockpile"
    );
    assert_eq!(
        resources.quantity_of(Resource::Uranium),
        0,
        "never mentioned"
    );
    let units = starting_units(&engine, 2, &["...", ".*.", "..."], 7).expect("slot 2");
    assert!(!units.is_empty());
    for (index, unit) in units.iter().enumerate() {
        let mut before = units[..index].iter();
        assert!(
            before.all(|other| other.from_capital != unit.from_capital),
            "{unit:?} has a tile of its own"
        );
    }
}

#[test]
fn test_what_a_scenario_leaves_out_takes_a_default() {
    let engine = load(
        r#"
        scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
        fn nation(slot) { #{ definition: "lone", name: "Lone", income: #{ food: 3 } } }
        fn starting_units(slot, view, rng) { [#{ unit: "scout", at: axial(0, 0) }] }
        "#,
    )
    .expect("loads");
    let scenario = engine.scenario().unwrap();

    let scout = scenario.unit_templates().next().unwrap();
    assert_eq!(scout.r#type(), "scout", "the type defaults to the ID");
    assert_eq!(
        scout.recovery(),
        Recovery::All,
        "every suppressed company recovers"
    );
    assert_eq!(
        scenario.settlement_levels(),
        SettlementLevels::default(),
        "its settlements stay footholds, without limits"
    );
    assert_eq!(
        scenario.people_rules(),
        PeopleRules::default(),
        "nothing becomes of its people"
    );
    assert_eq!(scenario.road_rules(), None, "no roads can be laid");
    let setup = scenario.nation(0).unwrap();
    assert_eq!(setup.nation.power_supply(), 0);
    assert_eq!(setup.capital, None, "it is named as the game starts");
    assert_eq!(setup.population, 0);
    // an income with no stockpile still flows, into an empty one
    assert_eq!(setup.nation.resources()[&Resource::Food].quantity(), 0);
    assert_eq!(setup.nation.resources()[&Resource::Food].income(), Some(3));
}

#[test]
fn test_a_slot_says_where_each_of_its_units_starts() {
    let engine = load(
        r#"
        scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
        scenario.define_unit_template(#{ id: "guard", movement: 1, sight: 1, companies: 5 });
        fn nation(slot) { #{ definition: "lone", name: "Lone" } }
        fn starting_units(slot, view, rng) {
            [
                #{ unit: "guard", at: axial(0, 0) },
                #{ unit: "scout", at: axial(2 - slot, -1) },
                #{ unit: "scout", at: offset(-1, 1) }
            ]
        }
        "#,
    )
    .expect("loads");
    let start = |slot| {
        let units = starting_units(&engine, slot, &["...", ".*.", "..."], 7).expect("answers");
        let named = units.into_iter().map(|unit| {
            let at = unit.from_capital;
            (unit.template.name().to_string(), at.q(), at.r())
        });
        named.collect::<Vec<_>>()
    };
    let unit = |template: &str, q, r| (template.to_string(), q, r);
    assert_eq!(
        start(0),
        [
            unit("guard", 0, 0),
            unit("scout", 2, -1),
            unit("scout", -1, 1)
        ]
    );
    assert_eq!(start(1)[1], unit("scout", 1, -1), "by slot");
}

#[test]
fn test_a_scenario_sees_the_ground_from_the_capital() {
    let engine = load(
        r#"
        scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
        fn nation(slot) { #{ definition: "lone", name: "Lone" } }
        fn starting_units(slot, view, rng) {
            let seen = [];
            for tile in view.neighbors(axial(slot * 5, 0)) {
                seen.push(`${tile.q},${tile.r} ${view.terrain(tile)} ${view.entry_cost(tile) ?? "-"}`);
            }
            seen.push(`${view.terrain(axial(0, 9))} ${view.entry_cost(axial(0, 9)) ?? "-"}`);
            throw seen.reduce(|all, one| if all == () { one } else { `${all}; ${one}` })
        }
        "#,
    )
    .expect("loads");
    let seen = |slot| {
        failure(starting_units(
            &engine,
            slot,
            &["..^n..", "~.*...", "......"],
            7,
        ))
    };
    let around = seen(0);
    for told in [
        "1,0 flat 1",
        "1,-1 hills 2",
        "0,-1 mountains 3",
        "-1,0 flat 1",
        "unknown -",
    ] {
        assert!(around.contains(told), "{told}: {around}");
    }
    // further than the map is wide: around it once, counted on from the capital all the same
    let beyond = seen(1);
    assert!(beyond.contains("4,0 shallow_water -"), "{beyond}");
}

#[test]
fn test_what_a_slot_leaves_to_chance_is_the_seeds() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("loads");
    let planet = ["....", "~*^.", "...."];
    let start = |slot, seed| {
        let units = starting_units(&engine, slot, &planet, seed).expect("answers");
        units
            .into_iter()
            .map(|unit| (unit.template.name().to_owned(), unit.from_capital))
    };
    let capital = CubeCoords::from_axial_coords(0, 0);
    let beside = |from: CubeCoords| CubeCoords::from(OffsetCoords::new(1, 1)) + from;
    let mut places = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let units: Vec<_> = start(0, seed).collect();
        assert_eq!(
            start(0, seed).collect::<Vec<_>>(),
            units,
            "and nothing else"
        );
        let [(guard, home), (recon, around)] = &units[..] else {
            panic!("a guard and a scout: {units:?}");
        };
        assert_eq!(
            (guard.as_str(), *home),
            ("infantry_division", capital),
            "in the capital, whatever the seed"
        );
        assert_eq!(recon, "recon_division");
        let recon = OffsetCoords::from(beside(*around));
        places.insert((recon.col(), recon.row()));
    }
    // the four of the six tiles around it that are neither water nor mountains
    assert_eq!(places, [(1, 0), (2, 0), (1, 2), (2, 2)].into());
    // with none, in the capital: the guard is listed first, and is the one to get it
    let islet = starting_units(&engine, 0, &["~~~", "~*~", "~~~"], 7).expect("answers");
    let islet: Vec<_> = islet
        .iter()
        .map(|unit| (unit.template.name(), unit.from_capital))
        .collect();
    assert_eq!(
        islet,
        [("infantry_division", capital), ("recon_division", capital)]
    );
}

/// A settlement with `districts` of them, as the district rules are handed it.
fn site(districts: u8) -> DistrictSite {
    DistrictSite {
        settlement: SettlementId::from_index(0),
        stage: SettlementStage::Town,
        capital: true,
        districts,
        population: 6_000,
    }
}

/// What a scenario's `fn district(settlement)` answers for `site`.
fn district_terms(scenario: ScriptSource, site: &DistrictSite) -> Result<DistrictTerms, String> {
    ScriptEngine::load(&with_modules([scenario]))
        .expect("the scenario loads")
        .scenario()
        .unwrap()
        .district_rules()
        .expect("it declares the hook")
        .terms(site)
}

#[test]
fn test_the_default_scenario_prices_districts_by_how_many_a_settlement_has() {
    let terms = |districts| district_terms(default_scenario(), &site(districts)).unwrap();
    assert_eq!(
        terms(0),
        DistrictTerms {
            cost: [(Resource::Credits, 100), (Resource::Metals, 40)].into(),
            turns: 2,
        }
    );
    assert_eq!(
        terms(3),
        DistrictTerms {
            cost: [(Resource::Credits, 250), (Resource::Metals, 100)].into(),
            turns: 3,
        }
    );
}

#[test]
fn test_a_scenario_without_a_district_hook_has_no_districts() {
    let engine = load(HOOKS).unwrap();
    assert!(engine.scenario().unwrap().district_rules().is_none());
}

#[test]
fn test_a_district_hook_is_handed_the_settlement_and_refuses_by_throwing() {
    let hook = format!(
        "{HOOKS}
        fn district(settlement) {{
            if settlement.districts >= 2 {{
                throw `${{settlement.stage}} {{capital: ${{settlement.capital}}}} of ${{settlement.population}} has enough`;
            }}
            #{{ cost: #{{ credits: 10 }}, turns: 1 }}
        }}"
    );
    assert_eq!(
        district_terms(scenario(&hook), &site(1)),
        Ok(DistrictTerms {
            cost: [(Resource::Credits, 10)].into(),
            turns: 1,
        })
    );
    assert_eq!(
        district_terms(scenario(&hook), &site(2)),
        Err("town {capital: true} of 6000 has enough".to_string())
    );
}

#[test]
fn test_a_district_hook_answering_wrong_fails_with_why() {
    for (body, expected) in [
        ("3", "`fn district(settlement)` must return a map, not i64"),
        (
            "#{ cost: #{}, turns: 1, speed: 2 }",
            "a district's terms has no `speed`",
        ),
        (
            "#{ cost: #{ grain: 1 }, turns: 1 }",
            "a district's terms's `cost` names `grain`, which is no resource",
        ),
        (
            "#{ cost: #{ electricity: 1 }, turns: 1 }",
            "a district's terms's `cost` holds electricity, which is never stored",
        ),
        (
            "#{ cost: #{}, turns: 70000 }",
            "a district's terms's `turns` is out of range: 70000",
        ),
        ("settlement.nothing.at_all", "script `under_test` failed"),
    ] {
        let hook = format!("{HOOKS} fn district(settlement) {{ {body} }}");
        let message = district_terms(scenario(&hook), &site(0)).unwrap_err();
        assert!(message.contains(expected), "{body}: {message}");
    }
}

/// What a scenario's `fn outpost(nation)` adds to the price of the outpost after `owned`.
fn outpost_surcharge(scenario: ScriptSource, owned: u32) -> Result<ConstructionCosts, String> {
    ScriptEngine::load(&with_modules([scenario]))
        .expect("the scenario loads")
        .scenario()
        .unwrap()
        .outpost_rules()
        .expect("it declares the hook")
        .surcharge(owned)
}

#[test]
fn test_the_default_scenario_makes_each_outpost_dearer_than_the_last() {
    assert_eq!(
        outpost_surcharge(default_scenario(), 0),
        Ok([(Resource::Credits, 0), (Resource::Metals, 0)].into())
    );
    assert_eq!(
        outpost_surcharge(default_scenario(), 3),
        Ok([(Resource::Credits, 75), (Resource::Metals, 30)].into())
    );
}

#[test]
fn test_an_outpost_hook_is_optional_refuses_by_throwing_and_is_checked() {
    let engine = load(HOOKS).unwrap();
    assert!(engine.scenario().unwrap().outpost_rules().is_none());
    for (body, expected) in [
        (
            "if nation.outposts > 1 { throw `${nation.outposts} are enough` } #{}",
            "2 are enough",
        ),
        ("3", "`fn outpost(nation)` must return a map, not i64"),
        (
            "#{ price: 2 }",
            "an outpost's surcharge has no `price`; it takes cost",
        ),
        (
            "#{ cost: #{ electricity: 1 } }",
            "an outpost's surcharge's `cost` holds electricity, which is never stored",
        ),
    ] {
        let hook = format!("{HOOKS} fn outpost(nation) {{ {body} }}");
        let message = outpost_surcharge(scenario(&hook), 2).unwrap_err();
        assert!(message.contains(expected), "{body}: {message}");
    }
}

/// What becomes of a town of 6000, its nation's capital, under a scenario's `fn captured(settlement)`.
fn aftermath(scenario: ScriptSource) -> Result<Aftermath, String> {
    ScriptEngine::load(&with_modules([scenario]))
        .expect("the scenario loads")
        .scenario()
        .unwrap()
        .conquest_rules()
        .expect("it declares the hook")
        .aftermath(&TakenSettlement {
            settlement: SettlementId::from_index(0),
            stage: SettlementStage::Town,
            capital: true,
            population: 6_000,
        })
}

#[test]
fn test_a_settlement_taken_in_the_default_scenario_is_kept_but_hurt() {
    let expected = Aftermath {
        leaving: 30,
        buildings: BuildingsFate::Kept,
    };
    assert_eq!(aftermath(default_scenario()), Ok(expected));
}

#[test]
fn test_a_capture_hook_is_optional_handed_the_settlement_and_checked() {
    let engine = load(HOOKS).unwrap();
    assert!(engine.scenario().unwrap().conquest_rules().is_none());

    let hook = |body: &str| scenario(&format!("{HOOKS} fn captured(settlement) {{ {body} }}"));
    let [kept, razed] = [BuildingsFate::Kept, BuildingsFate::Razed];
    for (body, leaving, buildings) in [
        ("#{}", 0, kept),
        (r#"#{ leaving: 30, buildings: "kept" }"#, 30, kept),
        (r#"#{ leaving: 100, buildings: "razed" }"#, 100, razed),
        (
            "#{ leaving: if settlement.capital { settlement.population / 100 } else { 1 } }",
            60,
            kept,
        ),
    ] {
        let expected = Aftermath { leaving, buildings };
        assert_eq!(aftermath(hook(body)), Ok(expected), "{body}");
    }
    for (body, expected) in [
        ("throw `no ${settlement.stage} is`", "no town is"),
        ("3", "`fn captured(settlement)` must return a map, not i64"),
        (
            "#{ looting: 2 }",
            "what becomes of a captured settlement has no `looting`; it takes leaving, buildings",
        ),
        ("#{ leaving: 101 }", "`leaving` is out of 100, not 101"),
        ("#{ leaving: -1 }", "`leaving` is out of range: -1"),
        (
            r#"#{ buildings: "sold" }"#,
            "`buildings` are kept or razed, not `sold`",
        ),
    ] {
        let message = aftermath(hook(body)).unwrap_err();
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn test_a_scenario_must_declare_both_hooks() {
    let only_nation = r#"fn nation(slot) { #{} }"#;
    assert_eq!(
        load(only_nation).err(),
        Some(ScriptError::MissingHook {
            script: SCRIPT_NAME.to_string(),
            hook: "starting_units(slot, view, rng)",
        })
    );
    assert_eq!(
        load("fn starting_units(slot, view, rng) { [] }").err(),
        Some(ScriptError::MissingHook {
            script: SCRIPT_NAME.to_string(),
            hook: "nation(slot)",
        })
    );
}

/// Combat defined right, but for `figure`, which takes the place of the one under its key.
fn combat_with(figure: &str) -> String {
    let odds = format!("[{}]", ["0"; 13].join(", "));
    let figures = [
        ("swing", "[0, 0, 100, 0, 0]"),
        ("attacker_loses", &odds),
        ("defender_loses", &odds),
        ("defender_suppressed", &odds),
        ("falls_back", &odds),
        ("overruns", &odds),
        (
            "cover",
            "#{ forest: 1, hills: 1, mountains: 2, rough_ice: 1, settlement: 1, dug_in: 1 }",
        ),
        ("armor", "#{ open: 2, rough: 1 }"),
        ("zone_companies", "3"),
        (
            "shortage",
            "#{ no_attack: 2, suppressed: 3, losing: 4, loses: 2 }",
        ),
    ];
    let written: Vec<String> = figures
        .iter()
        .map(|(key, value)| match figure.split_once(':') {
            Some((changed, _)) if changed == *key => figure.to_string(),
            _ => format!("{key}: {value}"),
        })
        .collect();
    format!("scenario.define_combat(#{{ {} }})", written.join(", "))
}

#[test]
fn test_the_default_scenario_says_what_fighting_comes_to() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).expect("loads");
    let rules = engine.scenario().unwrap().combat_rules().expect("combat");
    assert_eq!(
        rules,
        CombatRules {
            swing: [6, 24, 40, 24, 6],
            attacker_loses: ByOdds([3, 3, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0]),
            defender_loses: ByOdds([0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5]),
            defender_suppressed: ByOdds([0, 1, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3]),
            falls_back: ByOdds([0, 0, 0, 0, 10, 30, 50, 70, 80, 90, 100, 100, 100]),
            overruns: ByOdds([0, 0, 0, 0, 0, 0, 0, 10, 30, 50, 70, 80, 90]),
            cover: Cover {
                forest: 1,
                hills: 1,
                mountains: 2,
                rough_ice: 1,
                settlement: 1,
                dug_in: 1,
            },
            armor: Armor { open: 2, rough: 1 },
            pack: 2,
            zone_companies: 3,
            shortage: Shortage {
                no_attack: 2,
                suppressed: 3,
                losing: 4,
                loses: 2,
            },
        }
    );

    let without = load(HOOKS).expect("a scenario may do without");
    assert_eq!(without.scenario().unwrap().combat_rules(), None);
    let bare = load(&format!("{};\n{HOOKS}", combat_with(""))).expect("figures are its to choose");
    assert!(bare.scenario().unwrap().combat_rules().is_some());
}

#[test]
fn test_a_template_defined_wrong_is_refused_at_load() {
    for (definition, expected) in [
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3, speed: 9 })"#,
            "a unit template has no `speed`",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, upkeep: #{ electricity: 1 }
            })"#,
            "a unit template's `upkeep` holds electricity, which is never stored",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, disbanded: #{ rifles: 1 }
            })"#,
            "a unit template's `disbanded` names `rifles`, which is no resource",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, raised: #{ people: 10 }
            })"#,
            "raising `scout` needs `turns`",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, raised: #{ turns: 0 }
            })"#,
            "raising `scout` takes no turns; it takes at least one",
        ),
        (
            r#"scenario.define_unit_template(#{ movement: 2, sight: 1, companies: 3 })"#,
            "a unit template needs `id`",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 300, sight: 1, companies: 3 })"#,
            "a unit template's `movement` is out of range: 300",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1 })"#,
            "a unit template needs `companies`",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 0 })"#,
            "unit template `scout` has 0 companies; it takes from 1 to 8",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 9 })"#,
            "unit template `scout` has 9 companies; it takes from 1 to 8",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, recovery: 4
            })"#,
            "unit template `scout` recovers \"all\" its suppressed companies or a number of them \
             from 1 to 3 a turn, not 4",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, off_the_land: 4
            })"#,
            "unit template `scout` recovers 4 companies a turn `off_the_land`; it has 3",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, recovery: "most"
            })"#,
            "not most",
        ),
        (
            r#"scenario.define_unit_template(#{
                id: "scout", movement: 2, sight: 1, companies: 3, recovery: 0
            })"#,
            "from 1 to 3 a turn, not 0",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", production: #{ food: 2 } })"#,
            "a building template has no `production`; it takes id, type, deposit, beside, levels",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm" })"#,
            "a building template needs `levels`",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [] })"#,
            "building template `farm` has 0 levels; it takes from 1 to 255",
        ),
        (
            r#"let levels = [];
               for level in 0..256 { levels.push(#{ turns: 1 }); }
               scenario.define_building_template(#{ id: "farm", levels: levels })"#,
            "building template `farm` has 256 levels",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1 }, 3] })"#,
            "a building template's `levels` holds 3, which is no map",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1, speed: 2 }] })"#,
            "level 1 of `farm` has no `speed`",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [#{ cost: #{} }] })"#,
            "level 1 of `farm` needs `turns`",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1 }, #{ turns: 0 }] })"#,
            "level 2 of `farm` takes no turns",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "farm", levels: [#{ turns: 1, production: #{ grain: 2 } }]
            })"#,
            "names `grain`, which is no resource",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "farm", levels: [#{ turns: 1, cost: #{ credits: -1 } }]
            })"#,
            "level 1 of `farm`'s `cost.credits` must be from 0 to 4294967295, got -1",
        ),
        (
            r#"scenario.define_building_template(#{ id: "mine", deposit: "gold", levels: [#{ turns: 1 }] })"#,
            "a building template's `deposit` names `gold`, which is no resource",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "mine", deposit: "metals",
                levels: [#{ turns: 1, production: #{ metals: 5 } }, #{ turns: 2, production: #{ credits: 1 } }]
            })"#,
            "level 2 of `mine` produces no metals, which `mine` extracts",
        ),
        (
            r#"scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1 }] });
               scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1 }] })"#,
            "building template `farm` is defined twice",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "farm", levels: [#{ turns: 1, cost: #{ electricity: 5 } }]
            })"#,
            "level 1 of `farm`'s `cost` holds electricity, which is never stored",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "dam", deposit: "electricity",
                levels: [#{ turns: 1, production: #{ electricity: 5 } }]
            })"#,
            "building template `dam` extracts electricity, which no deposit holds",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "dam", levels: [
                    #{ turns: 1, production: #{ electricity: 5 } },
                    #{ turns: 1, production: #{ electricity: 5 }, maintenance: #{ electricity: 1 } }
                ]
            })"#,
            "level 2 of `dam` both makes and draws electricity",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", deposit: "oil", levels: [#{ turns: 1 }] })"#,
            "an outpost template has no `deposit`; it takes id, type, levels",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", levels: [] })"#,
            "outpost template `fort` has 0 levels; it takes from 1 to 255",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", levels: [#{ turns: 1, housing: 10 }] })"#,
            "level 1 of `fort` has no `housing`; it takes cost, turns, maintenance, supply, sight, \
             opens_land, stops_rivals, shelters, sprite",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", levels: [#{ turns: 0 }] })"#,
            "level 1 of `fort` takes no turns",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", levels: [#{ turns: 1, stops_rivals: 1 }] })"#,
            "level 1 of `fort`'s `stops_rivals` must be true or false, got 1",
        ),
        (
            r#"scenario.define_outpost_template(#{ id: "fort", levels: [#{ turns: 1, supply: 300 }] })"#,
            "level 1 of `fort`'s `supply` is out of range: 300",
        ),
        (
            r#"scenario.define_building_template(#{ id: "fort", levels: [#{ turns: 1 }] });
               scenario.define_outpost_template(#{ id: "fort", levels: [#{ turns: 1 }] })"#,
            "building template `fort` is defined twice",
        ),
        (
            "scenario.define_market(#{ step: 2, recovery: 5, lowest: 20, highest: 300 })",
            "the market needs `goods`",
        ),
        (
            "scenario.define_market(#{ goods: #{}, step: 2, recovery: 5, lowest: 20, highest: 300 })",
            "the market trades nothing",
        ),
        (
            r#"scenario.define_market(#{
                goods: #{ credits: #{ lot: 1, buy: 2, sell: 1 } },
                step: 2, recovery: 5, lowest: 20, highest: 300
            })"#,
            "the market's `goods` has no `credits`",
        ),
        (
            r#"scenario.define_market(#{
                goods: #{ small_arms: #{ lot: 100, price: 25 } },
                step: 2, recovery: 5, lowest: 20, highest: 300
            })"#,
            "the market's small arms has no `price`; it takes lot, buy, sell",
        ),
        (
            r#"scenario.define_market(#{
                goods: #{ metals: #{ lot: 10, buy: 40, sell: 40 } },
                step: 2, recovery: 5, lowest: 20, highest: 300
            })"#,
            "the market sells metals for 8 and buys it back for 9: it has to cost something",
        ),
        (
            r#"let rules = #{
                goods: #{ metals: #{ lot: 10, buy: 52, sell: 28 } },
                step: 2, recovery: 5, lowest: 20, highest: 300
            };
            scenario.define_market(rules); scenario.define_market(rules)"#,
            "the market is defined twice",
        ),
        (
            "scenario.define_research(#{ costs: [15, -1] })",
            "the research's `costs` holds -1, which is out of range",
        ),
        (
            "scenario.define_research(#{ costs: [] }); scenario.define_research(#{ costs: [] })",
            "the research is defined twice",
        ),
        (
            r#"scenario.define_technology(#{ id: "drill", name: "Drill", tier: 0, cost: 5 })"#,
            "technology `drill` is of tier 0; the first is 1",
        ),
        (
            r#"scenario.define_technology(#{ id: "drill", name: "Drill", tier: 1, cost: 5 })"#,
            "technology `drill` does nothing; give it `unlocks` or `effects`",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, unlocks: #{ roads: 1 }
            })"#,
            "technology `drill`'s `unlocks` has no `roads`; it takes buildings, units",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, effects: #{ speed: 1 }
            })"#,
            "technology `drill` moves `speed`, which is no figure of a settlement",
        ),
        (
            r#"scenario.define_research(#{ costs: [15] });
               scenario.define_technology(#{
                   id: "drill", name: "Drill", tier: 2, effects: #{ taxes: 1 }
               })"#,
            "technology `drill` has no `cost`, and `define_research` gives tier 2 none",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, unlocks: #{ units: ["mole"] }
            })"#,
            "technology `drill` unlocks `mole`, which is no unit template the scenario defines",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, unlocks: #{ buildings: #{ mine: 2 } }
            })"#,
            "technology `drill` unlocks `mine`, which is no building or outpost template the scenario defines",
        ),
        (
            r#"scenario.define_building_template(#{ id: "mine", levels: [#{ turns: 1 }] });
               scenario.define_technology(#{
                   id: "drill", name: "Drill", tier: 1, cost: 5, unlocks: #{ buildings: #{ mine: [1, 2] } }
               })"#,
            "technology `drill` unlocks level 2 of `mine`, which goes from 1 to 1",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, unlocks: #{ buildings: #{ mine: "all" } }
            })"#,
            "technology `drill`'s `unlocks` gives `mine` level all, which is none",
        ),
        (
            r#"scenario.define_technology(#{
                id: "drill", name: "Drill", tier: 1, cost: 5, needs: ["steel"], effects: #{ taxes: 1 }
            })"#,
            "technology `drill` needs `steel`, which is none the scenario defines",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "lab", levels: [#{ turns: 1, maintenance: #{ research: 1 } }]
            })"#,
            "level 1 of `lab`'s `maintenance` holds research, which is only ever made",
        ),
        (
            "scenario.define_storage(#{ credits: 100 })",
            "the storage limits credits, which take no room",
        ),
        (
            "scenario.define_storage(#{ electricity: 100 })",
            "the storage has no `electricity`",
        ),
        (
            "scenario.define_storage(#{}); scenario.define_storage(#{})",
            "the storage is defined twice",
        ),
        (
            r#"scenario.define_storage(#{ metals: 100 });
               scenario.define_building_template(#{
                   id: "tank", levels: [#{ turns: 1, stores: #{ oil: 50 } }]
               })"#,
            "building template `tank` stores oil, which the scenario sets no limit to",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "silo", beside: "node", deposit: "oil",
                levels: [#{ turns: 1, production: #{ oil: 1 } }]
            })"#,
            "building template `silo` stands on a `deposit` or `beside` an outpost, not both",
        ),
        (
            r#"scenario.define_building_template(#{
                id: "silo", beside: "node", levels: [#{ turns: 1, housing: 10 }]
            })"#,
            "level 1 of `silo` has no `housing`; it takes cost, turns, maintenance, production, stores, \
             sprite",
        ),
        (
            r#"scenario.define_building_template(#{ id: "silo", beside: "farm", levels: [#{ turns: 1 }] });
               scenario.define_building_template(#{ id: "farm", levels: [#{ turns: 1 }] })"#,
            "building template `silo` stands beside `farm`, which is no outpost the scenario defines",
        ),
        (
            "scenario.define_settlement_levels(#{
                foothold: #{}, colony: #{ people: 1, turns: 1 }, town: #{ people: 2, turns: 1 }
            })",
            "the table of settlement levels needs `city`",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{}, village: #{} })",
            "the table of settlement levels has no `village`; it takes foothold, colony, town, city",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: 1 })",
            "the table of settlement levels's `foothold` must be a map, got 1",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{ people: 100 } })",
            "settlement level `foothold` has no `people`; it takes housing, districts, \
             electricity, supply",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{ districts: #{ from: 1, upto: 3 } } })",
            "settlement level `foothold`'s `districts` has no `upto`; it takes from, to, per",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{ districts: #{ from: 4, to: 2, per: 500 } } })",
            "settlement level `foothold`'s `districts` go from 4 down to 2",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{ districts: #{ from: 1, to: 2, per: 0 } } })",
            "settlement level `foothold`'s `districts` take no people each; write how many `per` district",
        ),
        (
            r#"scenario.define_settlement_levels(#{ foothold: #{ districts: "many" } })"#,
            "settlement level `foothold`'s `districts` is out of range: many",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{}, colony: #{ turns: 3 } })",
            "settlement level `colony` needs `people`",
        ),
        (
            "scenario.define_settlement_levels(#{ foothold: #{}, colony: #{ people: 10, turns: 0 } })",
            "settlement level `colony` takes no turns; it takes at least one",
        ),
        (
            "scenario.define_settlement_levels(#{
                foothold: #{}, colony: #{ people: 10, turns: 1, cost: #{ electricity: 5 } }
            })",
            "settlement level `colony`'s `cost` holds electricity, which is never stored",
        ),
        (
            "scenario.define_settlement_levels(#{
                foothold: #{ supply: 5 }, colony: #{ people: 1, turns: 1, supply: 5 },
                town: #{ people: 2, turns: 1 }, city: #{ people: 3, turns: 1, supply: 5 }
            })",
            "settlement level `town` has no `supply`, and others do; give one to every level, or to none",
        ),
        (
            "let levels = #{
                foothold: #{}, colony: #{ people: 1, turns: 1 },
                town: #{ people: 2, turns: 1 }, city: #{ people: 3, turns: 1 }
             };
             scenario.define_settlement_levels(levels);
             scenario.define_settlement_levels(levels)",
            "the settlement levels are defined twice",
        ),
        (
            "scenario.define_population(#{ per_foods: 1000 })",
            "the population has no `per_foods`; it takes per_food, per_water, per_credit, \
             per_research, growth, leaving, fewest, district_housing, founders",
        ),
        (
            "scenario.define_population(#{ growth: 101 })",
            "the population's `growth` is in percent, not 101",
        ),
        (
            "scenario.define_population(#{ per_food: -1 })",
            "the population's `per_food` is out of range: -1",
        ),
        (
            "scenario.define_population(#{}); scenario.define_population(#{})",
            "the population is defined twice",
        ),
        (
            "scenario.define_roads(#{ price: 20 })",
            "a road has no `price`; it takes cost, rough, tiles_per_turn",
        ),
        (
            "scenario.define_roads(#{ tiles_per_turn: 0 })",
            "a road's `tiles_per_turn` is 0; it takes at least 1",
        ),
        (
            "scenario.define_roads(#{ cost: #{ electricity: 1 } })",
            "a road's `cost` holds electricity, which is never stored",
        ),
        (
            "scenario.define_roads(#{}); scenario.define_roads(#{})",
            "the roads are defined twice",
        ),
        (
            "scenario.define_combat(#{ morale: 3 })",
            "combat has no `morale`; it takes swing, attacker_loses, defender_loses, \
             defender_suppressed, falls_back, overruns, cover, armor, pack, zone_companies, shortage",
        ),
        ("scenario.define_combat(#{})", "combat needs `cover`"),
        (
            &combat_with("swing: [100]"),
            "combat's `swing` holds 1 figures; it takes 5, one for each swing from -2 to 2",
        ),
        (
            &combat_with("overruns: [0, 10]"),
            "combat's `overruns` holds 2 figures; it takes 13, one for each of the odds from -3 to 9",
        ),
        (
            &combat_with("swing: [0, 0, 300, 0, 0]"),
            "combat's `swing` holds 300, which is out of range",
        ),
        (
            &combat_with("armor: #{ open: 2 }"),
            "combat's `armor` needs `rough`",
        ),
        (
            &combat_with("cover: #{ swamp: 2 }"),
            "combat's `cover` has no `swamp`; it takes forest, hills, mountains, rough_ice, \
             settlement, dug_in",
        ),
        (
            &combat_with("shortage: #{ no_attack: 2, suppressed: 3, losing: 4 }"),
            "combat's `shortage` needs `loses`",
        ),
        (
            &combat_with("swing: [10, 10, 10, 10, 10]"),
            "the chances of a swing come to 50%, not 100",
        ),
        (
            &format!("{}; {}", combat_with(""), combat_with("")),
            "combat is defined twice",
        ),
        (
            r#"scenario.define_building_template(#{ id: "hut", levels: [#{ turns: 1, housing: -5 }] })"#,
            "level 1 of `hut`'s `housing` is out of range: -5",
        ),
    ] {
        let message = failure(load(&format!("{definition};\n{HOOKS}")));
        assert!(message.contains(expected), "{definition}: {message}");
    }
}

#[test]
fn test_a_nation_answered_wrong_is_refused_for_its_slot() {
    for (hooks, expected) in [
        (
            r#"fn nation(slot) { "Atlantis" } fn starting_units(slot, view, rng) { [] }"#,
            "`fn nation(slot)` must return a map, not string",
        ),
        (
            r#"fn nation(slot) { #{ definition: "a", name: "A", flag: "red" } }
               fn starting_units(slot, view, rng) { [] }"#,
            "slot 1's nation has no `flag`",
        ),
        (
            r#"fn nation(slot) { #{ definition: "a", name: "A", stockpile: #{ electricity: 60 } } }
               fn starting_units(slot, view, rng) { [] }"#,
            "slot 1's nation's `stockpile` holds electricity, which is never stored",
        ),
        (
            r#"fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { [#{ unit: "dragon", at: axial(0, 0) }] }"#,
            "slot 1 starts with `dragon`, which is no unit template the scenario defines",
        ),
        (
            r#"fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { ["scout"] }"#,
            "slot 1's starting units must be maps like `#{ unit: \"guard\", at: axial(1, 0) }`, got scout",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
               fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { [#{ unit: "scout" }] }"#,
            "slot 1's starting unit needs `at`",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
               fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { [#{ unit: "scout", at: #{ q: 1 } }] }"#,
            "coordinates need an integer `r`, got",
        ),
        (
            r#"scenario.define_unit_template(#{ id: "scout", movement: 2, sight: 1, companies: 3 });
               fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { [#{ unit: "scout", at: axial(0, 0), facing: "east" }] }"#,
            "slot 1's starting unit has no `facing`; it takes unit, at",
        ),
        (
            r#"fn nation(slot) { #{ definition: "a", name: "A" } }
               fn starting_units(slot, view, rng) { "scout" }"#,
            "`fn starting_units(slot, view, rng)` must return an array of starting units, not string",
        ),
        (
            r#"fn nation(slot) { if slot > 0 { throw "only one nation fits" } #{} }
               fn starting_units(slot, view, rng) { [] }"#,
            "only one nation fits",
        ),
    ] {
        let engine = load(hooks).expect("the hooks are only called for a slot");
        let nation = engine.scenario().unwrap().nation(1);
        let answer = nation.and_then(|_| starting_units(&engine, 1, &["...", ".*.", "..."], 7));
        let message = failure(answer);
        assert!(message.contains(expected), "{hooks}: {message}");
    }
}

#[test]
fn test_a_scenario_defines_what_there_is_to_research() {
    let source = format!(
        r#"
        scenario.define_unit_template(#{{ id: "mole", movement: 4, sight: 2, companies: 3 }});
        scenario.define_building_template(#{{
            id: "mine", levels: [#{{ turns: 1 }}, #{{ turns: 1 }}, #{{ turns: 1 }}]
        }});
        // in any order: what a technology needs may come after it
        scenario.define_technology(#{{
            id: "steel", name: "Steel", tier: 2, needs: ["drill"], cost: 40,
            unlocks: #{{ buildings: #{{ mine: [2, 3] }} }}
        }});
        scenario.define_technology(#{{
            id: "drill", name: "Drill", tier: 1,
            unlocks: #{{ units: ["mole"] }}, effects: #{{ taxes: percent(5) }}
        }});
        scenario.define_research(#{{ costs: [15, 50] }});
        {HOOKS}
        "#
    );
    let engine = load(&source).expect("it loads");
    let technologies = engine.scenario().unwrap().technologies();
    let named = SimulationID::new_abstract_id;
    let level = |level| Unlock::Building {
        template: named("mine"),
        level,
    };
    let expected = [
        Technology {
            id: named("steel"),
            name: "Steel".to_string(),
            tier: 2,
            needs: vec![named("drill")],
            cost: 40,
            unlocks: vec![level(2), level(3)],
            effects: Effects::default(),
        },
        Technology {
            id: named("drill"),
            name: "Drill".to_string(),
            tier: 1,
            needs: vec![],
            cost: 15,
            unlocks: vec![Unlock::Unit {
                template: named("mole"),
            }],
            effects: [(Stat::Taxes, Modifier::percent(5))].into_iter().collect(),
        },
    ];
    assert_eq!(technologies.iter().cloned().collect::<Vec<_>>(), expected);

    let none = load(HOOKS).expect("a scenario needs no research");
    assert!(none.scenario().unwrap().technologies().is_empty());
}

#[test]
fn test_a_scenario_that_never_ends_is_stopped_at_load() {
    let limits = ScriptLimits {
        runaway_operations: 10_000,
    };
    let result = ScriptEngine::load_with(&[scenario(&format!("loop {{}}\n{HOOKS}"))], limits);
    assert_eq!(
        result.err(),
        Some(ScriptError::Runaway {
            script: SCRIPT_NAME.to_string(),
            operations: 10_000,
        })
    );
}

#[test]
fn test_what_goes_wrong_is_told_with_its_file_and_the_line_in_it() {
    // at the top level
    let message = failure(load(&format!(
        "\nscenario.define_storage(#{{ oil: -1 }});\n{HOOKS}"
    )));
    assert!(
        message.contains("(under_test.rhai, line 2, position "),
        "{message}"
    );
    // in a function a hook calls
    let engine = load(
        "fn starting_units(slot, view, rng) { [] }\nfn nation(slot) { named(slot) }\n\n\
         fn named(slot) { slot.nope() }",
    )
    .unwrap();
    let message = failure(engine.scenario().unwrap().nation(0));
    assert_eq!(
        message,
        "Function not found: nope (i64) (under_test.rhai, line 4, position 23)"
    );
}

#[test]
fn test_a_game_takes_one_scenario_beside_its_ai_script() {
    let ai = ScriptSource::new("ai", ScriptKind::Ai, "fn plan(view, orders, rng) {}");
    let engine = ScriptEngine::load(&with_modules([default_scenario(), ai])).expect("one of each");
    assert!(engine.scenario().is_some());

    assert_eq!(
        ScriptEngine::load(&with_modules([default_scenario(), default_scenario()])).err(),
        Some(ScriptError::Duplicate {
            script: DEFAULT_SCENARIO.to_string(),
            kind: ScriptKind::Scenario,
        })
    );
}

/// `define_culture` with a name of each kind.
fn culture(id: &str) -> String {
    format!(
        r#"scenario.define_culture(#{{
            id: "{id}", places: ["Landfall"],
            leaders: #{{ women: ["Ada"], men: ["Bo"], last: ["Reyes"] }}
        }});"#
    )
}

/// `define_mayors` with their traits drawn as `traits` says.
fn mayors(traits: &str) -> String {
    format!("scenario.define_mayors(#{{ traits: {traits} }});")
}

#[test]
fn test_a_scenario_defines_the_traits_its_mayors_have() {
    let source = format!(
        r#"
        scenario.define_trait(#{{
            id: "banker", name: "Banker", kind: "ability",
            effects: #{{ taxes: percent(10), cost: #{{ levels: -5 }} }}
        }});
        scenario.define_trait(#{{
            id: "corrupt", name: "Corrupt", kind: "personality", excludes: ["banker"], weight: 6,
            effects: #{{}}
        }});
        {}
        {}
        {HOOKS}
        "#,
        culture("settlers"),
        mayors(r#"[["ability"], ["personality", "custom"]]"#)
    );
    let engine = load(&source).expect("it loads");
    let scenario = engine.scenario().unwrap();
    let traits: Vec<&Trait> = scenario.traits().collect();
    let moves = [
        (Stat::Taxes, Modifier::percent(10)),
        (Stat::Cost(Project::Level), Modifier::units(-5)),
    ];
    assert_eq!(traits[0].name, "Banker");
    assert_eq!(traits[0].kind, TraitKind::Ability);
    assert_eq!(traits[0].effects, moves.into_iter().collect());
    assert_eq!((traits[0].weight, traits[1].weight), (10, 6));
    assert_eq!(traits[1].effects, Effects::default());
    assert!(!traits[0].goes_with(traits[1]), "said on either side");

    let rules = scenario.mayor_rules().unwrap();
    let kinds = [
        vec![TraitKind::Ability],
        vec![TraitKind::Personality, TraitKind::Custom],
    ];
    assert_eq!(rules.traits, kinds);

    let without = load(HOOKS).expect("a scenario may do without");
    assert_eq!(without.scenario().unwrap().mayor_rules(), None);
}

#[test]
fn test_traits_and_mayors_written_wrong_are_refused_with_why() {
    let banker = r#"id: "banker", name: "Banker", effects: #{}"#;
    let ability = format!(r#"scenario.define_trait(#{{ {banker}, kind: "ability" }});"#);
    for (source, message) in [
        (
            format!(r#"scenario.define_trait(#{{ {banker}, kind: "skill" }});"#),
            "trait `banker` is of kind `skill`, which is none; it takes physical, personality, ability, \
             lifestyle, custom",
        ),
        (
            format!(
                r#"scenario.define_trait(#{{ {banker}, kind: "ability", excludes: ["thief"] }});"#
            ),
            "trait `banker` excludes `thief`, which is no trait the scenario defines",
        ),
        (
            format!("{ability}{ability}"),
            "trait `banker` is defined twice",
        ),
        (
            format!(
                "{}{ability}{}",
                culture("settlers"),
                mayors(r#"[["ability"], ["custom"]]"#)
            ),
            "a mayor's trait is drawn among [custom], which no trait the scenario defines is",
        ),
        (
            format!("{0}{0}", mayors("[]")),
            "the mayors are defined twice",
        ),
        (
            mayors("[]"),
            "the scenario defines mayors, and no culture to name them out of",
        ),
    ] {
        let said = failure(load(&format!("{source}{HOOKS}")));
        assert!(said.contains(message), "`{said}` rather than `{message}`");
    }
}

#[test]
fn test_a_nation_is_of_the_culture_it_names_or_of_the_only_one() {
    // what `nation(0)` says beside its name, with `cultures` defined
    let of = |cultures: &[&str], says: &str| {
        let defined: String = cultures.iter().copied().map(culture).collect();
        let source = format!(
            r#"{defined}
            fn nation(slot) {{ #{{ definition: "lone", name: "Lone" {says} }} }}
            fn starting_units(slot, view, rng) {{ [] }}"#
        );
        let engine = load(&source).expect("it loads");
        let setup = engine.scenario().unwrap().nation(0);
        setup.map(|setup| setup.nation.culture().map(|id| id.name().to_string()))
    };
    assert_eq!(of(&[], "").unwrap(), None);
    assert_eq!(of(&["settlers"], "").unwrap().unwrap(), "settlers");
    let second = of(&["settlers", "islanders"], r#", culture: "islanders""#);
    assert_eq!(second.unwrap().unwrap(), "islanders");
    let said = failure(of(&["settlers", "islanders"], ""));
    assert!(
        said.contains("slot 0's nation needs `culture`: the scenario defines several"),
        "{said}"
    );
    let said = failure(of(&["settlers"], r#", culture: "nomads""#));
    assert!(
        said.contains("is of culture `nomads`, which is none the scenario defines"),
        "{said}"
    );
}

#[test]
fn test_a_capital_is_given_a_name_a_settlement_can_have() {
    let capital = |name: &str| {
        let source = format!(
            r#"
            fn nation(slot) {{ #{{ definition: "lone", name: "Lone", capital: "{name}" }} }}
            fn starting_units(slot, view, rng) {{ [] }}
            "#
        );
        let engine = load(&source).expect("it loads");
        let setup = engine.scenario().unwrap().nation(0);
        setup.map(|setup| setup.capital)
    };
    assert_eq!(capital(" Landfall ").unwrap().unwrap(), "Landfall");
    let said = failure(capital(" "));
    assert!(
        said.contains("slot 0's nation's `capital` is no name for a settlement: it is blank"),
        "{said}"
    );
}

#[test]
fn test_cultures_written_wrong_are_refused_with_why() {
    let leaders = |names: &str| {
        format!(
            r#"scenario.define_culture(#{{
                id: "settlers", places: ["Landfall"], leaders: #{{ {names} }}
            }});"#
        )
    };
    for (source, message) in [
        (
            format!("{0}{0}", culture("settlers")),
            "culture `settlers` is defined twice",
        ),
        (
            r#"scenario.define_culture(#{ id: "settlers", places: ["Landfall"] });"#.into(),
            "a culture needs `leaders`",
        ),
        (
            r#"scenario.define_culture(#{ id: "settlers", places: [] });"#.into(),
            "culture `settlers`'s `places` is empty; it takes at least 1 name",
        ),
        (
            leaders(r#"women: ["Ada"], men: ["Bo"]"#),
            "culture `settlers` needs `last`",
        ),
        (
            leaders(r#"women: [], men: ["Bo"], last: ["Reyes"]"#),
            "culture `settlers`'s `women` is empty; it takes at least 1 name",
        ),
        (
            leaders(r#"women: ["Ada"], men: ["Bo", " "], last: ["Reyes"]"#),
            "culture `settlers`'s `men` has a blank name",
        ),
    ] {
        let said = failure(load(&format!("{source}{HOOKS}")));
        assert!(said.contains(message), "`{said}` rather than `{message}`");
    }
}

#[test]
fn test_every_trait_of_the_default_scenario_does_something() {
    let engine = ScriptEngine::load(&with_modules([default_scenario()])).unwrap();
    let scenario = engine.scenario().unwrap();
    let traits: Vec<&Trait> = scenario.traits().collect();
    assert_eq!(traits.len(), 21);
    for had in &traits {
        assert!(had.effects.iter().count() > 0, "{}", had.name);
    }
    let rules = scenario.mayor_rules().unwrap();
    // a flaw is a personality that comes up less often
    let drawn = |kinds: &[TraitKind], flaws: bool| -> u32 {
        let among = traits.iter().filter(|had| kinds.contains(&had.kind));
        among
            .filter(|had| !flaws || had.weight < 10)
            .map(|had| u32::from(had.weight))
            .sum()
    };
    assert_eq!(drawn(&rules.traits[0], true), 0);
    let flawed = 100 * drawn(&rules.traits[1], true) / drawn(&rules.traits[1], false);
    assert!(
        (22..=28).contains(&flawed),
        "one in four, and not {flawed}%"
    );
}

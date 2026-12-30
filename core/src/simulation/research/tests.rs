use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        journal::TurnChanges,
        session::GameSession,
        state::{World, WorldMut},
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        tile::HexMapTile,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate},
        economy,
        effects::{Effects, Figure, Modifier, Project, Stat},
        fog::TileVisibility,
        ids::{BuildingId, NationId, SettlementId, SimulationID},
        military::{Recruitment, Unit, UnitTemplate},
        nations::Nation,
        outposts::OutpostLevel,
        people::rules::PeopleRules,
        resources::{Resource, ResourceDataStore},
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::Recovery,
    },
};

use super::{Research, ResearchRefusal, Technologies, Technology, Unlock};

const LAB: &str = "lab";
/// An outpost, and what goes with it.
const POST: &str = "post";
const FORGE: &str = "forge";
const TANK: &str = "tank";

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn technology(id: &str, tier: u8, needs: &[&str], cost: u32) -> Technology {
    Technology {
        id: named(id),
        name: id.to_uppercase(),
        tier,
        needs: needs.iter().map(|id| named(id)).collect(),
        cost,
        unlocks: Vec::new(),
        effects: Effects::default(),
    }
}

fn level_of(template: &str, level: u8) -> Unlock {
    Unlock::Building {
        template: named(template),
        level,
    }
}

/// `writing` and `wheel` first, `maths` after the one, `cart` after the other, and `mill` after both.
fn tree() -> Vec<Technology> {
    vec![
        technology("mill", 3, &["maths", "cart"], 40),
        technology("writing", 1, &[], 10),
        technology("wheel", 1, &[], 10),
        technology("maths", 2, &["writing"], 20),
        technology("cart", 2, &["wheel"], 20),
    ]
}

/// Two nations with a settlement each on a plain, the first's of 800 people who make a point by the 1,000,
/// with laboratories that make 5 out of 2 credits and an electricity.
struct School {
    session: GameSession,
    first: NationId,
    second: NationId,
    town: SettlementId,
}

impl School {
    fn new(technologies: Vec<Technology>) -> Self {
        let shape = RectangularHexMapShape::new(30, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        let level = |made| BuildingLevel {
            cost: [(Resource::Credits, 100)].into(),
            turns: 1,
            maintenance: [(Resource::Credits, 2), (Resource::Electricity, 1)].into(),
            production: [(Resource::Research, made)].into(),
            housing: 0,
            stores: Default::default(),
            outpost: None,
            sprite: String::new(),
        };
        let template = |id, levels| BuildingTemplate::new(named(id), id.to_string(), None, levels);
        world.register_building_template(template(LAB, vec![level(5), level(10)]));
        let post = |sight, supply| BuildingLevel {
            maintenance: Default::default(),
            production: Default::default(),
            outpost: Some(OutpostLevel {
                sight,
                supply: Some(supply),
                ..OutpostLevel::default()
            }),
            ..level(0)
        };
        world.register_building_template(template(POST, vec![post(5, 4), post(6, 5)]));
        let forge = BuildingLevel {
            maintenance: Default::default(),
            production: [(Resource::Metals, 10)].into(),
            ..level(0)
        };
        world.register_building_template(template(FORGE, vec![forge]).beside(named(POST)));
        let tank = UnitTemplate::new(named(TANK), TANK.to_string(), 4, 2, 4, Recovery::All);
        world.register_unit_template(tank.raised_for(Recruitment {
            cost: [(Resource::Credits, 10)].into(),
            people: 100,
            turns: 1,
        }));
        world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
            supply: Some(5),
            recruits_above: Some(100),
            ..SettlementLevel::default()
        }]));
        world.set_people_rules(PeopleRules {
            per_research: 1_000,
            ..PeopleRules::default()
        });
        world.set_technologies(Technologies::new(technologies).expect("a tree"));

        let mut changes = TurnChanges::new();
        let [(first, town), (second, _)] = [("first", 3), ("second", 26)].map(|(name, col)| {
            let mut nation = Nation::new(named(name), name.to_string());
            nation.set_power_supply(1);
            nation.resources_mut().replenish(Resource::Credits, 1_000);
            let nation = world.register_nation(nation);
            let mut world = WorldMut::new(&mut world, &mut changes);
            let seat = Settlement::found(name.to_string(), nation, at(col, 4));
            let seat = world.insert_settlement(seat);
            world.set_population(seat, 800);
            (nation, seat)
        });
        // who sees 6 tiles away, for outposts to stand clear of the town
        let scout = UnitTemplate::new(named("scout"), String::new(), 6, 6, 4, Recovery::All);
        world.register_unit_template(scout.clone());
        world.place_unit(Unit::recruit(&scout, first, at(3, 4)));
        Self {
            session: GameSession::new(world, 7, first),
            first,
            second,
            town,
        }
    }

    /// A laboratory of the town's that works already.
    fn lab(&mut self, row: i16) -> BuildingId {
        let (owner, town) = (self.first, self.town);
        self.session.write(|world| {
            let order = Building::order(named(LAB), owner, town, at(3, row), 1);
            let id = world.insert_building(order);
            world.building_mut(id).expect("just built").advance_works();
            id
        })
    }

    /// Have it learn something at once.
    fn learn(&mut self, id: &str) {
        let first = self.first;
        self.session.write(|world| {
            let technologies = world.world().technologies().clone();
            let research = world.nation_mut(first).expect("it is there").research_mut();
            let queue = research.queue().to_vec();
            research.follow(technologies.route_to(research, &named(id)));
            research.advance(&technologies, Figure::whole(1_000));
            research.follow(queue);
        });
    }

    fn build(&mut self, template: &str, col: i16, row: i16) -> Result<(), CommandRejection> {
        let (template, tile) = (named(template), at(col, row));
        let is_outpost = template == named(POST);
        self.session.submit(if is_outpost {
            GameCommand::BuildOutpost { template, tile }
        } else {
            GameCommand::ConstructBuilding { template, tile }
        })
    }

    fn on_tile(&self, col: i16, row: i16) -> BuildingId {
        let tile = self.session.world().tile(at(col, row));
        tile.expect("on the map").artificial().buildings()[0]
    }

    fn held(&self, resource: Resource) -> u32 {
        let nation = self.session.world().nations().get(self.first);
        nation
            .expect("it is there")
            .resources()
            .quantity_of(resource)
    }

    fn research(&mut self, queue: &[&str]) -> Result<(), CommandRejection> {
        let queue = queue.iter().map(|id| named(id)).collect();
        self.session.submit(GameCommand::Research { queue })
    }

    /// Returns what the turn had to say about technologies.
    fn play_turn(&mut self) -> Vec<(NationId, String)> {
        self.session
            .begin_turn()
            .expect("nothing holds the turn back");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
        let events = self.session.drain_events().into_iter();
        let learned = events.filter_map(|event| match event {
            GameEvent::TechnologyDiscovered { nation, technology } => {
                Some((nation, technology.name().to_string()))
            }
            _ => None,
        });
        learned.collect()
    }

    fn state(&self) -> &Research {
        let nation = self.session.world().nations().get(self.first);
        nation.expect("it is there").research()
    }

    fn progress(&self, id: &str) -> u64 {
        self.state().progress_on(&named(id)).hundredths()
    }

    fn queue(&self) -> Vec<&str> {
        self.state()
            .queue()
            .iter()
            .map(SimulationID::name)
            .collect()
    }

    fn points(&self) -> Figure {
        economy::forecast(self.session.world(), self.first).research
    }
}

fn refused(refusal: ResearchRefusal) -> Result<(), CommandRejection> {
    Err(CommandRejection::ResearchRefused(refusal))
}

#[test]
fn test_a_tree_that_does_not_hold_together_is_refused() {
    let unlocking = |id, tier, needs: &[&str], unlocks: &[Unlock]| Technology {
        unlocks: unlocks.to_vec(),
        ..technology(id, tier, needs, 10)
    };
    for (technologies, reason) in [
        (
            vec![technology("maths", 1, &[], 0)],
            "technology `maths` costs nothing",
        ),
        (
            vec![
                technology("maths", 1, &[], 5),
                technology("maths", 2, &[], 5),
            ],
            "technology `maths` is defined twice",
        ),
        (
            vec![technology("maths", 2, &["letters"], 5)],
            "technology `maths` needs `letters`, which is none the scenario defines",
        ),
        (
            vec![technology("a", 1, &["b"], 5), technology("b", 1, &["a"], 5)],
            "technology `a` needs `b`, which is not of an earlier tier",
        ),
        (
            vec![
                unlocking("a", 1, &[], &[level_of(LAB, 2)]),
                unlocking("b", 1, &[], &[level_of(LAB, 2)]),
            ],
            "technologies `a` and `b` both unlock level 2 of `lab`",
        ),
        (
            vec![
                unlocking("a", 1, &[], &[level_of(LAB, 1)]),
                unlocking("b", 2, &[], &[level_of(LAB, 2)]),
            ],
            "technology `b` unlocks level 2 of `lab`, and does not need `a`, which unlocks level 1",
        ),
    ] {
        assert_eq!(Technologies::new(technologies), Err(reason.to_string()));
    }

    // through another one, or out of the same
    for technologies in [
        vec![
            unlocking("a", 1, &[], &[level_of(LAB, 1)]),
            technology("b", 2, &["a"], 10),
            unlocking("c", 3, &["b"], &[level_of(LAB, 3)]),
        ],
        vec![unlocking(
            "a",
            1,
            &[],
            &[level_of(LAB, 1), level_of(LAB, 2)],
        )],
    ] {
        Technologies::new(technologies).expect("it holds together");
    }
}

#[test]
fn test_the_way_to_a_technology_goes_by_all_it_needs() {
    let technologies = Technologies::new(tree()).expect("a tree");
    let route = |research: &Research, id: &str| {
        let route = technologies.route_to(research, &named(id));
        let names: Vec<String> = route.iter().map(|id| id.name().to_string()).collect();
        names.join(" ")
    };
    let mut research = Research::default();
    assert_eq!(route(&research, "mill"), "writing wheel maths cart mill");
    assert_eq!(route(&research, "cart"), "wheel cart");
    assert_eq!(route(&research, "letters"), "", "there is no such thing");
    research.follow(vec![named("wheel")]);
    research.advance(&technologies, Figure::whole(10));
    assert_eq!(route(&research, "mill"), "writing maths cart mill");
    assert_eq!(route(&research, "wheel"), "", "it is known");
}

#[test]
fn test_a_queue_that_cannot_be_followed_is_refused_whole() {
    let mut school = School::new(tree());
    school
        .research(&["wheel", "writing"])
        .expect("both are open");
    let name = str::to_uppercase;
    let needs = |technology, need| ResearchRefusal::Needs {
        technology: name(technology),
        need: name(need),
    };
    for (queue, refusal) in [
        (vec!["letters"], ResearchRefusal::Unknown(named("letters"))),
        (
            vec!["wheel", "wheel"],
            ResearchRefusal::Twice(name("wheel")),
        ),
        (vec!["cart"], needs("cart", "wheel")),
        (vec!["cart", "wheel"], needs("cart", "wheel")),
    ] {
        assert_eq!(school.research(&queue), refused(refusal), "{queue:?}");
        assert_eq!(school.queue(), ["wheel", "writing"], "nothing changed");
    }

    let laid_down = school.research(&["wheel", "writing", "cart", "maths", "mill"]);
    laid_down.expect("each one after what it needs");
    school.lab(3);
    while !school.state().knows(&named("wheel")) {
        school.play_turn();
    }
    let known = refused(ResearchRefusal::Known(name("wheel")));
    assert_eq!(school.research(&["wheel"]), known);
    school.research(&["cart"]).expect("what it needs is known");
    school.research(&[]).expect("nothing is a queue too");
    assert_eq!(school.queue(), [""; 0]);
}

#[test]
fn test_a_nation_is_refused_the_technologies_of_a_world_without_any() {
    let mut school = School::new(Vec::new());
    let unknown = ResearchRefusal::Unknown(named("wheel"));
    assert_eq!(school.research(&["wheel"]), refused(unknown));
    school.lab(3);
    assert_eq!(school.play_turn(), []);
    assert_eq!(school.state(), &Research::default());
}

#[test]
fn test_no_point_is_rounded_away_and_the_turn_does_as_forecast() {
    let mut school = School::new(tree());
    school.research(&["wheel"]).expect("it is open");
    assert_eq!(school.points().hundredths(), 80, "800 people, by the 1,000");
    for turn in 1..=5 {
        school.play_turn();
        assert_eq!(school.progress("wheel"), 80 * turn);
    }

    school.lab(3);
    let points = school.points();
    assert_eq!(points.hundredths(), 580);
    school.play_turn();
    assert_eq!(school.progress("wheel"), 400 + 580);
    assert_eq!(school.play_turn(), [(school.first, "wheel".to_string())]);
}

#[test]
fn test_a_lab_that_halts_or_is_off_makes_no_point() {
    let mut school = School::new(tree());
    school.lab(3);
    // there is electricity for one
    let dark = school.lab(5);
    assert_eq!(school.points().hundredths(), 580);
    let off = GameCommand::SwitchBuildings {
        buildings: vec![dark],
        on: false,
    };
    school.session.submit(off).expect("its own building");
    assert_eq!(school.points().hundredths(), 580);

    // with nothing left to pay the other
    let first = school.first;
    school.session.write(|world| {
        let purse = world
            .nation_mut(first)
            .expect("it is there")
            .resources_mut();
        purse.consume(Resource::Credits, 1_000);
    });
    assert_eq!(school.points().hundredths(), 80);
}

#[test]
fn test_what_is_put_off_keeps_its_points() {
    let mut school = School::new(tree());
    school.lab(3);
    school.research(&["wheel", "cart"]).expect("in order");
    school.play_turn();
    assert_eq!(school.progress("wheel"), 580);
    school.research(&["writing"]).expect("it is open");
    school.play_turn();
    assert_eq!(
        (school.progress("wheel"), school.progress("writing")),
        (580, 580)
    );
    school.research(&["wheel"]).expect("it is open");
    // 4.2 were left, and 1.6 have nowhere to go
    assert_eq!(school.play_turn(), [(school.first, "wheel".to_string())]);
    assert_eq!(school.state().lost().hundredths(), 160);
    assert_eq!(school.progress("wheel"), 0, "it is done with");
}

#[test]
fn test_what_a_project_leaves_goes_to_the_next_ones() {
    let mut cheap = tree();
    for technology in &mut cheap {
        technology.cost = 2;
    }
    let mut school = School::new(cheap);
    school.lab(3);
    school
        .research(&["wheel", "writing", "cart", "maths"])
        .expect("in order");
    let learned: Vec<String> = school.play_turn().into_iter().map(|(_, id)| id).collect();
    assert_eq!(learned, ["wheel", "writing"]);
    assert_eq!(school.progress("cart"), 180);
    assert_eq!(school.queue(), ["cart", "maths"]);
    assert_eq!(school.state().lost(), Figure::default());
}

#[test]
fn test_points_are_lost_with_nothing_to_research_but_not_with_nothing_left() {
    let mut school = School::new(vec![technology("wheel", 1, &[], 10)]);
    school.lab(3);
    school.play_turn();
    assert_eq!(school.state().lost().hundredths(), 580);
    school.research(&["wheel"]).expect("it is open");
    school.play_turn();
    assert_eq!(school.state().lost(), Figure::default());
    school.play_turn();
    assert!(school.state().knows(&named("wheel")));
    assert_eq!(school.state().lost(), Figure::default(), "there is no more");
}

#[test]
fn test_each_nation_learns_for_itself() {
    let mut school = School::new(tree());
    school.lab(3);
    school.research(&["wheel"]).expect("it is open");
    for _ in 0..3 {
        school.play_turn();
    }
    let rival = school.session.world().nations().get(school.second);
    let rival = rival.expect("it is there").research();
    assert_eq!((rival.known().count(), rival.queue().len()), (0, 0));
    assert!(school.state().knows(&named("wheel")));
}

/// `writing` lets a nation have laboratories, and `maths` better ones; `wheel` the outposts and what goes with
/// them, and `cart` the tanks.
fn locking() -> Vec<Technology> {
    let mut technologies = tree();
    let of = |id: &str, technologies: &mut Vec<Technology>, unlocks: Vec<Unlock>| {
        let mut known = technologies.iter_mut();
        let known = known.find(|it| it.id == named(id)).expect("in the tree");
        known.unlocks = unlocks;
    };
    let tank = Unlock::Unit {
        template: named(TANK),
    };
    of("writing", &mut technologies, vec![level_of(LAB, 1)]);
    of("maths", &mut technologies, vec![level_of(LAB, 2)]);
    of(
        "wheel",
        &mut technologies,
        vec![level_of(POST, 2), level_of(FORGE, 1)],
    );
    of("cart", &mut technologies, vec![tank]);
    technologies
}

fn locked(technology: &str) -> Result<(), CommandRejection> {
    Err(CommandRejection::Locked {
        technology: technology.to_uppercase(),
    })
}

#[test]
fn test_what_a_technology_unlocks_is_locked_until_it_is_known() {
    let mut school = School::new(locking());
    let raise = |town| GameCommand::RaiseUnit {
        settlement: town,
        template: named(TANK),
    };
    let town = school.town;
    let credits = school.held(Resource::Credits);

    assert_eq!(school.build(LAB, 3, 3), locked("writing"));
    let raised = school.session.submit(raise(town));
    assert_eq!(raised, locked("cart"));
    // the first level of an outpost is anybody's, what goes with it is not
    school.build(POST, 6, 4).expect("nothing is in the way");
    school.play_turn();
    assert_eq!(school.build(FORGE, 7, 4), locked("wheel"));
    let post = school.on_tile(6, 4);
    let upgrade = |building| GameCommand::UpgradeBuilding { building };
    assert_eq!(school.session.submit(upgrade(post)), locked("wheel"));
    assert_eq!(school.held(Resource::Credits), credits - 100, "the post's");

    school.learn("wheel");
    school.build(FORGE, 7, 4).expect("it is known");
    school.session.submit(upgrade(post)).expect("likewise");
    assert_eq!(school.session.submit(raise(town)), locked("cart"));
    school.learn("cart");
    school.session.submit(raise(town)).expect("likewise");
}

#[test]
fn test_a_level_can_be_reached_only_through_those_under_it() {
    let mut school = School::new(locking());
    let levels = |school: &School| {
        let world = school.session.world();
        [LAB, POST, FORGE].map(|id| {
            let template = world.building_template(&named(id)).expect("defined");
            world.unlocked_level(school.first, template)
        })
    };
    assert_eq!(levels(&school), [0, 1, 0]);
    school.learn("writing");
    assert_eq!(levels(&school), [1, 1, 0]);
    school.learn("maths");
    school.learn("wheel");
    assert_eq!(levels(&school), [2, 2, 1]);
}

#[test]
fn test_a_building_works_at_a_level_its_nation_could_not_raise_it_to() {
    let mut school = School::new(locking());
    // as one taken from a rival would stand
    let lab = school.lab(3);
    assert_eq!(school.points().hundredths(), 580);
    let raised = school
        .session
        .submit(GameCommand::UpgradeBuilding { building: lab });
    assert_eq!(raised, locked("maths"));
    school.play_turn();
    let building = school.session.world().buildings().get(lab);
    assert_eq!(building.map(Building::level), Some(1));
}

#[test]
fn test_a_technology_moves_the_figures_of_all_a_nation_has() {
    let mut technologies = tree();
    technologies[2].effects = [
        (Stat::Production(Resource::Research), Modifier::percent(10)),
        (Stat::Production(Resource::Metals), Modifier::percent(50)),
        (Stat::Cost(Project::Building), Modifier::percent(-20)),
        (Stat::Supply, Modifier::units(1)),
        (Stat::Sight, Modifier::units(2)),
    ]
    .into_iter()
    .collect();
    let mut school = School::new(technologies);
    school.lab(3);
    school.build(POST, 6, 4).expect("nothing is in the way");
    school.play_turn();
    school.build(FORGE, 7, 4).expect("nor there");
    school.play_turn();
    let reach = |school: &School| {
        let world = school.session.world();
        let first = school.first;
        let seen = |col| {
            world
                .fog_of(first)
                .unwrap()
                .visibility(world.tile_index(at(col, 4)).unwrap() as usize)
                == TileVisibility::Visible
        };
        let far = |is: &dyn Fn(i16) -> bool| (0..25).filter(|&col| is(col)).max();
        let supplied = far(&|col| world.supplies(first, at(col, 4)));
        (far(&seen), supplied)
    };
    assert_eq!(school.points().hundredths(), 580);
    assert_eq!(reach(&school), (Some(11), Some(10)));
    let metals = school.held(Resource::Metals);
    school.play_turn();
    assert_eq!(school.held(Resource::Metals), metals + 10);

    school.learn("wheel");
    // what people make is theirs: a lab's is 10% more
    assert_eq!(school.points().hundredths(), 630);
    school.play_turn();
    assert_eq!(school.held(Resource::Metals), metals + 25);
    school.play_turn();
    assert_eq!(reach(&school), (Some(13), Some(11)));
    let credits = school.held(Resource::Credits);
    school.build(POST, 6, 6).expect("nothing is in the way");
    assert_eq!(school.held(Resource::Credits), credits - 80);

    let world = school.session.world();
    assert_eq!(
        world.effects_across(school.second),
        Some(&Effects::default())
    );
}

#[test]
fn test_a_game_with_research_replays_the_same() {
    let play = || {
        let mut school = School::new(tree());
        school.lab(3);
        school
            .research(&["wheel", "writing", "cart", "maths", "mill"])
            .expect("in order");
        for _ in 0..12 {
            school.play_turn();
        }
        (
            school.state().clone(),
            school.session.command_log().to_vec(),
            format!("{:?}", school.session.snapshot(school.first)),
        )
    };
    let (research, ..) = play();
    assert_eq!(research.known().count(), 4);
    assert_eq!(play(), play());
}

//! What the player is alerted to: the default alerts script, and what any alerts script may say.

mod common;

use asterra_core::{
    game::{
        ai::NationView,
        events::EventBuffer,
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
        combat::{self, Armor, ByOdds, CombatRules, Cover, Shortage},
        conquest::{self, Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        ids::{BuildingId, NationId, SettlementId, SimulationID, UnitId},
        military::{self, Unit, UnitTemplate},
        nations::Nation,
        people::rules::PeopleRules,
        research::{Technologies, Technology},
        resources::{Resource, ResourceQuantity},
        settlements::{Settlement, SettlementLevel, SettlementLevels, SettlementStage},
        strength::Recovery,
    },
};
use asterra_scripting::{
    Alert, AlertFigure, AlertLevel, AlertPanel, AlertPlace, AlertRow, AlertSubject, AlertsReport,
    ScriptEngine, ScriptError, ScriptKind, ScriptLimits, ScriptSource, SettlementPage,
};

use common::{default_alerts, with_modules};

/// People a settlement of these tests houses, and the electricity it draws.
const HOUSED: u32 = 100;
const DRAWN: ResourceQuantity = 2;

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn on_the_grid(id: &str, levels: &[(ResourceQuantity, ResourceQuantity)]) -> BuildingTemplate {
    let figures = |amount: ResourceQuantity| [(Resource::Electricity, amount)].into();
    BuildingTemplate::new(
        SimulationID::new_abstract_id(id),
        id.to_string(),
        None,
        levels
            .iter()
            .map(|&(made, drawn)| BuildingLevel {
                cost: Default::default(),
                turns: 1,
                maintenance: figures(drawn),
                production: figures(made),
                housing: 0,
                stores: Default::default(),
                outpost: None,
                sprite: String::new(),
            })
            .collect(),
    )
}

/// A flat world where a nation has `base` electricity without a plant, and what `set_up` gives it. A plant
/// makes 5 of it, then 9; a pump draws 1, then 3.
fn world(
    base: ResourceQuantity,
    set_up: impl FnOnce(&mut WorldMut<'_>, NationId),
) -> (World, NationId) {
    let shape = RectangularHexMapShape::new(12, 10);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    world.register_building_template(on_the_grid("plant", &[(5, 0), (9, 0)]));
    world.register_building_template(on_the_grid("pump", &[(0, 1), (0, 3)]));
    world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
        housing: HOUSED,
        power_demand: DRAWN,
        ..SettlementLevels::default()
            .of(SettlementStage::Foothold)
            .clone()
    }]));
    world.set_people_rules(PeopleRules {
        growth: 10,
        leaving: 5,
        fewest: 1,
        per_research: 1_000,
        ..PeopleRules::default()
    });
    let nation = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("player"),
        "Player".to_string(),
    ));
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    gate.nation_mut(nation).unwrap().set_power_supply(base);
    set_up(&mut gate, nation);
    (world, nation)
}

fn settle(gate: &mut WorldMut<'_>, nation: NationId, col: i16, people: u32) -> SettlementId {
    let id = gate.insert_settlement(Settlement::found(format!("Town {col}"), nation, at(col, 5)));
    gate.set_population(id, people);
    id
}

/// A building of `template`'s at `level`, the next one under way when `turns` are left to it.
fn build(
    gate: &mut WorldMut<'_>,
    nation: NationId,
    settlement: SettlementId,
    template: &str,
    level: u8,
    turns: Option<u16>,
) -> BuildingId {
    let first = if level == 0 { turns.unwrap() } else { 1 };
    let mut building = Building::order(
        SimulationID::new_abstract_id(template),
        nation,
        settlement,
        at(3, 3),
        first,
    );
    for reached in 0..level {
        assert!(building.advance_works());
        if reached + 1 < level {
            building.start_upgrade(1);
        } else if let Some(turns) = turns {
            building.start_upgrade(turns);
        }
    }
    gate.insert_building(building)
}

fn script(name: &str, source: &str) -> ScriptSource {
    ScriptSource::new(name, ScriptKind::Alerts, source)
}

fn raised_by(sources: &[ScriptSource], (world, nation): &(World, NationId)) -> AlertsReport {
    ScriptEngine::load(sources)
        .expect("the scripts load")
        .into_alerts()
        .raise(&NationView::new(world, *nation))
}

/// What the default script raises, which never fails.
fn alerts(world: &(World, NationId)) -> Vec<Alert> {
    let report = raised_by(&with_modules([default_alerts()]), world);
    assert_eq!(report.log, Vec::<String>::new());
    report.alerts
}

/// The level and the title of each alert.
fn titles(world: &(World, NationId)) -> Vec<(AlertLevel, String)> {
    let alerts = alerts(world).into_iter();
    alerts.map(|alert| (alert.level, alert.title)).collect()
}

fn low() -> (AlertLevel, String) {
    (AlertLevel::Warning, "Electricity is low".to_string())
}

fn none_left() -> (AlertLevel, String) {
    (AlertLevel::Critical, "No more electricity".to_string())
}

/// `raise` alone in a script, on a nation that has nothing: what it raised, and the errors it made.
fn raise(alert: &str) -> AlertsReport {
    let source = format!("fn alerts(view, alerts) {{ alerts.raise({alert}); }}");
    raised_by(&[script("probe", &source)], &world(0, |_, _| {}))
}

#[test]
fn test_a_nation_with_nothing_has_nothing_to_be_alerted_to() {
    assert_eq!(alerts(&world(0, |_, _| {})), []);
}

#[test]
fn test_electricity_is_low_with_one_left_or_less() {
    let with = |base| {
        titles(&world(base, |gate, nation| {
            settle(gate, nation, 3, 10);
        }))
    };
    assert_eq!(with(DRAWN + 2), []);
    assert_eq!(with(DRAWN + 1), [low()]);
    assert_eq!(with(DRAWN), [low()], "all of it used, and nothing short");
    assert_eq!(with(DRAWN - 1), [none_left()], "never both");
}

#[test]
fn test_electricity_is_low_with_less_than_a_tenth_left() {
    // 2 left either way, which is more than the one that is low whatever is made
    let with = |settlements: i16| {
        titles(&world(
            DRAWN * settlements as ResourceQuantity + 2,
            |gate, nation| {
                for col in 0..settlements {
                    settle(gate, nation, col, 10);
                }
            },
        ))
    };
    assert_eq!(with(9), [], "2 of 20");
    assert_eq!(with(10), [low()], "2 of 22");
}

#[test]
fn test_electricity_is_low_when_what_is_being_built_will_take_it_all() {
    let with = |base| {
        world(base, |gate, nation| {
            let town = settle(gate, nation, 3, 10);
            build(gate, nation, town, "pump", 1, Some(4));
        })
    };
    // 3 drawn now, and 2 more once the pump is raised
    assert_eq!(titles(&with(5)), []);
    let alerts = alerts(&with(4));
    let [alert] = alerts.as_slice() else {
        panic!("one alert, got {alerts:?}");
    };
    assert_eq!(alert.title, "Electricity is low");
    assert_eq!(alert.figure.as_deref(), Some("1 to spare"));
    assert_eq!(
        alert.text.as_deref(),
        Some("4 made each turn, 3 drawn. What is being built will take more than is left.")
    );
}

#[test]
fn test_low_electricity_tells_what_is_coming() {
    let (mut plant, mut pump) = (None, None);
    let world = world(4, |gate, nation| {
        let town = settle(gate, nation, 3, 10);
        plant = Some(build(gate, nation, town, "plant", 0, Some(2)));
        pump = Some(build(gate, nation, town, "pump", 1, Some(1)));
        // off, it stays off once it is raised
        let off = build(gate, nation, town, "pump", 1, Some(1));
        gate.building_mut(off).unwrap().switch(false);
    });
    let row = |building: Option<BuildingId>, note: &str, change| AlertRow {
        subject: AlertSubject::Building(building.unwrap()),
        note: Some(note.to_string()),
        figure: Some(AlertFigure::Change(change)),
    };
    assert_eq!(
        alerts(&world),
        [Alert {
            id: "alerts/default/alerts/electricity".to_string(),
            level: AlertLevel::Warning,
            icon: "electricity".to_string(),
            title: "Electricity is low".to_string(),
            figure: Some("1 to spare".to_string()),
            text: Some(
                "4 made each turn, 3 drawn. Another building may leave some without.".to_string()
            ),
            rows: vec![row(plant, "in 2 turns", 5), row(pump, "next turn", -2)],
            opens: vec![AlertPlace::Panel(AlertPanel::Electricity)],
        }]
    );
}

#[test]
fn test_no_more_electricity_tells_what_goes_without() {
    let mut pumps = Vec::new();
    let world = world(3, |gate, nation| {
        let town = settle(gate, nation, 3, 10);
        for level in [1, 2, 1] {
            pumps.push(build(gate, nation, town, "pump", level, None));
        }
    });
    let alerts = alerts(&world);
    let [alert] = alerts.as_slice() else {
        panic!("one alert, got {alerts:?}");
    };
    assert_eq!(
        alert.id, "alerts/default/alerts/electricity",
        "the one it takes the place of"
    );
    assert_eq!(alert.level, AlertLevel::Critical);
    assert_eq!(alert.figure.as_deref(), Some("4 short"));
    let without = |pump: BuildingId, draw| AlertRow {
        subject: AlertSubject::Building(pump),
        note: Some("goes without".to_string()),
        figure: Some(AlertFigure::Change(draw)),
    };
    assert_eq!(alert.rows, [without(pumps[1], -3), without(pumps[2], -1)]);
}

#[test]
fn test_a_settlement_in_the_dark_does_not_keep_the_turn_from_ending() {
    let mut town = None;
    let world = world(1, |gate, nation| {
        town = Some(settle(gate, nation, 3, 10));
    });
    let alerts = alerts(&world);
    let [alert] = alerts.as_slice() else {
        panic!("one alert, got {alerts:?}");
    };
    assert_eq!(alert.level, AlertLevel::Critical);
    assert!(!alert.text.as_ref().unwrap().contains("turn can't end"));
    assert_eq!(
        alert.rows,
        [AlertRow {
            subject: AlertSubject::Settlement(town.unwrap()),
            note: Some("in the dark".to_string()),
            figure: Some(AlertFigure::Change(-i64::from(DRAWN))),
        }]
    );
}

#[test]
fn test_population_is_full_once_every_home_is_taken() {
    let mut full = Vec::new();
    let world = world(50, |gate, nation| {
        settle(gate, nation, 1, HOUSED - 1);
        full.push((settle(gate, nation, 4, HOUSED), HOUSED));
        // more of them than it houses
        full.push((settle(gate, nation, 7, HOUSED + 5), HOUSED + 5));
        settle(gate, nation, 10, 0);
    });
    assert_eq!(
        alerts(&world),
        [Alert {
            id: "alerts/default/alerts/population_full".to_string(),
            level: AlertLevel::Warning,
            icon: "population".to_string(),
            title: "Population full".to_string(),
            figure: Some("2 settlements".to_string()),
            text: Some("Nobody more can move in: every home is taken.".to_string()),
            rows: full
                .iter()
                .map(|&(town, people)| AlertRow {
                    subject: AlertSubject::Settlement(town),
                    note: None,
                    figure: Some(AlertFigure::Amount {
                        value: i64::from(people),
                        of: Some(i64::from(HOUSED)),
                    }),
                })
                .collect(),
            opens: full
                .iter()
                .map(|&(settlement, _)| AlertPlace::Settlement {
                    settlement,
                    page: SettlementPage::People,
                })
                .collect(),
        }]
    );
}

/// The combat of these tests: an attack at even odds takes what `lost` says off the defender, and nothing
/// off the attacker, which always clears the tile when `falls_back`.
fn fighting(lost: u8, falls_back: bool) -> CombatRules {
    CombatRules {
        swing: [0, 0, 100, 0, 0],
        attacker_loses: ByOdds::default(),
        defender_loses: ByOdds([lost; 13]),
        defender_suppressed: ByOdds([2; 13]),
        falls_back: ByOdds([if falls_back { 100 } else { 0 }; 13]),
        overruns: ByOdds::default(),
        cover: Cover::default(),
        armor: Armor::default(),
        pack: 0,
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 9,
            suppressed: 9,
            losing: 9,
            loses: 1,
        },
    }
}

/// A world where a rival attacked, in turn, each of the player's divisions, of `companies`, and the player's
/// turn has begun.
fn attacked(rules: CombatRules, companies: u8, divisions: i16) -> ((World, NationId), Vec<UnitId>) {
    let mut ours = Vec::new();
    let mut world = world(5, |_, _| {});
    let (state, nation) = (&mut world.0, world.1);
    let template = || {
        UnitTemplate::new(
            SimulationID::new_abstract_id("infantry"),
            "infantry_division".to_string(),
            2,
            2,
            companies,
            Recovery::All,
        )
        .fighting(1, 1)
    };
    state.register_unit_template(template());
    state.set_combat_rules(rules, 1);
    let rival = state.register_nation(Nation::new(
        SimulationID::new_abstract_id("rival"),
        "Rival".to_string(),
    ));
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(state, &mut changes);
    let mut events = EventBuffer::new();
    for row in 0..divisions {
        let mut unit = Unit::recruit(&template(), rival, at(5, 3 * row + 1));
        unit.start_turn(4);
        let rival = gate.insert_unit(unit);
        let ours_here = gate.insert_unit(Unit::recruit(&template(), nation, at(4, 3 * row + 1)));
        combat::attack(&mut gate, rival, ours_here, &mut events).expect("nothing keeps it from it");
        ours.push(ours_here);
    }
    military::begin_turn(&mut gate, nation, &mut events);
    (world, ours)
}

#[test]
fn test_a_nation_that_researches_nothing_is_told_what_it_could() {
    let technology = |name: &str, tier: u8, needs: &[&str], cost: u32| Technology {
        id: SimulationID::new_abstract_id(name),
        name: name.to_string(),
        tier,
        needs: needs
            .iter()
            .map(|need| SimulationID::new_abstract_id(need))
            .collect(),
        cost,
        unlocks: Vec::new(),
        effects: Default::default(),
    };
    let technologies = Technologies::new(vec![
        technology("Census", 1, &[], 5),
        technology("Irrigation", 1, &[], 4),
        technology("Optics", 1, &[], 1),
        technology("Computing", 2, &["Census"], 1),
    ]);
    // a hundred people make a tenth of a point a turn
    let mut world = world(50, |gate, nation| {
        settle(gate, nation, 1, 100);
        settle(gate, nation, 4, 400);
    });
    let told = |world: &(World, NationId)| {
        let mut alerts = alerts(world).into_iter();
        alerts.find(|alert| alert.icon == "research")
    };
    assert_eq!(told(&world), None, "a scenario without research");

    world.0.set_technologies(technologies.unwrap());
    assert_eq!(
        told(&world),
        Some(Alert {
            id: "alerts/default/alerts/research".to_string(),
            level: AlertLevel::Warning,
            icon: "research".to_string(),
            title: "Nothing is being researched".to_string(),
            figure: Some("0.5 points a turn lost".to_string()),
            text: Some(
                "What the nation makes goes to nothing until a technology is picked.".to_string()
            ),
            rows: [("Optics", 2), ("Irrigation", 8), ("Census", 10)]
                .map(|(name, turns)| AlertRow {
                    subject: AlertSubject::Text(name.to_string()),
                    note: Some(format!("{turns} turns")),
                    figure: None,
                })
                .into(),
            opens: vec![AlertPlace::Panel(AlertPanel::Research)],
        })
    );

    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world.0, &mut changes);
    let research = gate.nation_mut(world.1).unwrap().research_mut();
    research.follow(vec![SimulationID::new_abstract_id("Optics")]);
    assert_eq!(told(&world), None);
}

#[test]
fn test_divisions_attacked_since_the_last_turn_are_told_of_one_by_one() {
    let (world, ours) = attacked(fighting(1, false), 4, 2);
    let row = |row| AlertRow {
        subject: AlertSubject::Division {
            kind: "infantry_division".to_string(),
            tile: at(4, row),
        },
        note: Some("1 company lost, held".to_string()),
        figure: None,
    };
    assert_eq!(
        alerts(&world),
        [Alert {
            id: "alerts/default/alerts/attacked".to_string(),
            level: AlertLevel::Critical,
            icon: "attack".to_string(),
            title: "Divisions attacked".to_string(),
            figure: Some("2".to_string()),
            text: None,
            rows: vec![row(1), row(4)],
            opens: ours.iter().map(|&unit| AlertPlace::Unit(unit)).collect(),
        }]
    );

    // and no longer, once another turn began without any
    let (mut world, nation) = world;
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    military::begin_turn(&mut gate, nation, &mut EventBuffer::new());
    assert_eq!(alerts(&(world, nation)), []);
}

#[test]
fn test_what_an_attack_came_to_is_told_in_a_few_words() {
    let told = |rules, companies| {
        let (world, _) = attacked(rules, companies, 1);
        let [alert] = alerts(&world).try_into().expect("one alert");
        let [row] = alert.rows.try_into().expect("one division");
        (alert.title, alert.figure, row.note, alert.opens.len())
    };
    let one = || "Division attacked".to_string();
    let note = |note: &str| Some(note.to_string());
    assert_eq!(
        told(fighting(0, false), 4),
        (one(), note("1"), note("2 suppressed, held"), 1)
    );
    assert_eq!(
        told(fighting(2, true), 4),
        (one(), note("1"), note("2 companies lost, fell back"), 1)
    );
    // there is nowhere to go for one that is no more
    assert_eq!(
        told(fighting(4, true), 4),
        (one(), note("1 destroyed"), note("destroyed"), 0)
    );
}

/// Whatever is taken is left as it was.
#[derive(Debug)]
struct Unscathed;

impl ConquestRules for Unscathed {
    fn aftermath(&self, _: &TakenSettlement) -> Result<Aftermath, String> {
        Ok(Aftermath {
            leaving: 0,
            buildings: BuildingsFate::Kept,
        })
    }
}

#[test]
fn test_a_settlement_lost_is_told_of_for_a_turn_and_no_longer_than_it_is_lost() {
    let (mut world, nation) = world(20, |world, nation| {
        for (name, col) in [("Landfall", 2), ("Northgate", 6)] {
            let seat = Settlement::found(name.to_string(), nation, at(col, 4));
            let seat = world.insert_settlement(seat);
            world.set_population(seat, 10);
        }
    });
    world.set_combat_rules(fighting(1, false), 7);
    world.set_conquest_rules(Box::new(Unscathed));
    let rival = world.register_nation(Nation::new(
        SimulationID::new_abstract_id("rival"),
        "Rival".to_string(),
    ));
    let stand_on = |world: &mut World, owner, tile| {
        let id = SimulationID::new_abstract_id("infantry");
        let infantry = UnitTemplate::new(id, "infantry".to_string(), 2, 2, 8, Recovery::All);
        let unit = Unit::recruit(&infantry, owner, tile);
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        let unit = gate.insert_unit(unit);
        conquest::take_ground(&mut gate, unit, &mut EventBuffer::new());
        gate.remove_unit(unit);
    };
    let begin_turn = |world: &mut World| {
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(world, &mut changes);
        military::begin_turn(&mut gate, nation, &mut EventBuffer::new());
    };

    stand_on(&mut world, rival, at(2, 4));
    stand_on(&mut world, rival, at(6, 4));
    let world = (world, nation);
    assert_eq!(alerts(&world), [], "told as its turn begins");
    let (mut world, _) = world;
    begin_turn(&mut world);
    let lost = |names: &[(&str, i16)]| Alert {
        id: "alerts/default/alerts/settlement_lost".to_string(),
        level: AlertLevel::Critical,
        icon: "settlement".to_string(),
        title: if names.len() == 1 {
            "Settlement lost"
        } else {
            "Settlements lost"
        }
        .to_string(),
        figure: Some(names.len().to_string()),
        text: None,
        rows: names
            .iter()
            .map(|(name, _)| AlertRow {
                subject: AlertSubject::Text(name.to_string()),
                note: None,
                figure: None,
            })
            .collect(),
        opens: names
            .iter()
            .map(|&(_, col)| AlertPlace::Tile(at(col, 4)))
            .collect(),
    };
    let told = (world, nation);
    assert_eq!(alerts(&told), [lost(&[("Landfall", 2), ("Northgate", 6)])]);

    // one is taken back
    let (mut world, _) = told;
    stand_on(&mut world, nation, at(2, 4));
    let told = (world, nation);
    assert_eq!(alerts(&told), [lost(&[("Northgate", 6)])]);
    let (mut world, _) = told;
    begin_turn(&mut world);
    assert_eq!(alerts(&(world, nation)), []);
}

#[test]
fn test_an_alert_may_say_no_more_than_what_it_is() {
    let report = raise(r#"#{ id: "idle", level: "notice", icon: "movement", title: "Idle" }"#);
    assert_eq!(report.log, Vec::<String>::new());
    assert_eq!(
        report.alerts,
        [Alert {
            id: "probe/idle".to_string(),
            level: AlertLevel::Notice,
            icon: "movement".to_string(),
            title: "Idle".to_string(),
            figure: None,
            text: None,
            rows: vec![],
            opens: vec![],
        }]
    );
}

#[test]
fn test_an_alert_written_wrong_is_refused_with_why() {
    let with = |fields: &str| {
        format!(r#"#{{ id: "odd", level: "notice", icon: "x", title: "Odd", {fields} }}"#)
    };
    for (alert, reason) in [
        (r#"#{ level: "notice" }"#.to_string(), "an alert needs `id`"),
        (r#"#{ id: "odd" }"#.to_string(), "alert `odd` needs `level`"),
        (
            r#"#{ id: "odd", level: "urgent", icon: "x", title: "Odd" }"#.to_string(),
            "alert `odd` has no level `urgent`; it takes critical, warning, notice",
        ),
        (
            with("colour: 3"),
            "alert `odd` has no `colour`; it takes id",
        ),
        (with("rows: 3"), "alert `odd`'s `rows` must be a list"),
        (
            with("rows: [#{ value: 3 }]"),
            "a row of alert `odd` takes one of `settlement`, `building`, `division` and `label`",
        ),
        (
            with(r#"rows: [#{ label: "A", building: 1 }]"#),
            "a row of alert `odd` takes one of `settlement`, `building`, `division` and `label`",
        ),
        (
            with(r#"rows: [#{ label: "A", value: 3, change: 1 }]"#),
            "a row of alert `odd` takes a `value`",
        ),
        (
            with(r#"rows: [#{ division: "infantry_division" }]"#),
            "a row of alert `odd` needs `tile`",
        ),
        (
            with(r#"rows: [#{ label: "A", tile: axial(1, 1) }]"#),
            "a row of alert `odd` takes a `tile` for a `division` only",
        ),
        (
            with("opens: [#{ unit: 1, page: \"people\" }]"),
            "a place alert `odd` opens is a `panel`, a `unit`, a `tile`, or a `settlement` and its `page`",
        ),
        (
            with("rows: [#{ settlement: -1 }]"),
            "-1 is not a settlement ID",
        ),
        (
            with(r#"opens: [#{ panel: "attic" }]"#),
            "a place alert `odd` opens has no panel `attic`; it takes electricity",
        ),
        (
            with(r#"opens: [#{ settlement: 1, page: "attic" }]"#),
            "a place alert `odd` opens has no page `attic`; it takes districts, balance, people",
        ),
        (
            with("opens: [#{ settlement: 1 }]"),
            "a place alert `odd` opens is a `panel`, a `unit`, a `tile`, or a `settlement` and its `page`",
        ),
    ] {
        let report = raise(&alert);
        assert_eq!(report.alerts, [], "{alert}");
        let [line] = report.log.as_slice() else {
            panic!("{alert}: one error, got {:?}", report.log);
        };
        assert!(line.starts_with("script `probe` failed: "), "{line}");
        assert!(line.contains(reason), "{line}\nrather than\n{reason}");
    }
}

#[test]
fn test_a_script_that_fails_takes_nothing_down_with_it() {
    let notice =
        |id: &str| format!(r#"#{{ id: "{id}", level: "notice", icon: "x", title: "{id}" }}"#);
    let failing = format!(
        r#"fn alerts(view, alerts) {{
            print(`${{view.settlements.len()}} settlements`);
            alerts.raise({a});
            alerts.raise({a});
            alerts.raise({b});
        }}"#,
        a = notice("a"),
        b = notice("b")
    );
    let other = format!(
        "fn alerts(view, alerts) {{ alerts.raise({}); }}",
        notice("a")
    );
    let report = raised_by(
        &[script("failing", &failing), script("other", &other)],
        &world(0, |_, _| {}),
    );
    let ids: Vec<&str> = report
        .alerts
        .iter()
        .map(|alert| alert.id.as_str())
        .collect();
    assert_eq!(ids, ["failing/a", "other/a"], "each by the script it is of");
    assert_eq!(report.log[0], "failing: 0 settlements");
    assert!(
        report.log[1].contains("alert `a` is raised twice"),
        "{:?}",
        report.log
    );
    assert_eq!(report.log.len(), 2);
}

#[test]
fn test_a_script_that_never_ends_is_stopped_once_and_for_all() {
    let endless = r#"fn alerts(view, alerts) {
        alerts.raise(#{ id: "a", level: "notice", icon: "x", title: "A" });
        loop {}
    }"#;
    let limits = ScriptLimits {
        runaway_operations: 10_000,
    };
    let scripts = ScriptEngine::load_with(
        &with_modules([script("endless", endless), default_alerts()]),
        limits,
    )
    .unwrap()
    .into_alerts();
    let (world, nation) = world(DRAWN, |gate, nation| {
        settle(gate, nation, 3, 10);
    });
    let view = NationView::new(&world, nation);

    let report = scripts.raise(&view);
    let ids: Vec<&str> = report
        .alerts
        .iter()
        .map(|alert| alert.id.as_str())
        .collect();
    assert_eq!(ids, ["endless/a", "alerts/default/alerts/electricity"]);
    assert_eq!(report.log.len(), 1, "{:?}", report.log);
    assert!(report.log[0].contains("endless loop"), "{:?}", report.log);

    let report = scripts.raise(&view);
    assert_eq!(report.log, Vec::<String>::new(), "it is not run again");
    assert_eq!(report.alerts.len(), 1);
}

#[test]
fn test_an_alerts_script_is_not_shown_the_map() {
    for asked in [
        "view.terrain(offset(1, 1))",
        "view.visibility(offset(1, 1))",
        "view.vegetation(offset(1, 1))",
        "view.owner(offset(1, 1))",
        "view.supplied(offset(1, 1))",
        "view.entry_cost(offset(1, 1))",
        "view.supply",
        "view.territory",
        "view.outpost_sites",
        "view.step_cost(offset(1, 1), offset(2, 1))",
        "view.road_to(offset(1, 1), offset(2, 1))",
        "view.reachable(0)",
        "view.path_to(0, offset(1, 1))",
    ] {
        let source = format!("fn alerts(view, alerts) {{ let asked = {asked}; }}");
        let report = raised_by(&[script("probe", &source)], &world(0, |_, _| {}));
        assert!(
            report.log.len() == 1 && report.log[0].contains("is not shown the map"),
            "{asked}: {:?}",
            report.log
        );
    }
}

#[test]
fn test_alerts_scripts_are_told_apart_by_their_names() {
    let idle = "fn alerts(view, alerts) {}";
    assert!(ScriptEngine::load(&[script("a", idle), script("b", idle)]).is_ok());
    let Err(error) = ScriptEngine::load(&[script("a", idle), script("a", idle)]) else {
        panic!("two scripts of a name must be refused");
    };
    assert_eq!(
        error,
        ScriptError::Duplicate {
            script: "a".to_string(),
            kind: ScriptKind::Alerts,
        }
    );
    assert_eq!(error.to_string(), "two alerts scripts are named `a`");
    let Err(ScriptError::MissingHook { hook, .. }) =
        ScriptEngine::load(&[script("a", "fn alerts(view) {}")])
    else {
        panic!("an alerts script must declare its hook");
    };
    assert_eq!(hook, "alerts(view, alerts)");
}

#[test]
fn test_what_stands_beside_an_outpost_is_told_like_any_other_building() {
    let mut lines = 0;
    for (made, drawn) in [(0, 0), (0, 3)] {
        let mut world = world(DRAWN, |gate, nation| {
            settle(gate, nation, 3, 10);
            let id = SimulationID::new_abstract_id;
            let mut depot = Building::order(id("depot"), nation, Seat::Alone, at(8, 5), 1);
            depot.advance_works();
            let depot = gate.insert_building(depot);
            let shed = Building::order(id("shed"), nation, Seat::Beside(depot), at(9, 5), 2);
            gate.insert_building(shed);
        });
        let depot = SimulationID::new_abstract_id("depot");
        world
            .0
            .register_building_template(on_the_grid("depot", &[(0, 0)]));
        world
            .0
            .register_building_template(on_the_grid("shed", &[(made, drawn)]).beside(depot));
        // `alerts` fails on an error of the script's
        let raised = alerts(&world);
        lines += raised.iter().map(|alert| alert.rows.len()).sum::<usize>();
    }
    assert_eq!(lines, 1, "the electricity the second will draw");
}

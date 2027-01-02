use super::{Consequence, carry_out, check, foresee, told};
use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        journal::TurnChanges,
        rng::{GameRng, RngPurpose},
        state::{World, WorldMut},
    },
    hex_map::{
        HexMap, HexMapStorage, coordinates::OffsetCoords, shape::RectangularHexMapShape,
        terrain::TerrainKind, tile::HexMapTile,
    },
    simulation::{
        effects::{Effects, Figure, Modifier, Stat},
        ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        incidents::Subject,
        memory::Plain,
        military::{Unit, UnitTemplate},
        nations::Nation,
        people::rules::PeopleRules,
        research::{Technologies, Technology},
        resources::{Resource, ResourceDataStore},
        settlements::Settlement,
        storage::Storage,
        strength::{Damage, Recovery},
    },
};

const GUARD: &str = "guard";

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

/// A nation with 100 credits and 30 oil out of 50, a town of 1,000 people on (4, 4), a guard of 4 companies that
/// lost 1, and 10 points still to give to what it researches; and another nation with a town.
struct Realm {
    world: World,
    changes: TurnChanges,
    nation: NationId,
    town: SettlementId,
    guard: UnitId,
    /// The other's.
    foreign: SettlementId,
}

impl Realm {
    fn new() -> Self {
        let shape = RectangularHexMapShape::new(12, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.paint_terrain(&vec![TerrainKind::Flat; shape.tiles_count()]);
        world.set_storage([(Resource::Oil, 50)].into());
        world.set_people_rules(PeopleRules::default());
        let guard = UnitTemplate::new(named(GUARD), GUARD.to_string(), 2, 2, 4, Recovery::All);
        world.register_unit_template(guard.clone());
        let technology = Technology {
            id: named("roads"),
            name: "Roads".to_string(),
            tier: 1,
            needs: Vec::new(),
            cost: 10,
            unlocks: Vec::new(),
            effects: Effects::default(),
        };
        world.set_technologies(Technologies::new(vec![technology]).unwrap());
        let [nation, other] = ["First", "Second"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let [town, foreign] = [(nation, 4), (other, 9)].map(|(owner, col)| {
            let at = OffsetCoords::new(col, 4).into();
            gate.insert_settlement(Settlement::found(format!("Town {col}"), owner, at))
        });
        gate.set_population(town, 1_000);
        let holder = gate.nation_mut(nation).unwrap();
        holder.resources_mut().replenish(Resource::Credits, 100);
        holder.resources_mut().replenish(Resource::Oil, 30);
        holder.research_mut().follow(vec![named("roads")]);
        let mut unit = Unit::recruit(&guard, nation, OffsetCoords::new(1, 1).into());
        unit.strength_mut().take(Damage {
            lost: 1,
            ..Damage::default()
        });
        let guard = gate.insert_unit(unit);
        Self {
            world,
            changes,
            nation,
            town,
            guard,
            foreign,
        }
    }

    fn held(&self, resource: Resource) -> u32 {
        let nation = self.world.nations().get(self.nation).unwrap();
        nation.resources().quantity_of(resource)
    }

    fn people(&self) -> u32 {
        let town = self.world.settlements().get(self.town).unwrap();
        self.world.population_of(town)
    }

    fn foresee(&self, list: &[Consequence]) -> Vec<Consequence> {
        foresee(&self.world, self.nation, &Storage::new(), list)
    }

    /// Carry out a list as it is foreseen. Returns what came of it, and what was told of it.
    fn carry_out(
        &mut self,
        list: &[Consequence],
        rng: &mut GameRng,
    ) -> (Vec<Consequence>, Vec<GameEvent>) {
        let foreseen = self.foresee(list);
        let mut events = EventBuffer::new();
        let mut gate = WorldMut::new(&mut self.world, &mut self.changes);
        let came = carry_out(&mut gate, self.nation, "A day", &foreseen, rng, &mut events);
        (came, events.drain())
    }
}

fn rng() -> GameRng {
    GameRng::new(7, RngPurpose::Economy)
}

fn people(settlement: SettlementId, change: Modifier) -> Consequence {
    Consequence::People { settlement, change }
}

#[test]
fn test_what_is_foreseen_is_what_there_is_room_for_and_what_there_is_to_lose() {
    let realm = Realm::new();
    let lose = |resource, amount| Consequence::Lose { resource, amount };
    let asked = [
        Consequence::gain(Resource::Oil, 15),
        Consequence::gain(Resource::Oil, 15),
        lose(Resource::Credits, 70),
        lose(Resource::Credits, 70),
        lose(Resource::Credits, 70),
        Consequence::Research {
            points: 25,
            lost: 0,
        },
    ];
    let gained = |amount, lost| Consequence::Gain {
        resource: Resource::Oil,
        amount,
        lost,
    };
    let foreseen = realm.foresee(&asked);
    assert_eq!(
        foreseen,
        [
            gained(15, 0),
            gained(5, 10),
            lose(Resource::Credits, 70),
            // what the first left
            lose(Resource::Credits, 30),
            Consequence::Research {
                points: 10,
                lost: 15
            },
        ]
    );
    assert_eq!(realm.foresee(&foreseen), foreseen, "nothing more to say");

    // what is paid for it makes room, and leaves less to lose
    let cost = [(Resource::Oil, 30), (Resource::Credits, 60)].into();
    assert_eq!(
        foresee(&realm.world, realm.nation, &cost, &asked)[..3],
        [gained(15, 0), gained(15, 0), lose(Resource::Credits, 40)]
    );
}

#[test]
fn test_people_are_counted_one_change_after_the_other_and_someone_stays() {
    let mut realm = Realm::new();
    let town = realm.town;
    let asked = [
        people(town, Modifier::percent(-10)),
        people(town, Modifier::percent(-10)),
        people(town, Modifier::units(50)),
    ];
    let foreseen = [-100, -90, 50].map(|change| people(town, Modifier::units(change)));
    assert_eq!(realm.foresee(&asked), foreseen);
    assert_eq!(realm.carry_out(&asked, &mut rng()).0, foreseen);
    assert_eq!(realm.people(), 860);
    let all = [people(town, Modifier::percent(-100))];
    assert_eq!(realm.foresee(&all), [people(town, Modifier::units(-859))]);
}

#[test]
fn test_what_is_foreseen_is_what_is_done() {
    let mut realm = Realm::new();
    let guard = realm.guard;
    let list = [
        Consequence::gain(Resource::Oil, 50),
        Consequence::Lose {
            resource: Resource::Credits,
            amount: 40,
        },
        Consequence::Companies {
            unit: guard,
            change: 3,
        },
        Consequence::Unit {
            template: named(GUARD),
            settlement: realm.town,
        },
        Consequence::Research {
            points: 12,
            lost: 0,
        },
        Consequence::Remember {
            name: "seen".to_string(),
            value: Plain::Flag(true),
        },
        Consequence::Nothing,
    ];
    let foreseen = realm.foresee(&list);
    let (came, events) = realm.carry_out(&list, &mut rng());
    assert_eq!(came, foreseen);
    assert_eq!(realm.held(Resource::Oil), 50);
    assert_eq!(realm.held(Resource::Credits), 60);
    let strength = realm.world.units().get(guard).unwrap().strength();
    assert_eq!((strength.lost(), strength.suppressed()), (0, 1));
    let raised: Vec<UnitId> = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::UnitRaised { unit, .. } => Some(*unit),
            _ => None,
        })
        .collect();
    let [raised] = raised[..] else {
        panic!("one unit came, and not {raised:?}");
    };
    let raised = realm.world.units().get(raised).unwrap();
    let seat = realm.world.settlements().get(realm.town).unwrap();
    assert_eq!(raised.position(), seat.position(), "there is room there");
    let holder = realm.world.nations().get(realm.nation).unwrap();
    assert!(holder.research().knows(&named("roads")));
    assert_eq!(holder.research().lost(), Figure::default(), "no turn's");
    assert_eq!(
        holder.incidents().memory().all().get("seen"),
        Some(&Plain::Flag(true))
    );
}

#[test]
fn test_a_unit_loses_its_last_company_and_is_gone() {
    let mut realm = Realm::new();
    let list = [Consequence::Companies {
        unit: realm.guard,
        change: -8,
    }];
    let (came, events) = realm.carry_out(&list, &mut rng());
    assert_eq!(
        came,
        [Consequence::Companies {
            unit: realm.guard,
            change: -3
        }]
    );
    assert!(!realm.world.units().contains(realm.guard));
    assert!(matches!(events[..], [GameEvent::UnitDestroyed { .. }]));
    assert_eq!(realm.foresee(&list), [], "there is none left to lose any");
}

#[test]
fn test_what_an_event_leaves_moves_figures_for_as_long_as_it_says() {
    let mut realm = Realm::new();
    let (nation, town) = (realm.nation, realm.town);
    let taxes = |percent| -> Effects {
        [(Stat::Taxes, Modifier::percent(percent))]
            .into_iter()
            .collect()
    };
    let lasting = |settlement, turns, percent| Consequence::Lasting {
        settlement,
        turns,
        effects: taxes(percent),
    };
    realm.carry_out(
        &[lasting(Some(town), 2, 10), lasting(None, 3, 5)],
        &mut rng(),
    );
    let on = |realm: &Realm| {
        let town = realm.world.effects_on(town).on(Stat::Taxes).percent;
        let across = realm.world.effects_across(nation).on(Stat::Taxes).percent;
        (town, across)
    };
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(on(&realm));
        let turn = realm.world.turn();
        let mut gate = WorldMut::new(&mut realm.world, &mut realm.changes);
        let incidents = gate.nation_mut(nation).unwrap().incidents_mut();
        incidents.end_lasting(turn);
        gate.advance_turn();
    }
    assert_eq!(seen, [(15, 5), (15, 5), (5, 5), (0, 0)]);
    assert_eq!(realm.world.effects_on(realm.foreign), Effects::default());
}

#[test]
fn test_a_chance_is_shown_whole_and_comes_to_one_side_of_it() {
    let mut realm = Realm::new();
    let chance = Consequence::Chance {
        percent: 30,
        then: vec![Consequence::Lose {
            resource: Resource::Credits,
            amount: 500,
        }],
        otherwise: vec![Consequence::Unknown(vec![Consequence::gain(
            Resource::Water,
            1,
        )])],
    };
    let list = [chance];
    let Consequence::Chance { then, .. } = &realm.foresee(&list)[0] else {
        panic!("a chance stays one");
    };
    assert_eq!(
        *then,
        [Consequence::Lose {
            resource: Resource::Credits,
            amount: 100
        }]
    );
    let mut rng = rng();
    let mut lost = 0;
    for _ in 0..1_000 {
        let (came, _) = realm.carry_out(&list, &mut rng);
        match came[..] {
            [Consequence::Lose { amount, .. }] => {
                lost += 1;
                let mut gate = WorldMut::new(&mut realm.world, &mut realm.changes);
                let holder = gate.nation_mut(realm.nation).unwrap();
                holder.resources_mut().replenish(Resource::Credits, amount);
            }
            [Consequence::Gain { .. }] => {}
            _ => panic!("one or the other, and not {came:?}"),
        }
    }
    assert!((260..340).contains(&lost), "{lost} out of 1,000");
    assert_eq!(realm.held(Resource::Water), 1_000 - lost);
}

#[test]
fn test_what_is_told_keeps_the_secrets_and_leaves_nothing_unsaid() {
    let secret = Consequence::Remember {
        name: "dug".to_string(),
        value: Plain::Flag(true),
    };
    let lose = Consequence::Lose {
        resource: Resource::Credits,
        amount: 5,
    };
    let chance = |then, otherwise| Consequence::Chance {
        percent: 40,
        then,
        otherwise,
    };
    let list = [
        secret.clone(),
        chance(vec![lose.clone(), secret.clone()], vec![secret.clone()]),
        Consequence::Unknown(vec![lose.clone()]),
    ];
    assert_eq!(
        told(&list),
        [
            chance(vec![lose], vec![Consequence::Nothing]),
            Consequence::Unknown(Vec::new())
        ]
    );
    assert_eq!(told(&[secret]), [Consequence::Nothing]);
}

#[test]
fn test_what_follows_is_expected_on_its_turn() {
    let mut realm = Realm::new();
    let town = Subject::Settlement(realm.town);
    let follow = |turns| Consequence::Follow {
        incident: named("riot"),
        turns,
        subject: town,
    };
    realm.carry_out(&[follow(5), follow(0)], &mut rng());
    let holder = realm.world.nations().get(realm.nation).unwrap();
    let turns: Vec<u32> = holder
        .incidents()
        .expected()
        .iter()
        .map(|it| it.turn)
        .collect();
    assert_eq!(turns, [6, 2], "counted from turn 1, and never on the same");
}

#[test]
fn test_a_list_names_only_what_its_nation_has() {
    let realm = Realm::new();
    let refusal = |consequence: Consequence| {
        let wrapped = [Consequence::Unknown(vec![consequence.clone()])];
        let refused = check(&realm.world, realm.nation, &wrapped).expect_err("must be refused");
        (refused, realm.foresee(&[consequence]))
    };
    let (refused, foreseen) = refusal(people(realm.foreign, Modifier::units(1)));
    assert_eq!(refused, "settlement 1 is none of its nation's");
    assert_eq!(foreseen, []);
    let (refused, foreseen) = refusal(Consequence::Companies {
        unit: UnitId::from_index(40),
        change: 1,
    });
    assert_eq!(refused, "unit 40 is none of its nation's");
    assert_eq!(foreseen, []);
    let (refused, _) = refusal(Consequence::gain(Resource::Electricity, 1));
    assert_eq!(
        refused,
        "electricity is never in stock, to be gained or lost"
    );
    let (refused, foreseen) = refusal(Consequence::Unit {
        template: named("dragon"),
        settlement: realm.town,
    });
    assert_eq!(refused, "there is no unit template `dragon`");
    assert_eq!(foreseen.len(), 1, "a slip is refused where it is made");
    assert_eq!(
        check(
            &realm.world,
            realm.nation,
            &[people(realm.town, Modifier::units(1)), Consequence::Nothing]
        ),
        Ok(())
    );
}

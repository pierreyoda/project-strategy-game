use std::{collections::BTreeMap, fmt};

use super::{AnswerRefusal, run_incidents};
use crate::{
    game::{
        GameTurnScalar,
        ai::NationView,
        commands::{CommandRejection, GameCommand},
        events::{EventBuffer, GameEvent},
        journal::TurnChanges,
        session::{GameSession, LoggedCommand, TurnRefusal, fill_with_stub_ai},
        state::{World, WorldMut},
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{
        HexMap, HexMapStorage, coordinates::OffsetCoords, shape::RectangularHexMapShape,
        terrain::TerrainKind, tile::HexMapTile,
    },
    simulation::{
        effects::{Effects, Figure, Modifier, Stat},
        ids::{EntityIndex, NationId, SettlementId, SimulationID},
        incidents::{
            Subject,
            consequences::Consequence,
            table::{
                Choice, Coming, Happening, HappeningKind, Incident, IncidentPace, IncidentRules,
                IncidentTable, Scene, SharedClock, SubjectKind, Timing,
            },
        },
        nations::Nation,
        people::rules::PeopleRules,
        resources::{Resource, ResourceDataStore},
        settlements::Settlement,
    },
};

/// The turn, the event and what it is about.
type When = fn(GameTurnScalar, &str, Subject) -> Result<Timing, String>;
type What = fn(&str, Subject) -> Result<Scene, String>;

/// Rules that say what a test has them say.
struct Told {
    when: When,
    what: What,
}

impl fmt::Debug for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Told")
    }
}

impl IncidentRules for Told {
    fn timings(
        &self,
        view: &NationView<'_>,
        asked: &[(&Incident, Subject)],
    ) -> Vec<Result<Timing, String>> {
        let asked = asked.iter();
        asked
            .map(|(incident, subject)| (self.when)(view.turn(), incident.id.name(), *subject))
            .collect()
    }

    fn scene(
        &self,
        _view: &NationView<'_>,
        incident: &Incident,
        subject: Subject,
    ) -> Result<Scene, String> {
        (self.what)(incident.id.name(), subject)
    }
}

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn choice(id: &str, does: Vec<Consequence>) -> Choice {
    Choice {
        id: id.to_string(),
        text: format!("Do {id}"),
        cost: BTreeMap::new(),
        closed: None,
        does,
    }
}

fn scene(title: &str, choices: Vec<Choice>) -> Scene {
    Scene {
        title: title.to_string(),
        text: String::new(),
        choices,
    }
}

/// An event with one option that does nothing.
fn plain(id: &str, _: Subject) -> Result<Scene, String> {
    Ok(scene(id, vec![choice("fine", vec![Consequence::Nothing])]))
}

/// As soon as the pace lets it, by its clock.
const DUE: Timing = Timing::About(Figure::whole(0));

fn incident(id: &str, coming: Coming) -> Incident {
    Incident {
        id: named(id),
        icon: "alert".to_string(),
        about: SubjectKind::Nation,
        has_trigger: coming != Coming::Called,
        coming,
        again_after: None,
    }
}

fn by_itself(id: &str) -> Incident {
    incident(id, Coming::ByItself)
}

const PACE: IncidentPace = IncidentPace {
    quiet_turns: 3,
    most_a_turn: 3,
};

/// Two nations, the first with two towns and the second with one.
struct Realm {
    world: World,
    changes: TurnChanges,
    first: NationId,
    second: NationId,
    towns: [SettlementId; 3],
}

impl Realm {
    fn new(
        all: Vec<Incident>,
        clocks: Vec<SharedClock>,
        pace: IncidentPace,
        when: When,
        what: What,
    ) -> Self {
        let shape = RectangularHexMapShape::new(14, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.paint_terrain(&vec![TerrainKind::Flat; shape.tiles_count()]);
        world.set_people_rules(PeopleRules::default());
        let table = IncidentTable::new(all, clocks, pace).expect("they hold together");
        world.set_incident_rules(table, Box::new(Told { when, what }), 11);
        let [first, second] = ["First", "Second"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let towns = [(first, 2), (first, 6), (second, 11)].map(|(owner, col)| {
            let at = OffsetCoords::new(col, 4).into();
            gate.insert_settlement(Settlement::found(format!("Town {col}"), owner, at))
        });
        Self {
            world,
            changes,
            first,
            second,
            towns,
        }
    }

    /// End a turn for the first nation, after `happened`. Returns the events it has to answer, and what was said.
    fn end_turn(&mut self, happened: &[Happening]) -> (Vec<String>, Vec<String>) {
        let mut events = EventBuffer::new();
        let mut gate = WorldMut::new(&mut self.world, &mut self.changes);
        run_incidents(&mut gate, self.first, happened, &mut events);
        gate.advance_turn();
        let said = events.drain().into_iter().filter_map(|event| match event {
            GameEvent::ControllerLog { message, .. } => Some(message),
            _ => None,
        });
        (self.waiting(), said.collect())
    }

    fn waiting(&self) -> Vec<String> {
        let holder = self.world.nations().get(self.first).unwrap();
        let waiting = holder.incidents().waiting().iter();
        waiting.map(|it| it.incident.name().to_string()).collect()
    }

    /// The turns events come on over so many, with their names.
    fn play(&mut self, turns: u32) -> Vec<(GameTurnScalar, String)> {
        let mut came = Vec::new();
        for _ in 0..turns {
            let (waiting, _) = self.end_turn(&[]);
            let turn = self.world.turn();
            came.extend(waiting.into_iter().map(|id| (turn, id)));
        }
        came
    }

    fn expect(&mut self, id: &str, subject: Subject, turn: GameTurnScalar) {
        let mut gate = WorldMut::new(&mut self.world, &mut self.changes);
        let holder = gate.nation_mut(self.first).unwrap();
        holder.incidents_mut().expect(named(id), subject, turn);
    }
}

fn on(turn: GameTurnScalar, id: &str) -> (GameTurnScalar, String) {
    (turn, id.to_string())
}

#[test]
fn test_one_event_comes_by_a_clock_at_a_time_and_quiet_turns_follow() {
    let all = ["a", "b", "c"].map(by_itself).to_vec();
    let mut realm = Realm::new(all, vec![], PACE, |_, _, _| Ok(DUE), plain);
    assert_eq!(realm.play(16), [on(2, "a"), on(6, "b"), on(10, "c")]);
}

#[test]
fn test_those_that_come_at_once_wait_for_no_quiet_turn() {
    let all = ["clock", "a", "b", "c", "d"].map(by_itself).to_vec();
    let when: When = |turn, id, _| {
        Ok(match (id, turn) {
            ("clock", _) => DUE,
            (_, 1) => Timing::Never,
            _ => Timing::Now,
        })
    };
    let mut realm = Realm::new(all, vec![], PACE, when, plain);
    let came = realm.play(5);
    assert_eq!(
        came,
        [
            on(2, "clock"),
            // no more than 3 a turn
            on(3, "a"),
            on(3, "b"),
            on(3, "c"),
            on(4, "d")
        ]
    );
}

#[test]
fn test_an_event_comes_once_or_after_so_many_turns() {
    let mut all = ["once", "again"].map(by_itself).to_vec();
    all[1].again_after = Some(4);
    let mut realm = Realm::new(all, vec![], PACE, |_, _, _| Ok(Timing::Now), plain);
    assert_eq!(
        realm.play(10),
        [
            on(2, "once"),
            on(2, "again"),
            on(6, "again"),
            on(10, "again")
        ]
    );
}

#[test]
fn test_a_clock_that_rang_waits_until_its_event_can_come() {
    let when: When = |turn, _, _| {
        Ok(match turn {
            1 | 2 => DUE,
            // it rang while another was due, and makes no sense for now
            3..=8 => Timing::Never,
            _ => Timing::About(Figure::whole(1_000)),
        })
    };
    let all = ["a", "b"].map(by_itself).to_vec();
    let mut realm = Realm::new(all, vec![], PACE, when, plain);
    assert_eq!(realm.play(12), [on(2, "a"), on(10, "b")]);
}

#[test]
fn test_an_event_is_about_each_of_what_its_nation_has() {
    let mut riot = by_itself("riot");
    riot.about = SubjectKind::Settlement;
    riot.again_after = Some(1);
    let when: When = |_, _, subject| {
        // the other nation's is none of its business
        Ok(match subject {
            Subject::Settlement(town) if town.index() == 1 => Timing::Now,
            Subject::Settlement(town) if town.index() == 0 => Timing::Never,
            _ => panic!("asked about {subject:?}"),
        })
    };
    let mut realm = Realm::new(vec![riot], vec![], PACE, when, plain);
    realm.end_turn(&[]);
    let holder = realm.world.nations().get(realm.first).unwrap();
    let [riot] = holder.incidents().waiting() else {
        panic!("one of them");
    };
    assert_eq!(riot.subject, Subject::Settlement(realm.towns[1]));
}

/// Events on a clock that rings about every turn: how many times each of them came in so many turns.
fn drawn(nothing: u32, when: When, turns: u32) -> BTreeMap<String, u32> {
    let daily = Coming::Sharing(named("daily"));
    let mut all = ["fair", "town", "never"].map(|id| incident(id, daily.clone()));
    all[1].about = SubjectKind::Settlement;
    for incident in &mut all {
        incident.again_after = Some(1);
    }
    let clock = SharedClock {
        id: named("daily"),
        every: 2,
        nothing,
    };
    let pace = IncidentPace {
        quiet_turns: 0,
        most_a_turn: 1,
    };
    let mut realm = Realm::new(all.to_vec(), vec![clock], pace, when, plain);
    let mut counts = BTreeMap::new();
    for (_, id) in realm.play(turns) {
        *counts.entry(id).or_default() += 1;
    }
    counts
}

#[test]
fn test_events_on_a_shared_clock_come_by_their_weight_and_not_by_how_many_towns_there_are() {
    let when: When = |_, id, _| {
        Ok(Timing::Weight(match id {
            "fair" => 30,
            "town" => 10,
            _ => 0,
        }))
    };
    let counts = drawn(0, when, 6_000);
    // a clock of 2 turns rings on the 2nd on average
    let all: u32 = counts.values().sum();
    assert!((2_800..3_200).contains(&all), "{counts:?}");
    let share = f64::from(counts["town"]) / f64::from(all);
    assert!((0.22..0.28).contains(&share), "{counts:?}");
    assert_eq!(counts.get("never"), None);

    // nothing at all 1 time in 2
    let counts = drawn(40, when, 6_000);
    let fewer: u32 = counts.values().sum();
    assert!((1_350..1_650).contains(&fewer), "{counts:?}");
}

#[test]
fn test_a_shared_clock_waits_for_an_event_that_can_come() {
    let when: When = |turn, _, _| {
        Ok(match turn {
            ..30 => Timing::Never,
            _ => Timing::Weight(1),
        })
    };
    let daily = incident("fair", Coming::Sharing(named("daily")));
    let clock = SharedClock {
        id: named("daily"),
        every: 2,
        nothing: 0,
    };
    let mut realm = Realm::new(vec![daily], vec![clock], PACE, when, plain);
    assert_eq!(realm.play(40), [on(31, "fair")]);
}

#[test]
fn test_something_that_happened_sets_events_off() {
    let taken = Coming::After(HappeningKind::SettlementTaken);
    let mut all: Vec<Incident> = ["refugees", "likely", "unlikely", "statue"]
        .map(|id| incident(id, taken.clone()))
        .to_vec();
    all[0].about = SubjectKind::Settlement;
    all[3].has_trigger = false;
    all.push(incident(
        "lost",
        Coming::After(HappeningKind::SettlementLost),
    ));
    let when: When = |_, id, _| {
        Ok(match id {
            "refugees" => Timing::Now,
            "likely" => Timing::Chance(100),
            "unlikely" => Timing::Chance(0),
            _ => panic!("nothing set `{id}` off, or it says nothing"),
        })
    };
    let mut realm = Realm::new(all, vec![], PACE, when, plain);
    let event = GameEvent::SettlementTaken {
        nation: realm.first,
        from: realm.second,
        settlement: realm.towns[1],
        tile: 0,
        left: 0,
    };
    // twice over, and each comes once
    let happened = [Happening::of(&event), Happening::of(&event)].concat();
    assert_eq!(happened.len(), 4, "one for each of the two nations");
    let (waiting, _) = realm.end_turn(&happened);
    assert_eq!(waiting, ["refugees", "likely", "statue"]);
    let holder = realm.world.nations().get(realm.first).unwrap();
    let about = holder.incidents().waiting()[0].subject;
    assert_eq!(about, Subject::Settlement(realm.towns[1]));
}

#[test]
fn test_what_there_is_no_room_for_comes_next_turn() {
    let founded = Coming::After(HappeningKind::SettlementFounded);
    let all = ["a", "b", "c", "d", "e"].map(|id| incident(id, founded.clone()));
    let when: When = |_, _, _| Ok(Timing::Now);
    let mut realm = Realm::new(all.to_vec(), vec![], PACE, when, plain);
    let founded = [Happening {
        nation: realm.first,
        kind: HappeningKind::SettlementFounded,
        subject: Subject::Settlement(realm.towns[0]),
    }];
    assert_eq!(realm.end_turn(&founded).0, ["a", "b", "c"]);
    // another sets off none of those that came or are to
    assert_eq!(realm.end_turn(&founded).0, ["d", "e"]);
    assert_eq!(realm.end_turn(&founded).0, [""; 0]);
}

#[test]
fn test_what_follows_comes_on_its_turn_whatever_else_does() {
    let mut riot = incident("riot", Coming::Called);
    riot.about = SubjectKind::Settlement;
    let all = vec![by_itself("clock"), riot, incident("end", Coming::Called)];
    let when: When = |_, _, _| Ok(DUE);
    let mut realm = Realm::new(all, vec![], PACE, when, plain);
    let [town, _, foreign] = realm.towns.map(Subject::Settlement);
    realm.expect("riot", town, 4);
    // as often as it is said to
    realm.expect("riot", town, 5);
    realm.expect("riot", foreign, 4);
    realm.expect("end", Subject::Nation, 3);
    assert_eq!(
        realm.play(6),
        [on(2, "clock"), on(3, "end"), on(4, "riot"), on(5, "riot")]
    );
}

#[test]
fn test_an_event_whose_script_fails_is_withdrawn_and_holds_nothing_up() {
    let all = [
        "bad_trigger",
        "wrong",
        "bad_scene",
        "no_way_out",
        "foreign",
        "good",
    ];
    let all = all.map(by_itself).to_vec();
    let when: When = |_, id, _| match id {
        "bad_trigger" => Err("line 3: no such thing".to_string()),
        "wrong" => Ok(Timing::Weight(3)),
        _ => Ok(Timing::Now),
    };
    let what: What = |id, subject| match id {
        "bad_scene" => Err("line 9: nor this".to_string()),
        "no_way_out" => {
            let mut dear = choice("pay", vec![]);
            dear.cost = [(Resource::Credits, 1)].into();
            let mut closed = choice("walk", vec![]);
            closed.closed = Some("Nobody knows how".to_string());
            Ok(scene(id, vec![dear, closed]))
        }
        "foreign" => {
            let settlement = SettlementId::from_index(2);
            let theirs = Consequence::ReplaceMayor { settlement };
            Ok(scene(id, vec![choice("coup", vec![theirs])]))
        }
        _ => plain(id, subject),
    };
    let pace = IncidentPace {
        quiet_turns: 0,
        most_a_turn: 9,
    };
    let mut realm = Realm::new(all, vec![], pace, when, what);
    let (waiting, said) = realm.end_turn(&[]);
    assert_eq!(waiting, ["good"]);
    let gone = |id: &str, why: &str| format!("event `{id}` is withdrawn from the game: {why}");
    assert_eq!(
        said,
        [
            gone("bad_trigger", "line 3: no such thing"),
            gone(
                "wrong",
                "its `trigger` can only return about(turns), now() or never()"
            ),
            gone("bad_scene", "line 9: nor this"),
            gone(
                "no_way_out",
                "none of its options is free and open to anyone"
            ),
            gone(
                "foreign",
                "its option `coup`: settlement 2 is none of its nation's"
            ),
        ]
    );
    let (waiting, said) = realm.end_turn(&[]);
    assert_eq!((waiting.len(), said.len()), (0, 0), "told once");
    // for everyone
    let mut events = EventBuffer::new();
    let mut gate = WorldMut::new(&mut realm.world, &mut realm.changes);
    run_incidents(&mut gate, realm.second, &[], &mut events);
    let holder = realm.world.nations().get(realm.second).unwrap();
    assert_eq!(holder.incidents().waiting().len(), 1);
    assert_eq!(events.len(), 1);
}

#[test]
fn test_events_that_do_not_hold_together_are_refused() {
    let refused = |all: Vec<Incident>, clocks: Vec<SharedClock>| {
        IncidentTable::new(all, clocks, PACE).expect_err("must be refused")
    };
    let clock = |id: &str, every| SharedClock {
        id: named(id),
        every,
        nothing: 0,
    };
    assert_eq!(
        refused(vec![by_itself("a"), by_itself("a")], vec![]),
        "event `a` is defined twice"
    );
    assert_eq!(
        refused(vec![by_itself("a")], vec![clock("a", 5)]),
        "event `a` is called like an event clock"
    );
    assert_eq!(
        refused(vec![], vec![clock("a", 0)]),
        "event clock `a` has to take 1 turn at least"
    );
    let daily = incident("a", Coming::Sharing(named("daily")));
    assert_eq!(
        refused(vec![daily], vec![]),
        "event `a` is on the clock `daily`, which is none the scenario defines"
    );
    let mut lost = incident("a", Coming::After(HappeningKind::SettlementLost));
    lost.about = SubjectKind::Settlement;
    assert_eq!(
        refused(vec![lost], vec![]),
        "event `a` is about a settlement, and `settlement_lost` is about none of the nation's"
    );
    let mut silent = by_itself("a");
    silent.has_trigger = false;
    assert_eq!(
        refused(vec![silent], vec![]),
        "event `a` has to say when it comes"
    );
}

/// What a game with these events is played on, the second nation being run by an AI that answers nothing.
fn session(all: Vec<Incident>, when: When, what: What) -> (GameSession, Ids) {
    let mut realm = Realm::new(all, vec![], PACE, when, what);
    for nation in [realm.first, realm.second] {
        let mut gate = WorldMut::new(&mut realm.world, &mut realm.changes);
        let holder = gate.nation_mut(nation).unwrap();
        holder.resources_mut().replenish(Resource::Credits, 100);
    }
    let ids = Ids {
        first: realm.first,
        second: realm.second,
        town: realm.towns[0],
    };
    let mut session = GameSession::new(realm.world, 11, realm.first);
    fill_with_stub_ai(&mut session);
    (session, ids)
}

/// Who and what there is in a `session`.
struct Ids {
    first: NationId,
    second: NationId,
    town: SettlementId,
}

fn end_turn(session: &mut GameSession) {
    session.begin_turn().expect("nothing holds it up");
    while !matches!(
        session.step(StepBudget::default()),
        TurnProgress::Done { .. } | TurnProgress::Idle
    ) {}
}

fn credits(session: &GameSession, nation: NationId) -> u32 {
    let holder = session.world().nations().get(nation).unwrap();
    holder.resources().quantity_of(Resource::Credits)
}

/// A tax to pay or to refuse, and something only some could do.
fn tax(id: &str, subject: Subject) -> Result<Scene, String> {
    let Subject::Settlement(settlement) = subject else {
        return plain(id, subject);
    };
    let effects: Effects = [(Stat::Taxes, Modifier::percent(50))].into_iter().collect();
    let mut pay = choice(
        "pay",
        vec![Consequence::Lasting {
            settlement: Some(settlement),
            turns: 2,
            effects,
        }],
    );
    pay.cost = [(Resource::Credits, 60)].into();
    let mut bribe = choice("bribe", vec![Consequence::Nothing]);
    bribe.closed = Some("Nobody to bribe".to_string());
    let lose = Consequence::Lose {
        resource: Resource::Credits,
        amount: 30,
    };
    let refuse = choice("refuse", vec![lose]);
    Ok(scene("A tax", vec![pay, bribe, refuse]))
}

fn taxing() -> (GameSession, Ids) {
    let mut taxed = by_itself("tax");
    taxed.about = SubjectKind::Settlement;
    session(vec![taxed], |_, _, _| Ok(Timing::Now), tax)
}

fn answer(event: u32, option: &str) -> GameCommand {
    GameCommand::AnswerEvent {
        event,
        option: option.to_string(),
    }
}

#[test]
fn test_a_turn_does_not_end_while_an_event_waits() {
    let (mut session, realm) = taxing();
    end_turn(&mut session);
    assert_eq!(
        session.begin_turn(),
        Err(TurnRefusal::EventsWaiting { events: vec![1] })
    );
    let mut refused = |event, option| session.submit(answer(event, option)).unwrap_err();
    let because = CommandRejection::AnswerRefused;
    assert_eq!(refused(2, "pay"), because(AnswerRefusal::NotWaiting));
    assert_eq!(refused(1, "flee"), because(AnswerRefusal::NoSuchOption));
    assert_eq!(
        refused(1, "bribe"),
        because(AnswerRefusal::Closed("Nobody to bribe".to_string()))
    );
    session.drain_events();

    let before = credits(&session, realm.first);
    session.submit(answer(1, "pay")).expect("it has enough");
    assert_eq!(credits(&session, realm.first), before - 60);
    let taxes = |session: &GameSession| {
        let effects = session.world().effects_on(realm.town);
        effects.on(Stat::Taxes).percent
    };
    assert_eq!(taxes(&session), 50);
    let told = session.drain_events();
    let [
        GameEvent::IncidentAnswered {
            title,
            option,
            came,
            ..
        },
    ] = &told[..]
    else {
        panic!("told of the answer alone, and not of {told:?}");
    };
    assert_eq!((title.as_str(), option.as_str()), ("A tax", "Do pay"));
    assert!(matches!(came[..], [Consequence::Lasting { .. }]));
    assert_eq!(
        session.submit(answer(1, "pay")),
        Err(because(AnswerRefusal::NotWaiting)),
        "answered once"
    );
    // it counts for the turn it was chosen in, and the one after
    end_turn(&mut session);
    assert_eq!(taxes(&session), 50);
    end_turn(&mut session);
    assert_eq!(taxes(&session), 0);
}

#[test]
fn test_an_option_is_paid_for_or_not_chosen() {
    let (mut session, realm) = taxing();
    end_turn(&mut session);
    session.write(|world| {
        let holder = world.nation_mut(realm.first).unwrap();
        let held = holder.resources().quantity_of(Resource::Credits);
        holder.resources_mut().consume(Resource::Credits, held - 20);
    });
    assert_eq!(
        session.submit(answer(1, "pay")),
        Err(CommandRejection::InsufficientResources {
            resource: Resource::Credits,
            missing: 40
        })
    );
    // less than it asks for is all it takes
    session.submit(answer(1, "refuse")).expect("free");
    assert_eq!(credits(&session, realm.first), 0);
    session.begin_turn().expect("nothing waits any more");
}

#[test]
fn test_what_an_ai_leaves_is_answered_for_it_as_an_order_of_its_own() {
    let (mut session, realm) = taxing();
    end_turn(&mut session);
    session.submit(answer(1, "refuse")).expect("free");
    session.drain_events();
    let before = credits(&session, realm.second);
    let ordered = session.command_log().len();
    end_turn(&mut session);
    assert!(credits(&session, realm.second) < before);
    assert_eq!(
        session.command_log()[ordered..],
        [LoggedCommand {
            turn: 2,
            nation: realm.second,
            command: answer(1, "refuse")
        }]
    );
    let said = session.drain_events();
    let said = said.iter().any(|event| {
        matches!(event, GameEvent::ControllerLog { nation, message, .. }
            if *nation == realm.second
                && message == "event `tax` was left without an answer: `refuse` it is")
    });
    assert!(said, "and it is told");
}

#[test]
fn test_a_game_with_events_replays_the_same() {
    let play = || {
        let mut all = ["tax", "fair", "flood"].map(by_itself).to_vec();
        all[0].about = SubjectKind::Settlement;
        for incident in &mut all {
            incident.again_after = Some(5);
        }
        let when: When = |_, _, _| Ok(Timing::About(Figure::whole(6)));
        let what: What = |id, subject| match id {
            "flood" => {
                let lose = |amount| Consequence::Lose {
                    resource: Resource::Credits,
                    amount,
                };
                let odds = Consequence::Chance {
                    percent: 50,
                    then: vec![lose(3)],
                    otherwise: vec![lose(1)],
                };
                Ok(scene(id, vec![choice("wait", vec![odds])]))
            }
            _ => tax(id, subject),
        };
        let (mut session, realm) = session(all, when, what);
        let mut told = Vec::new();
        for _ in 0..40 {
            let holder = session.world().nations().get(realm.first).unwrap();
            let waiting = holder.incidents().waiting().iter();
            let answers: Vec<GameCommand> = waiting
                .map(|it| answer(it.number, &it.scene.default_choice().unwrap().id))
                .collect();
            for answer in answers {
                session.submit(answer).expect("anyone can choose it");
            }
            end_turn(&mut session);
            told.extend(session.drain_events());
        }
        let raised = told.iter();
        let raised = raised.filter(|it| matches!(it, GameEvent::IncidentRaised { .. }));
        assert!(raised.count() > 10, "enough of them to tell");
        (told, session.command_log().to_vec())
    };
    assert_eq!(play(), play());
}

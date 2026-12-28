//! The board and the game, side by side: whatever is asked of either, on thousands of random battlefields, the
//! two answer alike.

use asterra_ai::board::Board;
use asterra_core::{
    game::{
        ai::NationView,
        commands::GameCommand,
        events::GameEvent,
        journal::TurnChanges,
        session::GameSession,
        state::{World, WorldMut},
    },
    hex_map::{
        HexMap, HexMapStorage, coordinates::CubeCoords, shape::RectangularHexMapShape,
        terrain::TerrainKind, tile::HexMapTile, vegetation::Vegetation,
    },
    simulation::{
        buildings::{Building, BuildingLevel, BuildingTemplate, Seat},
        combat::{self, Armor, ByOdds, CombatRules, Cover, Shortage},
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        ids::{NationId, SimulationID, UnitId},
        military::{Unit, UnitTemplate},
        nations::Nation,
        outposts::OutpostLevel,
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery, StrengthOutcome},
        theatre::{Theatre, Truth},
    },
};

/// Numbers with no rhyme nor reason, the same every time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: u64) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut drawn = self.0;
        drawn = (drawn ^ (drawn >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        drawn = (drawn ^ (drawn >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (drawn ^ (drawn >> 31)) % sides
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }
}

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn templates() -> [UnitTemplate; 5] {
    let of = |id: &str, companies, attack, defence| {
        let recovery = Recovery::UpTo(2);
        UnitTemplate::new(named(id), id.to_string(), 4, 3, companies, recovery)
            .fighting(attack, defence)
    };
    [
        of("infantry", 8, 2, 2),
        of("motorized", 5, 4, 3),
        of("tanks", 5, 5, 3).with_armor(),
        of("climbers", 6, 3, 2).climbing(),
        of("surveyors", 2, 0, 0),
    ]
}

fn rules() -> CombatRules {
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
        zone_companies: 3,
        shortage: Shortage {
            no_attack: 2,
            suppressed: 3,
            losing: 4,
            loses: 2,
        },
    }
}

#[derive(Debug)]
struct Kept;

impl ConquestRules for Kept {
    fn aftermath(&self, _: &TakenSettlement) -> Result<Aftermath, String> {
        Ok(Aftermath {
            leaving: 0,
            buildings: BuildingsFate::Kept,
        })
    }
}

/// A battlefield of 12 by 9: two nations with a dozen units between them, two settlements and a fort each at
/// most, on ground of every kind.
fn battlefield(dice: &mut Dice) -> (GameSession, NationId) {
    let shape = RectangularHexMapShape::new(12, 9);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let grounds = [
        TerrainKind::Flat,
        TerrainKind::Flat,
        TerrainKind::Flat,
        TerrainKind::Hills,
        TerrainKind::Hills,
        TerrainKind::Mountains,
        TerrainKind::RoughIce,
        TerrainKind::ShallowWater,
    ];
    let kinds: Vec<_> = shape.coords().map(|_| dice.one_of(&grounds)).collect();
    let grown: Vec<_> = kinds
        .iter()
        .map(|kind| match kind {
            TerrainKind::Flat | TerrainKind::Hills if dice.below(3) == 0 => Vegetation::Forest,
            _ => Vegetation::None,
        })
        .collect();
    world.paint_terrain(&kinds);
    world.paint_vegetation(&grown);
    let templates = templates();
    for template in &templates {
        world.register_unit_template(template.clone());
    }
    world.register_building_template(BuildingTemplate::new(
        named("fort"),
        "fort".to_string(),
        None,
        vec![BuildingLevel {
            cost: Default::default(),
            turns: 1,
            maintenance: Default::default(),
            production: Default::default(),
            housing: 0,
            stores: Default::default(),
            outpost: Some(OutpostLevel {
                stops_rivals: true,
                shelters: 2,
                ..OutpostLevel::default()
            }),
            sprite: "fort".to_string(),
        }],
    ));
    world.set_combat_rules(rules(), 23);
    world.set_conquest_rules(Box::new(Kept));
    world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
        supply: Some(6),
        ..SettlementLevel::default()
    }]));
    let nations = ["us", "them"]
        .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));

    let dry: Vec<CubeCoords> = shape
        .coords()
        .zip(&kinds)
        .filter(|(_, kind)| !kind.is_water())
        .map(|(coords, _)| coords)
        .collect();
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    for nation in nations {
        for name in ["Seat", "Second"] {
            let seat = dice.one_of(&dry);
            let ground = gate.world().tile(seat).unwrap().artificial();
            if ground.settlement().is_none() && ground.buildings().is_empty() {
                gate.insert_settlement(Settlement::found(name.to_string(), nation, seat));
            }
        }
        let tile = dice.one_of(&dry);
        let ground = gate.world().tile(tile).unwrap().artificial();
        if ground.settlement().is_none() && ground.buildings().is_empty() {
            let mut fort = Building::order(named("fort"), nation, Seat::Alone, tile, 1);
            fort.advance_works();
            gate.insert_building(fort);
        }
    }
    let mut taken = Vec::new();
    for unit in 0..12 {
        let tile = dice.one_of(&dry);
        if taken.contains(&tile) {
            continue;
        }
        taken.push(tile);
        let template = &templates[dice.below(5) as usize];
        let mut unit = Unit::recruit(template, nations[unit % 2], tile);
        if dice.below(2) == 0 {
            // a turn spent where it stands
            unit.start_turn(8);
        }
        let companies = u64::from(template.companies());
        let damage = Damage {
            lost: dice.below(companies) as u8,
            suppressed: dice.below(companies) as u8,
        };
        if dice.below(2) == 0 && unit.strength_mut().take(damage) == StrengthOutcome::Destroyed {
            continue;
        }
        unit.wear(dice.below(3) as u8);
        unit.set_turns_unsupplied(dice.below(8).saturating_sub(4) as u8);
        gate.insert_unit(unit);
    }
    (GameSession::new(world, 7, nations[0]), nations[0])
}

fn view(session: &GameSession, nation: NationId) -> NationView<'_> {
    NationView::new(session.world(), nation)
}

/// What is asked of a field: every attack the nation knows of, with what it comes to on average.
fn attacks(field: &impl Theatre, us: NationId) -> Vec<String> {
    let ours = field.units().filter(|(_, unit)| unit.owner() == us);
    ours.flat_map(|(unit, _)| {
        field.units().map(move |(target, _)| {
            let told = combat::weigh_up(field, unit, target);
            let blow = combat::play_out(field, unit, target);
            format!("{unit} {target} {told:?} {blow:?}")
        })
    })
    .collect()
}

fn units(field: &impl Theatre) -> Vec<(UnitId, Unit)> {
    let units = field.units();
    units.map(|(id, unit)| (id, unit.clone())).collect()
}

fn ours(session: &GameSession, us: NationId) -> Vec<UnitId> {
    view(session, us).own_units().map(|(id, _)| id).collect()
}

#[test]
fn test_a_board_answers_as_the_game_does() {
    let mut dice = Dice(1);
    let (mut fights, mut moves) = (0, 0);
    for _ in 0..2_000 {
        let (session, us) = battlefield(&mut dice);
        let known = view(&session, us).theatre();
        let board = Board::new(known);
        assert_eq!(attacks(&board, us), attacks(&known, us));
        for unit in ours(&session, us) {
            let reach = view(&session, us).reachable(unit);
            assert_eq!(board.reach(unit), reach);
            moves += reach.map_or(0, |reach| reach.tiles.len());
            // the very forecasts its player is shown
            for (target, told) in view(&session, us).targets_of(unit) {
                assert_eq!(board.forecast(unit, target), told.map(Some));
                fights += 1;
            }
        }
    }
    assert!(fights > 2_000 && moves > 50_000, "{fights} {moves}");
}

#[test]
fn test_a_board_answers_after_a_move_as_the_game_does_once_it_is_made() {
    let mut dice = Dice(2);
    let (mut compared, mut taken, mut won) = (0, 0, 0);
    for _ in 0..20_000 {
        let (mut session, us) = battlefield(&mut dice);
        let unit = dice.one_of(&ours(&session, us));
        let known = view(&session, us).theatre();
        let truth = Truth(session.world());
        let nothing_hidden = known.units().count() == truth.units().count()
            && known.posts().eq(truth.posts())
            && known.seats().eq(truth.seats());
        if !nothing_hidden {
            // what it takes for a fort at work may let it through, and what it does not see may stop it
            continue;
        }
        let mut board = Board::new(known);
        let reach = board.reach(unit).unwrap();
        // what there is to take first: there is little of it
        let seats = board
            .seats()
            .chain(board.posts().map(|post| (post.tile, post.owner)));
        let prize = seats.filter(|&(_, owner)| owner != us);
        let prize = prize
            .map(|(tile, _)| tile)
            .find(|tile| reach.tiles.contains(tile));
        let to = prize.unwrap_or_else(|| dice.one_of(&reach.tiles));
        let shape = session.world().shape();
        let path = reach.path_to(to).unwrap().into_iter();
        let path: Vec<_> = path.map(|tile| shape.coords_at(tile).unwrap()).collect();
        if path.is_empty() {
            continue;
        }

        let walk = board.walk(unit, &path).unwrap().unwrap();
        let order = GameCommand::MoveUnit { unit, path };
        session.submit(order).expect("the preview promised it");

        // nothing was hidden: what is so is all there is to know, even of what is out of sight from there
        let after = Truth(session.world());
        assert_eq!(after.unit(unit).unwrap().position(), walk.to);
        // whose each is by now
        assert!(board.seats().eq(after.seats()));
        if session.world().outcome().is_some() {
            // it was their last: they are gone, and all they had with them
            won += 1;
            continue;
        }
        let owners = after.posts().map(|post| (post.tile, post.owner));
        assert!(board.posts().map(|post| (post.tile, post.owner)).eq(owners));
        let told = session.drain_events();
        let captures = told.iter().filter(|event| {
            matches!(
                event,
                GameEvent::SettlementTaken { .. } | GameEvent::OutpostTaken { .. }
            )
        });
        if captures.count() > 0 {
            // supply is not what it was: a board does not go that far
            taken += 1;
            continue;
        }
        let after = Truth(session.world());
        assert_eq!(units(&board), units(&after));
        assert_eq!(attacks(&board, us), attacks(&after, us));
        compared += 1;
    }
    assert!(
        compared > 500 && taken > 50 && won > 0,
        "{compared} {taken} {won}"
    );
}

#[test]
fn test_an_attack_on_a_board_comes_to_what_its_forecast_makes_likely() {
    let mut dice = Dice(3);
    let mut fights = 0;
    for _ in 0..2_000 {
        let (session, us) = battlefield(&mut dice);
        let before = Board::new(view(&session, us).theatre());
        for unit in ours(&session, us) {
            for (target, told) in view(&session, us).targets_of(unit) {
                let Ok(told) = told else {
                    assert!(before.clone().attack(unit, target).is_err());
                    continue;
                };
                let mut board = before.clone();
                let blow = board.attack(unit, target).unwrap().unwrap();
                fights += 1;
                let [least, most] = [told.defender_loses.first(), told.defender_loses.last()]
                    .map(|chance| chance.unwrap().companies);
                assert!((least..=most).contains(&blow.defender.lost));
                // the copy it was made on is as it was
                assert!(before.unit(target).is_some());
                let left = before.unit(target).unwrap().strength().remaining();
                assert_eq!(board.unit(target).is_none(), blow.defender.lost >= left);
                match (board.unit(target), blow.fell_back) {
                    (Some(driven_off), Some(to)) => {
                        assert_eq!(driven_off.position(), to);
                        assert!(!told.cornered && told.falls_back > 0);
                        assert!(!combat::is_holding(&board, driven_off));
                    }
                    (Some(held), None) => {
                        assert_eq!(held.position(), before.unit(target).unwrap().position());
                        if blow.cornered {
                            assert!(told.cornered);
                            assert_eq!(held.strength().active(), 0);
                        }
                    }
                    (None, fell_back) => assert_eq!(fell_back, None),
                }
                if let Some(attacker) = board.unit(unit) {
                    assert_eq!(attacker.movement_left(), 0, "it moves no more");
                    assert_eq!(attacker.has_attacked(), !blow.again);
                }
            }
        }
    }
    assert!(fights > 1_000, "{fights}");
}

#[test]
fn test_a_fort_taken_on_a_board_is_taken_in_the_game() {
    // a division next to one cuts it off: it no longer works, which its rival cannot tell
    let mut dice = Dice(4);
    let mut taken = 0;
    for _ in 0..20_000 {
        let (mut session, us) = battlefield(&mut dice);
        let mut board = Board::new(view(&session, us).theatre());
        let unit = dice.one_of(&ours(&session, us));
        let reach = board.reach(unit).unwrap();
        let theirs = |board: &Board| {
            let theirs = board.posts().filter(|post| post.owner != us);
            theirs.map(|post| post.tile).collect::<Vec<_>>()
        };
        let forts = theirs(&board);
        let Some(&fort) = forts.iter().find(|tile| reach.tiles.contains(tile)) else {
            continue;
        };
        let shape = session.world().shape();
        let path = reach.path_to(fort).unwrap().into_iter();
        let path: Vec<_> = path.map(|tile| shape.coords_at(tile).unwrap()).collect();
        if path.is_empty() {
            continue;
        }
        board.walk(unit, &path).unwrap();
        session
            .submit(GameCommand::MoveUnit { unit, path })
            .expect("the preview promised it");
        let after = Truth(session.world());
        let is_ours = after
            .posts()
            .any(|post| post.tile == fort && post.owner == us);
        assert_eq!(!theirs(&board).contains(&fort), is_ours);
        taken += usize::from(is_ours);
    }
    assert!(taken > 50, "{taken}");
}

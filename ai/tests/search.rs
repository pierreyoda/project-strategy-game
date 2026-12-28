//! Whole turns, played out for the best one.

mod common;

use asterra_ai::{
    board::Board,
    search::{Action, Line, best_turn},
};
use asterra_core::{
    game::{
        ai::NationView,
        journal::TurnChanges,
        session::GameSession,
        state::{World, WorldMut},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        tile::HexMapTile,
    },
    simulation::{
        ids::{NationId, UnitId},
        military::Unit,
        nations::Nation,
        settlements::Settlement,
        strength::Damage,
        theatre::Theatre,
    },
};

use common::{Dice, Kept, battlefield, named, rules, templates};

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

/// Open ground, with a town of theirs on (6, 4) and what is left of some infantry of theirs in
/// it. Ours stand where they are said to.
fn before_a_town(ours: &[(&str, i16, i16)]) -> (Board, Vec<UnitId>) {
    let shape = RectangularHexMapShape::new(14, 9);
    let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
    for coords in shape.coords() {
        tiles.insert(coords, HexMapTile::from_properties(120));
    }
    let mut world = World::new(shape, HexMap::from_tiles(tiles));
    let templates = templates();
    for template in &templates {
        world.register_unit_template(template.clone());
    }
    world.set_combat_rules(rules(), 23);
    world.set_conquest_rules(Box::new(Kept));
    let [us, them] = ["us", "them"]
        .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
    let of = |id: &str| {
        let mut kinds = templates.iter();
        kinds
            .find(|template| template.r#type() == id)
            .expect("one of them")
    };
    let mut changes = TurnChanges::new();
    let mut gate = WorldMut::new(&mut world, &mut changes);
    gate.insert_settlement(Settlement::found("Town".to_string(), them, at(6, 4)));
    let mut garrison = Unit::recruit(of("infantry"), them, at(6, 4));
    garrison.strength_mut().take(Damage {
        lost: 5,
        suppressed: 0,
    });
    gate.insert_unit(garrison);
    let ours = ours
        .iter()
        .map(|&(id, col, row)| gate.insert_unit(Unit::recruit(of(id), us, at(col, row))))
        .collect();
    let session = GameSession::new(world, 7, us);
    let board = Board::new(NationView::new(session.world(), us).theatre());
    (board, ours)
}

/// Everything a unit could do: go anywhere, attack anyone from there.
fn anything(line: &Line, unit: UnitId) -> Result<Vec<Action>, ()> {
    let board = &line.board;
    let shape = board.shape();
    let us = board.unit(unit).unwrap().owner();
    let from = board.unit(unit).unwrap().position();
    let reach = board.reach(unit).unwrap().tiles;
    let mut actions = Vec::new();
    for to in reach.into_iter().filter_map(|tile| shape.coords_at(tile)) {
        let to = (to != from).then_some(to);
        actions.push(Action { to, attack: None });
        for (enemy, _) in board.units().filter(|(_, unit)| unit.owner() != us) {
            actions.push(Action {
                to,
                attack: Some(enemy),
            });
        }
    }
    Ok(actions)
}

/// A town above all, and on the way to it whatever weakens those who hold it.
fn towns_taken(line: &Line) -> Result<i64, ()> {
    let tally = &line.tally;
    let harm = tally.inflicted + tally.destroyed + tally.driven_off - tally.lost;
    Ok(10_000 * tally.taken.len() as i64 + harm)
}

#[test]
fn test_one_attack_opens_the_way_for_the_next_unit() {
    // the infantry is too far to do it all: the tanks have to clear the town, and it walks in
    let (board, ours) = before_a_town(&[
        ("infantry", 3, 4),
        ("tanks", 5, 4),
        ("tanks", 5, 3),
        ("tanks", 6, 3),
    ]);
    let (line, score) = best_turn(&board, &ours, 8, anything, towns_taken).unwrap();
    assert_eq!(line.tally.taken.len(), 1, "{:?}", line.steps);
    assert!(score > 10_000, "{score}");
    let attacks = line.steps.iter().filter(|step| step.attack.is_some());
    assert!(attacks.count() >= 1);
    let last = line.steps.last().unwrap();
    assert_eq!(last.attack, None, "whoever walks in does it last");
    assert_eq!(last.path.last(), Some(&at(6, 4)));
}

#[test]
fn test_nothing_is_done_when_nothing_is_better() {
    let (board, ours) = before_a_town(&[("infantry", 3, 4), ("surveyors", 5, 4)]);
    let nothing_ventured = |line: &Line| -> Result<i64, ()> { Ok(-line.tally.lost) };
    let (line, score) = best_turn(&board, &ours, 4, anything, nothing_ventured).unwrap();
    assert!(line.steps.is_empty());
    assert_eq!(score, 0);
    // and what stops whoever judges stops the search
    let fails = |_: &Line| -> Result<i64, &str> { Err("no") };
    let search = best_turn(&board, &ours, 4, |_, _| Ok(Vec::new()), fails);
    assert_eq!(search.err(), Some("no"));
}

#[test]
fn test_a_turn_plays_again_as_it_was_played_out() {
    let mut dice = Dice(5);
    let mut attacks = 0;
    for _ in 0..60 {
        let (session, us): (GameSession, NationId) = battlefield(&mut dice);
        let view = NationView::new(session.world(), us);
        let board = Board::new(view.theatre());
        let ours: Vec<_> = view.own_units().map(|(id, _)| id).take(3).collect();
        let harm = |line: &Line| -> Result<i64, ()> {
            Ok(line.tally.inflicted + line.tally.destroyed - line.tally.lost)
        };
        let (one, least) = best_turn(&board, &ours, 1, anything, harm).unwrap();
        let (many, most) = best_turn(&board, &ours, 40, anything, harm).unwrap();
        assert!(least >= 0 && most >= least, "{least} {most}");
        for line in [one, many] {
            let mut again = board.clone();
            for step in &line.steps {
                again.walk(step.unit, &step.path).unwrap();
                if let Some(target) = step.attack {
                    again.attack(step.unit, target).unwrap().unwrap();
                    attacks += 1;
                }
            }
            assert!(again.units().eq(line.board.units()));
        }
    }
    assert!(attacks > 20, "{attacks}");
}

//! The board and the game, side by side: whatever is asked of either, on thousands of random battlefields, the
//! two answer alike.

mod common;

use asterra_ai::board::Board;
use asterra_core::{
    game::{ai::NationView, commands::GameCommand, events::GameEvent, session::GameSession},
    simulation::{
        combat,
        ids::{NationId, UnitId},
        military::Unit,
        theatre::{Theatre, Truth},
    },
};

use common::{Dice, battlefield};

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

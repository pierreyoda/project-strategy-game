//! The best of the ways several units could play their turn.
//!
//! A turn is played out one unit after the other, in any order: an attack opens the way for the next, so which
//! goes first is half of it. After each, only the best few turns so far are gone on with. What a unit may do and
//! how good a turn looks are for whoever asks to say.

use std::collections::BTreeSet;

use asterra_core::{
    game::state::TileIndex,
    hex_map::coordinates::CubeCoords,
    simulation::{
        combat::{Chance, Forecast},
        ids::{NationId, UnitId},
        theatre::Theatre,
    },
};

use crate::board::Board;

/// What one unit does: it goes somewhere, attacks, or one then the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    pub to: Option<CubeCoords>,
    pub attack: Option<UnitId>,
}

/// One of the orders of a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub unit: UnitId,
    /// Empty for one that stays where it is.
    pub path: Vec<CubeCoords>,
    pub attack: Option<UnitId>,
}

/// What a turn comes to besides where it leaves everyone. In hundredths of a company, or of a unit: its chances
/// are all in there, where the board it is played on only has the average.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub lost: i64,
    pub inflicted: i64,
    /// The enemies it destroys.
    pub destroyed: i64,
    /// The enemies it drives off.
    pub driven_off: i64,
    /// The settlements and the outposts it takes.
    pub taken: Vec<TileIndex>,
}

/// A turn, played out.
#[derive(Clone, Debug)]
pub struct Line {
    pub board: Board,
    pub steps: Vec<Step>,
    pub tally: Tally,
}

impl Line {
    /// Nothing played yet.
    pub fn new(board: Board) -> Self {
        Self {
            board,
            steps: Vec::new(),
            tally: Tally::default(),
        }
    }

    /// The same, with one more unit having played: `None` when it cannot do that.
    pub fn with(&self, unit: UnitId, action: Action) -> Option<Self> {
        let mut line = self.clone();
        let mut path = Vec::new();
        if let Some(to) = action.to {
            let shape = line.board.shape();
            let to = shape.index_of(to)?;
            let tiles = line.board.reach(unit)?.path_to(to)?.into_iter();
            path = tiles.filter_map(|tile| shape.coords_at(tile)).collect();
            if !path.is_empty() {
                let owned = line.owners();
                line.board.walk(unit, &path).ok()??;
                let now = line.owners();
                let taken = now.difference(&owned).map(|&(tile, _)| tile);
                line.tally.taken.extend(taken);
            }
        }
        if let Some(target) = action.attack {
            let told = line.board.forecast(unit, target).ok()??;
            line.tally.count(&told);
            line.board.attack(unit, target).ok()??;
        }
        if path.is_empty() && action.attack.is_none() {
            return None;
        }
        line.steps.push(Step {
            unit,
            path,
            attack: action.attack,
        });
        Some(line)
    }

    fn owners(&self) -> BTreeSet<(TileIndex, NationId)> {
        let posts = self.board.posts().map(|post| (post.tile, post.owner));
        self.board.seats().chain(posts).collect()
    }

    /// What tells the turns that leave the field alike: two orders that have nothing to do with each other come
    /// to the same whichever is first.
    fn end(&self) -> Vec<(UnitId, [i16; 2], [u8; 2], bool)> {
        let units = self.board.units();
        units
            .map(|(id, unit)| {
                let (at, strength) = (unit.position(), unit.strength());
                let strength = [strength.active(), strength.lost()];
                (id, [at.q(), at.r()], strength, unit.has_attacked())
            })
            .collect()
    }
}

impl Tally {
    fn count(&mut self, told: &Forecast) {
        let mean = |chances: &[Chance]| -> i64 {
            let parts = chances.iter();
            parts
                .map(|chance| i64::from(chance.companies) * i64::from(chance.percent))
                .sum()
        };
        self.lost += mean(&told.attacker_loses);
        self.inflicted += mean(&told.defender_loses);
        self.destroyed += i64::from(told.destroyed);
        if !told.cornered {
            self.driven_off += i64::from(told.falls_back);
        }
    }
}

/// The best turn `units` could play from a board, and its score: the one where none does anything when nothing is
/// better. Of two as good, the first found, and so the shortest.
///
/// `options` says what a unit may do on a turn played so far, `judge` how good one looks. So many as `keep` are gone
/// on with after each unit: with one, each does what looks best right after the last. What only pays off later has
/// to look good at once, then: an attack that clears the way is worth something before anyone goes through.
pub fn best_turn<E>(
    board: &Board,
    units: &[UnitId],
    keep: usize,
    mut options: impl FnMut(&Line, UnitId) -> Result<Vec<Action>, E>,
    mut judge: impl FnMut(&Line) -> Result<i64, E>,
) -> Result<(Line, i64), E> {
    let start = Line::new(board.clone());
    let mut best_score = judge(&start)?;
    let mut best = start.clone();
    let mut open = vec![start];
    for _ in 0..units.len() {
        let mut next: Vec<(Line, i64)> = Vec::new();
        let mut ends = BTreeSet::new();
        for line in &open {
            for &unit in units {
                let played = line.steps.iter().any(|step| step.unit == unit);
                if played || line.board.unit(unit).is_none() {
                    continue;
                }
                for action in options(line, unit)? {
                    let Some(played) = line.with(unit, action) else {
                        continue;
                    };
                    if !ends.insert(played.end()) {
                        continue;
                    }
                    let score = judge(&played)?;
                    next.push((played, score));
                }
            }
        }
        // the first found stays first
        next.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
        next.truncate(keep.max(1));
        let Some((line, score)) = next.first() else {
            break;
        };
        if *score > best_score {
            best_score = *score;
            best = line.clone();
        }
        open = next.into_iter().map(|(line, _)| line).collect();
    }
    Ok((best, best_score))
}

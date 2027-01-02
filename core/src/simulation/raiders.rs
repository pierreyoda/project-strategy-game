//! Raiders: those who live off what the nations have - bandits, aliens.
//!
//! Each side of them is a nation as far as the rules go: it has units, sees what they see, and orders them like
//! anyone. But it has nothing of its own to run and nothing to win, so the economy, the market, what happens to
//! nations and the end of the game all leave it out. Any other nation being an enemy, two sides of raiders fight
//! each other as they do everyone else.

use crate::game::{commands::GameCommand, state::World};

use super::{ids::NationId, nations::Nation};

/// Whether a nation is a side of raiders.
pub fn are_raiders(world: &World, nation: NationId) -> bool {
    world.nations().get(nation).is_some_and(Nation::is_raiders)
}

/// Whether an order is one raiders can give: those to their units, and nothing of what runs a nation.
pub fn can_order(command: &GameCommand) -> bool {
    matches!(
        command,
        GameCommand::MoveUnit { .. } | GameCommand::AttackUnit { .. }
    )
}

#[cfg(test)]
mod tests;

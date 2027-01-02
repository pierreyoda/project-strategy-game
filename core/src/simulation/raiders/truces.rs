//! Truces: what raiders grant a nation that pays for it.
//!
//! For as long as one holds, they raid it no more, attack none of its units, and neither sack nor raze what is its:
//! a raid they had under way is called off. Nothing keeps the nation from attacking them, or from clearing their
//! lairs, and that is the end of it. What was paid makes them stronger.

use crate::{
    game::{
        GameTurnScalar,
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    simulation::{
        ids::{BuildingId, NationId, SimulationID},
        nations::Nation,
    },
};

use super::{Raiders, lairs::lairs_of, raids};

/// The side of raiders of that definition, if there is one.
pub fn side_called(world: &World, raiders: &SimulationID) -> Option<NationId> {
    let mut nations = world.nations().iter();
    let side = nations.find(|(_, nation)| nation.is_raiders() && nation.definition() == raiders);
    side.map(|(id, _)| id)
}

/// For how many turns still raiders leave a nation alone, this one included; `None` when they do not.
pub fn left(world: &World, raiders: NationId, nation: NationId) -> Option<GameTurnScalar> {
    let raiders = world.nations().get(raiders).and_then(Nation::raiders)?;
    let until = *raiders.truces.get(&nation)?;
    (until >= world.turn()).then(|| until - world.turn() + 1)
}

/// The truces a nation has, with whom and for how many turns still, this one included.
pub fn truces_of(
    world: &World,
    nation: NationId,
) -> impl Iterator<Item = (NationId, GameTurnScalar)> {
    let nations = world.nations().iter();
    nations.filter_map(move |(raiders, _)| Some((raiders, left(world, raiders, nation)?)))
}

/// Have raiders leave a nation alone for so many turns, this one included, unless they already do for longer. The
/// lair that was about to raid it gets `strength` out of it, or else the nearest.
pub(in crate::simulation) fn call(
    world: &mut WorldMut<'_>,
    raiders: NationId,
    nation: NationId,
    turns: u16,
    strength: u32,
    events: &mut EventBuffer,
) {
    let state = world.world();
    let until = state.turn() + u32::from(turns.max(1)) - 1;
    let raiding: Vec<BuildingId> = raids::raids_on(state, nation)
        .map(|(lair, _)| lair)
        .filter(|&lair| {
            let lair = state.buildings().get(lair);
            lair.is_some_and(|lair| lair.owner() == raiders)
        })
        .collect();
    let paid = raiding
        .first()
        .copied()
        .or_else(|| nearest_to(state, raiders, nation));
    if let Some(raiders) = truces_mut(world, raiders) {
        let held = raiders.truces.entry(nation).or_default();
        *held = until.max(*held);
    }
    for lair in raiding {
        raids::end(world, lair);
        events.push(GameEvent::RaidOver {
            nation,
            from: raiders,
            beaten: false,
        });
    }
    let paid = paid.and_then(|lair| world.building_mut(lair)?.lair_mut());
    if let Some(lair) = paid {
        lair.take_in(&[].into(), strength);
    }
}

/// Have the truce raiders granted a nation be over, if there is one: it attacked them.
pub(in crate::simulation) fn break_off(
    world: &mut WorldMut<'_>,
    raiders: NationId,
    nation: NationId,
    events: &mut EventBuffer,
) {
    let state = world.world();
    if left(state, raiders, nation).is_none() {
        return;
    }
    let name = state.nations().get(raiders).map(|raiders| raiders.name());
    let message = format!(
        "{} take it as the end of the truce.",
        name.unwrap_or("They")
    );
    if let Some(raiders) = truces_mut(world, raiders) {
        raiders.truces.remove(&nation);
    }
    events.push(GameEvent::Log {
        nation: Some(nation),
        message,
    });
}

fn truces_mut<'a>(world: &'a mut WorldMut<'_>, raiders: NationId) -> Option<&'a mut Raiders> {
    world.nation_mut(raiders)?.raiders_mut()
}

/// The lair of theirs that is nearest to a nation's capital.
fn nearest_to(world: &World, raiders: NationId, nation: NationId) -> Option<BuildingId> {
    let capital = world.nations().get(nation)?.capital()?;
    let capital = world.settlements().get(capital)?.position();
    let lairs = lairs_of(world, raiders);
    let nearest = lairs.min_by_key(|(_, lair)| world.shape().distance(lair.position(), capital));
    nearest.map(|(id, _)| id)
}

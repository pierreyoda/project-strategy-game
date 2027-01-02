//! Raiders: those who live off what the nations have - bandits, aliens.
//!
//! Each side of them is a nation as far as the rules go: it has units, sees what they see, and orders them like
//! anyone. But it has nothing of its own to run and nothing to win, so the economy, the market, what happens to
//! nations and the end of the game all leave it out. Any other nation being an enemy, two sides of raiders fight
//! each other as they do everyone else.
//!
//! What they have is `lairs`, which raise them. They know the whole land, as those who were there first do, and
//! only see what is near.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
};

use crate::game::{GameTurnScalar, commands::GameCommand, events::GameEvent, state::World};

use self::raids::{Sack, SackedSettlement};

use super::{
    ids::{NationId, SettlementId, SimulationID},
    nations::Nation,
    resources::{Resource, ResourceDataStore, ResourceQuantity},
    storage::Storage,
};

pub mod lairs;
pub mod raids;
pub mod truces;

/// What the scenario makes of raiders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RaiderRules {
    /// The sides there are, each by the definition of its nation.
    pub sides: BTreeMap<SimulationID, Side>,
    /// How many tiles away from every settlement and every outpost of a nation's a lair is founded, at least.
    pub clear_of: u32,
    /// Likewise, from every other lair.
    pub apart: u32,
    /// How many lairs there are by a nation at most, whosever they are, for one more to be founded.
    pub most: u32,
    /// How many turns a raid gathers for before it sets out, at least 1: the warning the nation it is against has.
    pub gathers: u16,
    /// How many turns it is out for at most.
    pub lasts: u16,
    /// How many raids there are on a nation at once at most, whosever they are.
    pub at_once: u8,
    /// How many turns a nation is left alone once a raid on it is over.
    pub respite: u16,
    /// How many turns a settlement that was sacked is left alone.
    pub spared: u16,
}

/// How fast the scenario has raiders grow: a script's function in a game, a plain struct in a test. Like
/// `ConquestRules`, it is handed what it weighs and nothing else.
pub trait RaiderPace: Debug {
    /// The strength a lair gathers in a turn.
    fn gathered(&self, lair: &Gathering) -> Result<u32, String>;

    /// What becomes of a settlement raiders enter.
    fn sacked(&self, settlement: &SackedSettlement) -> Result<Sack, String>;
}

/// A lair about to gather strength, as the scenario's rules weigh it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gathering {
    /// The definition of its side.
    pub side: SimulationID,
    pub level: u8,
    pub turn: GameTurnScalar,
    /// The nation it lives off.
    pub prey: Prey,
}

/// A nation, by what tempts or angers raiders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prey {
    pub nation: NationId,
    pub settlements: u32,
    /// Its people, in all of its settlements.
    pub people: u32,
    /// The levels of all its buildings that stand, its outposts aside.
    pub industry: u32,
    /// The credits it holds.
    pub riches: ResourceQuantity,
}

/// A side of raiders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// The building template of its lairs, which nobody can order.
    pub lair: SimulationID,
    /// What each level of them is for its raiders: as many as the template has.
    pub levels: Vec<LairLevel>,
    /// The units it raises, by their templates.
    pub units: BTreeMap<SimulationID, Price>,
    /// How it comes back by a nation that has none of its lairs around any more: around its capital. `None`, and it
    /// does not.
    pub returns: Option<Founding>,
    /// How far from each nation's capital one of its lairs stands when a game starts. `None`, and none does.
    pub near: Option<Reach>,
    /// The level of the one that stands halfway between two nations when a game starts. `None`, and there is none.
    pub midway: Option<u8>,
}

/// How far marching takes, in movement points: an infantry division has two a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub nearest: u32,
    pub farthest: u32,
}

/// What a unit takes of a lair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    pub strength: u32,
    /// The level the lair has to be at to send it on a raid. One that guards it may be there before that.
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LairLevel {
    /// The most strength it keeps.
    pub keeps: u32,
    /// How many raiders it sends at once, at most.
    pub sends: u8,
    /// The units that stay around it: there as it is founded, and raised again before any other.
    pub guards: Vec<SimulationID>,
    /// The turns it takes to rise to the next; `None` for one that stays there.
    pub rises_after: Option<u16>,
    /// How it founds others at this level; `None`, and it does not.
    pub spreads: Option<Founding>,
    /// What a nation that clears it finds there, what its raiders brought back aside.
    pub reward: Reward,
}

/// When and where a lair is founded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Founding {
    /// So many turns later, or as soon as there is a place for it.
    pub after: u16,
    /// How far on foot, in tiles.
    pub nearest: u32,
    pub farthest: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    pub goods: Storage,
    /// Points for what the nation researches.
    pub research: u32,
}

impl RaiderRules {
    /// Whether they hold together and name what there is in `world`: `Err` says what does not.
    pub fn check(&self, world: &World) -> Result<(), String> {
        let levels_of = |lair: &SimulationID| {
            let template = world.building_template(lair);
            template
                .filter(|template| template.is_outpost())
                .map(|template| template.levels().len())
        };
        self.check_against(levels_of, |unit| world.unit_template(unit).is_some())
    }

    /// Likewise, before there is a world: with how many levels each outpost there is has, and whether a unit is
    /// one there is.
    pub fn check_against(
        &self,
        levels_of: impl Fn(&SimulationID) -> Option<usize>,
        is_unit: impl Fn(&SimulationID) -> bool,
    ) -> Result<(), String> {
        if self.gathers == 0 {
            return Err("a raid gathers for a turn at least".to_string());
        }
        let mut lairs = BTreeSet::new();
        for (id, side) in &self.sides {
            let (id, lair) = (id.name(), side.lair.name());
            let Some(levels) = levels_of(&side.lair) else {
                return Err(format!(
                    "raiders `{id}` live in a `{lair}`, which is no outpost there is"
                ));
            };
            if !lairs.insert(&side.lair) {
                return Err(format!("two sides of raiders live in a `{lair}`"));
            }
            if side.levels.len() != levels {
                return Err(format!("a `{lair}` has as many levels as its building"));
            }
            for unit in side.units.keys() {
                if !is_unit(unit) {
                    let unit = unit.name();
                    return Err(format!("raiders `{id}` raise `{unit}`, which is no unit"));
                }
            }
            let mut guards = side.levels.iter().zip(1..).flat_map(|(level, at)| {
                let guards = level.guards.iter();
                guards.map(move |guard| (guard, level.keeps, at))
            });
            let out_of_reach = guards.find(|(guard, keeps, _)| {
                let price = side.units.get(guard);
                price.is_none_or(|price| price.strength > *keeps)
            });
            if let Some((guard, _, at)) = out_of_reach {
                let guard = guard.name();
                return Err(format!(
                    "a `{lair}` of level {at} is guarded by `{guard}`, which it cannot raise"
                ));
            }
            let foundings = side.levels.iter().map(|level| level.spreads);
            for founding in foundings.chain([side.returns]).flatten() {
                if founding.nearest > founding.farthest || founding.farthest == 0 {
                    return Err(format!("there is nowhere to found a `{lair}`"));
                }
            }
            if side.near.is_some_and(|near| near.nearest > near.farthest) {
                return Err(format!("there is nowhere for a `{lair}` to be at first"));
            }
            if let Some(level) = side.midway
                && !(1..=levels).contains(&usize::from(level))
            {
                return Err(format!("no `{lair}` is ever of level {level}"));
            }
        }
        Ok(())
    }

    /// Whether a building template is that of a lair.
    pub fn is_lair(&self, template: &SimulationID) -> bool {
        self.sides.values().any(|side| side.lair == *template)
    }
}

/// What a side of raiders remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raiders {
    /// How many turns each nation has gone without any of their lairs around.
    left_alone: BTreeMap<NationId, u16>,
    /// The last turn of the truce each nation has with them: see `truces`.
    truces: BTreeMap<NationId, GameTurnScalar>,
}

/// Whether a nation is a side of raiders.
pub fn are_raiders(world: &World, nation: NationId) -> bool {
    world.nations().get(nation).is_some_and(Nation::is_raiders)
}

/// What the scenario makes of a side of raiders.
pub fn side_of(world: &World, nation: NationId) -> Option<&Side> {
    let nation = world.nations().get(nation)?;
    let rules = world.raider_rules()?;
    rules
        .sides
        .get(nation.definition())
        .filter(|_| nation.is_raiders())
}

/// Whether an order is one raiders can give: raids and those to their units, and nothing of what runs a nation.
pub fn can_order(command: &GameCommand) -> bool {
    matches!(
        command,
        GameCommand::MoveUnit { .. } | GameCommand::AttackUnit { .. } | GameCommand::Raid { .. }
    )
}

/// What went wrong with the scenario's rules for raiders, for whoever writes them: it is told like a controller's
/// errors.
fn complaint(raiders: NationId, message: String) -> GameEvent {
    GameEvent::ControllerLog {
        nation: raiders,
        controller: "raiders".to_string(),
        message,
    }
}

/// The nations raiders live off: those still in the game.
fn prey(world: &World) -> impl Iterator<Item = (NationId, &Nation)> {
    world
        .contenders()
        .filter(|(_, nation)| !nation.has_fallen())
}

/// A nation as raiders weigh it.
pub fn weighed(world: &World, id: NationId) -> Option<Prey> {
    let nation = world.nations().get(id)?;
    let seats = nation.settlements().iter();
    let people = seats.filter_map(|&seat: &SettlementId| world.settlements().get(seat));
    let buildings = world.buildings().iter();
    let industry = buildings
        .filter(|(_, building)| building.owner() == id && !building.is_outpost())
        .map(|(_, building)| u32::from(building.level()));
    Some(Prey {
        nation: id,
        settlements: nation.settlements().len() as u32,
        people: people.map(|seat| world.population_of(seat)).sum(),
        industry: industry.sum(),
        riches: nation.resources().quantity_of(Resource::Credits),
    })
}

#[cfg(test)]
mod tests;

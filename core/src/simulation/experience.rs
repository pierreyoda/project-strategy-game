//! Experience: what units learn from what they do, and what it makes of them.
//!
//! Anything a unit does that may teach it something is a `Deed`. The scenario's `ExperienceRules` say what each is
//! worth, and how much a unit keeps of what it knows once recruits replace one of its companies. Its `Tiers` are the
//! steps experience takes a unit through, each with the `Bonuses` it gives.
//!
//! **No figure is written here, and no tier is known by name.** This tells the rules of deeds, keeps the count, and
//! hands over the bonuses of the tier a unit is in. Whatever they move asks for them here, on a `Theatre`: an order,
//! its forecast and a plan of the AI's all go by the same.

use std::fmt::Debug;

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    combat::{Fight, Side},
    conquest::{PrizeOf, prize_on},
    fog::TileVisibility,
    ids::{NationId, SimulationID, UnitId},
    military::{Unit, UnitTemplate},
    raiders::are_raiders,
    settlements::SettlementStage,
    theatre::{Theatre, Truth},
};

/// What a tier gives a unit, on top of its template's figures. Nothing, where the scenario says nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bonuses {
    /// How much better the odds of the attacks it makes are, and how much worse those of the attacks on it.
    pub attack: u8,
    pub defence: u8,
    /// How many more suppressed companies recover as a turn begins.
    pub recovery: u8,
    /// Movement points, whole ones.
    pub movement: u8,
    /// Tiles.
    pub sight: u8,
    /// Added to the chance, in percent, of attacking again once the tile is cleared.
    pub overruns: u8,
    /// Whether it is dug in as soon as it stops, unless it attacked or was driven off.
    pub digs_in_at_once: bool,
    pub shortage: Endurance,
}

/// How many turns later each effect of a `combat::Shortage` comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Endurance {
    pub no_attack: u8,
    pub suppressed: u8,
    pub losing: u8,
}

/// A step of a unit's experience.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
    pub id: String,
    /// What the player reads.
    pub name: String,
    /// The experience it is reached at.
    pub from: u32,
    /// How many chevrons tell it on the map.
    pub chevrons: u8,
    /// All that it gives: a tier adds nothing to those before it.
    pub bonuses: Bonuses,
}

/// The tiers of a scenario, from the one units start in. Without any, experience counts for nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tiers(Vec<Tier>);

impl Tiers {
    /// Those, or what is wrong with them: units start in the first, and each takes more than the one before.
    pub fn new(tiers: Vec<Tier>) -> Result<Self, String> {
        if let Some(first) = tiers.first().filter(|first| first.from > 0) {
            return Err(format!(
                "units start in the first tier, `{}`, so it is from 0 experience, not {}",
                first.id, first.from
            ));
        }
        for pair in tiers.windows(2) {
            let [before, tier] = pair else { continue };
            if tier.from <= before.from {
                return Err(format!(
                    "the tier `{}` is from {} experience, no more than `{}` before it, from {}",
                    tier.id, tier.from, before.id, before.from
                ));
            }
        }
        for (index, tier) in tiers.iter().enumerate() {
            if tiers[..index].iter().any(|other| other.id == tier.id) {
                return Err(format!("the tier `{}` is there twice", tier.id));
            }
        }
        Ok(Self(tiers))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tier> {
        self.0.iter()
    }

    /// Which one so much experience is in, counting from 0.
    pub fn rank_at(&self, experience: u32) -> usize {
        let reached = self.0.iter().take_while(|tier| tier.from <= experience);
        reached.count().saturating_sub(1)
    }

    pub fn at(&self, experience: u32) -> Option<&Tier> {
        self.0.get(self.rank_at(experience))
    }

    pub fn bonuses_at(&self, experience: u32) -> Bonuses {
        let tier = self.at(experience);
        tier.map_or_else(Bonuses::default, |tier| tier.bonuses)
    }
}

/// What the scenario makes of experience. A rule that fails says why, and nothing comes of it.
pub trait ExperienceRules: Debug {
    /// What a unit learns from something it did.
    fn earned(&self, by: &Fighter, deed: &Deed) -> Result<u32, String>;

    /// The experience a unit is left with once one of the companies it lost is replaced, out of what it is before.
    fn reinforced(&self, unit: &Fighter) -> Result<u32, String>;
}

/// A unit, as the scenario's rules weigh it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub template: SimulationID,
    pub is_raider: bool,
    pub experience: u32,
    /// The ID of its tier; empty in a scenario without any.
    pub tier: String,
    /// The companies it has, suppressed ones included, and how many it was raised with.
    pub companies: u8,
    pub most: u8,
}

impl Fighter {
    pub fn of(world: &World, unit: &Unit) -> Self {
        let tier = world.tiers().at(unit.experience());
        Self {
            template: unit.template().clone(),
            is_raider: are_raiders(world, unit.owner()),
            experience: unit.experience(),
            tier: tier.map_or_else(String::new, |tier| tier.id.clone()),
            companies: unit.strength().remaining(),
            most: unit.strength().companies(),
        }
    }
}

/// Something a unit did that may teach it something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// It attacked another or was attacked, and is still there.
    Fought(Engagement),
    /// It attacked an enemy that another of its nation's then destroyed in the same turn. `others` is how many more
    /// attacked it, that one included.
    HelpedDestroy {
        enemy: Fighter,
        others: u8,
    },
    /// It took a rival's settlement, which was this to its old nation.
    TookSettlement {
        stage: SettlementStage,
        capital: bool,
    },
    TookOutpost {
        template: SimulationID,
        level: u8,
    },
    /// It destroyed a lair of those `raiders`.
    ClearedLair {
        raiders: SimulationID,
        level: u8,
    },
    /// It is the first of its nation's to see something of another's.
    Found(Find),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Find {
    Settlement,
    Outpost,
    Lair,
}

/// A fight, as one of the two units in it knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engagement {
    pub attacking: bool,
    /// The odds of the attack, whichever of the two attacked.
    pub odds: i8,
    /// As it was before the fight.
    pub enemy: Fighter,
    /// What it cost this one, and the enemy.
    pub own: Toll,
    pub other: Toll,
    /// How many more of its nation's had attacked the enemy this turn, when it destroyed it.
    pub helped_by: u8,
}

/// What a fight cost one of the two, in companies, and where it left it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Toll {
    pub lost: u8,
    pub suppressed: u8,
    pub destroyed: bool,
    /// Whether it was driven off.
    pub fell_back: bool,
    /// Whether it would have been, but had nowhere to go: all it has left is suppressed instead.
    pub cornered: bool,
}

impl Toll {
    fn of(side: Side) -> Self {
        Self {
            lost: side.lost,
            suppressed: side.suppressed,
            destroyed: side.destroyed,
            fell_back: false,
            cornered: false,
        }
    }
}

/// What a unit's experience gives it.
pub fn bonuses_of(theatre: &impl Theatre, unit: &Unit) -> Bonuses {
    theatre.tiers().bonuses_at(unit.experience())
}

/// Whether a unit is dug in: after a whole turn where it stands, or as soon as it stops for one that learned to.
pub fn is_dug_in(theatre: &impl Theatre, unit: &Unit) -> bool {
    let is_still = || !unit.fought() && !unit.has_fallen_back();
    unit.is_dug_in() || (is_still() && bonuses_of(theatre, unit).digs_in_at_once)
}

/// The movement points a unit has for a turn in supply. One whose template nobody knows has 1.
pub fn movement_of(theatre: &impl Theatre, unit: &Unit) -> u8 {
    let template = theatre.unit_template(unit.template());
    let points = template.map_or(1, UnitTemplate::movement);
    points.saturating_add(bonuses_of(theatre, unit).movement)
}

/// How far a unit sees, likewise.
pub fn sight_of(theatre: &impl Theatre, unit: &Unit) -> u8 {
    let template = theatre.unit_template(unit.template());
    let tiles = template.map_or(1, UnitTemplate::sight);
    tiles.saturating_add(bonuses_of(theatre, unit).sight)
}

/// Have a unit learn from something it did, if it is still there.
pub fn learn(world: &mut WorldMut<'_>, id: UnitId, deed: &Deed, events: &mut EventBuffer) {
    let state = world.world();
    let Some((unit, rules)) = state.units().get(id).zip(state.experience_rules()) else {
        return;
    };
    let nation = unit.owner();
    match rules.earned(&Fighter::of(state, unit), deed) {
        Ok(earned) => {
            let experience = unit.experience().saturating_add(earned);
            set(world, id, experience, events);
        }
        Err(message) => events.push(complaint(nation, message)),
    }
}

/// Have the two in a fight learn from it, those still there, as well as the `helpers` of whoever destroyed the
/// defender. The `fighters` are the attacker and the defender, as they were before it.
pub fn learn_from_fight(
    world: &mut WorldMut<'_>,
    fight: &Fight,
    [attacker, defender]: [Fighter; 2],
    helpers: &[UnitId],
    events: &mut EventBuffer,
) {
    let attacking = Toll::of(fight.attacker);
    let defending = Toll {
        fell_back: fight.fell_back.is_some(),
        cornered: fight.cornered,
        ..Toll::of(fight.defender)
    };
    let helped_by = if fight.defender.destroyed {
        u8::try_from(helpers.len()).unwrap_or(u8::MAX)
    } else {
        0
    };
    let attack = Engagement {
        attacking: true,
        odds: fight.odds,
        enemy: defender.clone(),
        own: attacking,
        other: defending,
        helped_by,
    };
    let defence = Engagement {
        attacking: false,
        odds: fight.odds,
        enemy: attacker,
        own: defending,
        other: attacking,
        helped_by: 0,
    };
    learn(world, fight.attacker.unit, &Deed::Fought(attack), events);
    learn(world, fight.defender.unit, &Deed::Fought(defence), events);
    if fight.defender.destroyed {
        let deed = Deed::HelpedDestroy {
            enemy: defender,
            others: helped_by,
        };
        for &helper in helpers {
            learn(world, helper, &deed, events);
        }
    }
}

/// Have a unit lose what having one of its companies replaced takes of its experience. To call before it is.
pub fn dilute(world: &mut WorldMut<'_>, id: UnitId, events: &mut EventBuffer) {
    let state = world.world();
    let Some(unit) = state.units().get(id) else {
        return;
    };
    let nation = unit.owner();
    match once_reinforced(state, unit) {
        Ok(experience) => set(world, id, experience, events),
        Err(message) => events.push(complaint(nation, message)),
    }
}

/// The experience a unit would be left with once one of its companies is replaced: never more than it has, and all of
/// it for one that misses none.
pub fn once_reinforced(world: &World, unit: &Unit) -> Result<u32, String> {
    let (experience, strength) = (unit.experience(), unit.strength());
    let is_short = strength.remaining() < strength.companies();
    match world.experience_rules() {
        Some(rules) if is_short && experience > 0 => {
            let left = rules.reinforced(&Fighter::of(world, unit))?;
            Ok(left.min(experience))
        }
        _ => Ok(experience),
    }
}

/// Give a unit so much experience, and tell of it if that takes it to another tier.
fn set(world: &mut WorldMut<'_>, id: UnitId, experience: u32, events: &mut EventBuffer) {
    let state = world.world();
    let tiers = state.tiers();
    let Some(unit) = state.units().get(id) else {
        return;
    };
    let (before, after) = (tiers.rank_at(unit.experience()), tiers.rank_at(experience));
    let reached = tiers.at(experience).filter(|_| before != after);
    let told = reached
        .zip(state.tile_index(unit.position()))
        .map(|(tier, tile)| GameEvent::TierReached {
            nation: unit.owner(),
            unit: id,
            tile,
            tier: tier.id.clone(),
            rose: after > before,
        });
    if let Some(unit) = world.unit_mut(id) {
        unit.set_experience(experience);
    }
    if let Some(told) = told {
        events.push(told);
    }
}

/// A rule that failed, told to the nation it was for.
fn complaint(nation: NationId, message: String) -> GameEvent {
    GameEvent::Log {
        nation: Some(nation),
        message,
    }
}

/// What a unit sees of others' from where it stands, on ground its nation has never explored: as it gets there,
/// before its nation is shown it.
pub fn finds_of(world: &World, id: UnitId) -> Vec<Find> {
    let Some(unit) = world.units().get(id) else {
        return Vec::new();
    };
    let Some(fog) = world.fog_of(unit.owner()) else {
        return Vec::new();
    };
    let sight = sight_of(&Truth(world), unit).into();
    let seen = world.tiles_in_sight(unit.position(), sight).into_iter();
    seen.filter(|&tile| fog.visibility(tile as usize) == TileVisibility::Unexplored)
        .filter_map(|tile| world.tile_coords(tile))
        .filter_map(|tile| find_on(world, unit.owner(), tile))
        .collect()
}

fn find_on(world: &World, nation: NationId, tile: CubeCoords) -> Option<Find> {
    prize_on(world, nation, tile).map(|prize| match prize {
        PrizeOf::Settlement(_) => Find::Settlement,
        PrizeOf::Outpost(_) => Find::Outpost,
        PrizeOf::Lair(_) => Find::Lair,
    })
}

#[cfg(test)]
pub(super) mod tests;

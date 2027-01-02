//! Combat: what a unit makes of the ground next to it, and what comes of attacking.
//!
//! After Unity of Command 2. Nations are not at peace or at war: any other is an enemy.
//!
//! A unit attacks an enemy next to it, once a turn, and it is settled at once. How the two compare comes to
//! one number, the **odds**, which the ground, forts and armour then shift. Three swings of the same few
//! points tell how well it goes: what the attacker loses, what the defender loses, and whether the defender
//! falls back. A forecast gives the odds and every chance that follows, out of the very same figures.
//!
//! A unit with companies enough to hold the ground around it has a **zone of control**, the tiles next to
//! it: an enemy that enters one goes no further that turn, and the enemy's supply does not get through.
//!
//! The figures are the scenario's, `CombatRules`; without any, units neither fight nor hold any ground.
//! Everything is counted in whole numbers: the same fight comes to the same end in every build.

use std::collections::BTreeSet;

use rand::RngExt;

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        rng::GameRng,
        state::{TileIndex, World, WorldMut},
    },
    hex_map::{coordinates::CubeCoords, terrain::TerrainKind},
};

use super::{
    experience::{self, Bonuses, Fighter, bonuses_of},
    ids::{NationId, SimulationID, UnitId},
    military::{Unit, UnitTemplate, damage_unit},
    movement::{self, Obstacles},
    outposts,
    raiders::{lairs::lairs_of, truces},
    strength::Damage,
    theatre::{KnownTo, Theatre, Truth, tiles_within},
};

/// How far a zone of control goes: the tiles next to the unit.
const ZONE_REACH: u32 = 1;

/// The worst and the best odds the tables of a scenario tell apart: past them, nothing gets worse or better.
pub const WORST_ODDS: i8 = -3;
pub const BEST_ODDS: i8 = 9;

/// How many odds that makes.
pub const ODDS_COUNT: usize = (BEST_ODDS - WORST_ODDS + 1) as usize;

/// The most the odds turn out better or worse than they are.
const SWING: i8 = 2;

/// A figure for each of the odds, from the worst to the best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ByOdds(pub [u8; ODDS_COUNT]);

impl ByOdds {
    pub fn at(&self, odds: i8) -> u8 {
        self.0[(odds.clamp(WORST_ODDS, BEST_ODDS) - WORST_ODDS) as usize]
    }
}

/// What helps a defender, by how much it lowers the odds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cover {
    /// The ground it stands on. A wooded hill counts for the better of the two.
    pub forest: u8,
    pub hills: u8,
    pub mountains: u8,
    pub rough_ice: u8,
    /// Standing on a settlement of its nation's.
    pub settlement: u8,
    /// A whole turn of its own without moving nor attacking.
    pub dug_in: u8,
}

/// What an attacker's armour does to the odds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Armor {
    /// How much it raises them on ground it can move on, against a unit that has none.
    pub open: u8,
    /// How much it lowers them in forests, mountains and rough ice, and against settlements and forts.
    pub rough: u8,
}

/// What becomes of a unit out of supply, by how many turns in a row it has been.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortage {
    /// The turns from which it no longer attacks.
    pub no_attack: u8,
    /// Those from which every company it has is suppressed.
    pub suppressed: u8,
    /// Those from which it loses `loses` companies a turn, next to an enemy.
    pub losing: u8,
    pub loses: u8,
}

/// The scenario's figures for combat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatRules {
    /// The chances, in percent, of the odds turning out 2 lower than they are, 1 lower, as they are, 1 higher
    /// and 2 higher.
    pub swing: [u8; 2 * SWING as usize + 1],
    /// The companies the attacker loses. When it loses none, one is suppressed.
    pub attacker_loses: ByOdds,
    /// The companies the defender loses.
    pub defender_loses: ByOdds,
    /// Those suppressed when it loses none and holds, by the odds before any swing.
    pub defender_suppressed: ByOdds,
    /// The chances, in percent, that the defender falls back. Each company it lost or had suppressed since the
    /// turn began, by an earlier attack, makes the odds 1 better for it.
    pub falls_back: ByOdds,
    /// The chances, in percent, that an attacker that cleared the tile can attack again this turn.
    pub overruns: ByOdds,
    pub cover: Cover,
    pub armor: Armor,
    /// The most the others of a pack next to the defender raise the odds, 1 for each: see `pack_bonus`.
    pub pack: u8,
    /// The active companies a unit needs to hold the ground next to it.
    pub zone_companies: u8,
    pub shortage: Shortage,
}

impl CombatRules {
    /// What is wrong with the figures, if anything is.
    pub fn check(&self) -> Result<(), String> {
        let total: u32 = self.swing.iter().map(|&chance| u32::from(chance)).sum();
        if total != 100 {
            return Err(format!("the chances of a swing come to {total}%, not 100"));
        }
        for (name, chances) in [("falls_back", self.falls_back), ("overruns", self.overruns)] {
            if let Some(chance) = chances.0.iter().find(|&&chance| chance > 100) {
                return Err(format!("a chance of `{name}` is {chance}%, more than 100"));
            }
        }
        Ok(())
    }

    /// The swings there are, with the chance of each in percent.
    fn swings(&self) -> impl Iterator<Item = (i8, u32)> {
        (-SWING..=SWING)
            .zip(self.swing)
            .map(|(swing, chance)| (swing, u32::from(chance)))
    }

    fn draw_swing(&self, rng: &mut GameRng) -> i8 {
        let mut drawn = rng.random_range(0..100u32);
        for (swing, chance) in self.swings() {
            if drawn < chance {
                return swing;
            }
            drawn -= chance;
        }
        SWING
    }

    /// The chance of each figure a table can come to around some odds, in ascending order.
    fn chances(&self, table: ByOdds, odds: i8) -> Vec<Chance> {
        let mut chances: Vec<Chance> = Vec::new();
        for (swing, percent) in self.swings().filter(|&(_, percent)| percent > 0) {
            let companies = table.at(odds.saturating_add(swing));
            match chances
                .iter_mut()
                .find(|chance| chance.companies == companies)
            {
                Some(chance) => chance.percent += percent as u8,
                None => chances.push(Chance {
                    companies,
                    percent: percent as u8,
                }),
            }
        }
        chances.sort_unstable_by_key(|chance| chance.companies);
        chances
    }
}

/// One of the things that make the odds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factor {
    /// How the two compare: what each company makes of it, times those that fight.
    Strength,
    Forest,
    Hills,
    Mountains,
    RoughIce,
    Settlement,
    Fort,
    DugIn,
    /// The attacker's armour.
    Armor,
    /// Those that hunt with the attacker.
    Pack,
    /// What the attacker learned, and what the defender did.
    Experience,
    DefenderExperience,
}

impl Factor {
    /// The name it goes by in a script and in the client.
    pub fn name(self) -> &'static str {
        match self {
            Self::Strength => "strength",
            Self::Forest => "forest",
            Self::Hills => "hills",
            Self::Mountains => "mountains",
            Self::RoughIce => "rough_ice",
            Self::Settlement => "settlement",
            Self::Fort => "fort",
            Self::DugIn => "dug_in",
            Self::Armor => "armor",
            Self::Pack => "pack",
            Self::Experience => "experience",
            Self::DefenderExperience => "defender_experience",
        }
    }
}

/// So many companies, and how likely that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chance {
    pub companies: u8,
    pub percent: u8,
}

/// What comes of an attack, as far as the attacker's nation can tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecast {
    /// The odds before any swing, and what makes them: `Strength` first, then what shifts it.
    pub odds: i8,
    pub factors: Vec<(Factor, i8)>,
    /// What the two make of it, company by company.
    pub attack: u16,
    pub defence: u16,
    pub attacker_loses: Vec<Chance>,
    pub defender_loses: Vec<Chance>,
    /// The chance, in percent, that the defender is destroyed.
    pub destroyed: u8,
    /// That it is not, and has to fall back.
    pub falls_back: u8,
    /// That the attacker can attack again, once the tile is cleared.
    pub overruns: u8,
    /// The companies earlier attacks cost it since the turn began, each making it likelier to fall back.
    pub worn: u8,
    /// Whether it has nowhere to fall back to: all it has is suppressed instead.
    pub cornered: bool,
}

/// An attack that was made, and what came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    /// The odds there were, before any swing.
    pub odds: i8,
    pub attacker: Side,
    pub defender: Side,
    /// Where the defender fell back to, if it did.
    pub fell_back: Option<TileIndex>,
    /// Whether it had to, with nowhere to go: all it has is suppressed instead.
    pub cornered: bool,
    /// Whether the attacker can attack again this turn.
    pub again: bool,
}

/// One of the two in a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    pub unit: UnitId,
    pub nation: NationId,
    /// Where it stood.
    pub tile: TileIndex,
    /// The companies the fight cost it.
    pub lost: u8,
    pub suppressed: u8,
    pub destroyed: bool,
}

/// What enemies' attacks came to for one of a nation's units, all together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attacked {
    pub unit: UnitId,
    pub template: SimulationID,
    /// Where it stood for the last of them.
    pub tile: TileIndex,
    pub attacks: u8,
    /// The companies they cost it.
    pub lost: u8,
    pub suppressed: u8,
    pub fell_back: bool,
    pub destroyed: bool,
}

/// The attacks a nation's units come under: those since its turn began, and those from the turn before it to
/// that point, which are what its player - or its script - is told of all through the turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttacksSuffered {
    told: Vec<Attacked>,
    since: Vec<Attacked>,
}

impl AttacksSuffered {
    pub fn told(&self) -> &[Attacked] {
        &self.told
    }

    fn count(&mut self, fight: &Fight, template: SimulationID) {
        let side = fight.defender;
        let known = self.since.iter().position(|told| told.unit == side.unit);
        let index = known.unwrap_or_else(|| {
            self.since.push(Attacked {
                unit: side.unit,
                template,
                tile: side.tile,
                attacks: 0,
                lost: 0,
                suppressed: 0,
                fell_back: false,
                destroyed: false,
            });
            self.since.len() - 1
        });
        let attacked = &mut self.since[index];
        attacked.tile = side.tile;
        attacked.attacks = attacked.attacks.saturating_add(1);
        attacked.lost = attacked.lost.saturating_add(side.lost);
        attacked.suppressed = attacked.suppressed.saturating_add(side.suppressed);
        attacked.fell_back |= fight.fell_back.is_some();
        attacked.destroyed |= side.destroyed;
    }

    /// Its turn begins: what happened since the last one is what there is to tell.
    pub fn turn_begins(&mut self) {
        self.told = std::mem::take(&mut self.since);
    }
}

/// Why a unit cannot attack another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackRefusal {
    /// The scenario has no combat, or this unit takes no part in it.
    NeverAttacks,
    OwnUnit,
    /// Raiders, paid to leave its nation alone.
    PaidOff,
    NotAdjacent,
    /// Once a turn.
    AttackedAlready,
    OutOfSupply,
    NoneActive,
}

impl AttackRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::NeverAttacks => "the unit does not attack",
            Self::OwnUnit => "the target is the nation's own",
            Self::PaidOff => "they were paid to leave it alone",
            Self::NotAdjacent => "the target is not next to the unit",
            Self::AttackedAlready => "the unit has attacked already this turn",
            Self::OutOfSupply => "the unit has been out of supply for too long",
            Self::NoneActive => "every company of the unit is suppressed",
        }
    }
}

/// An attack that can be made, weighed: what a forecast tells of and what fighting it goes by.
struct Clash<'a> {
    rules: &'a CombatRules,
    odds: i8,
    factors: Vec<(Factor, i8)>,
    attack: u16,
    defence: u16,
    worn: u8,
    /// The chance, in percent, that the attacker can attack again once the tile is cleared.
    overruns: u8,
    /// The companies the defender has, suppressed ones included, and those that fight.
    remaining: u8,
    active: u8,
    /// Where the defender falls back to, if it has to and can.
    way_out: Option<CubeCoords>,
}

impl<'a> Clash<'a> {
    fn weigh(
        theatre: &'a impl Theatre,
        attacker: &Unit,
        target: UnitId,
        defender: &Unit,
    ) -> Result<Self, AttackRefusal> {
        let rules = theatre.combat_rules().ok_or(AttackRefusal::NeverAttacks)?;
        let [attacking, defending] =
            [attacker, defender].map(|unit| theatre.unit_template(unit.template()));
        let attack = attacking.map_or(0, UnitTemplate::attack);
        if attack == 0 {
            return Err(AttackRefusal::NeverAttacks);
        }
        if attacker.owner() == defender.owner() {
            return Err(AttackRefusal::OwnUnit);
        }
        if theatre.is_paid_off(attacker.owner(), defender.owner()) {
            return Err(AttackRefusal::PaidOff);
        }
        let shape = theatre.shape();
        if shape.distance(attacker.position(), defender.position()) != 1 {
            return Err(AttackRefusal::NotAdjacent);
        }
        if attacker.has_attacked() {
            return Err(AttackRefusal::AttackedAlready);
        }
        let [learned, facing] = [attacker, defender].map(|unit| bonuses_of(theatre, unit));
        if attacker.turns_unsupplied() >= shortage_for(rules, learned).no_attack {
            return Err(AttackRefusal::OutOfSupply);
        }
        if attacker.strength().active() == 0 {
            return Err(AttackRefusal::NoneActive);
        }

        let fighting = |per_company: u8, unit: &Unit| {
            u16::from(per_company) * u16::from(unit.strength().active())
        };
        let attack = fighting(attack, attacker);
        let defence = fighting(defending.map_or(0, UnitTemplate::defence), defender);
        let armored =
            [attacking, defending].map(|template| template.is_some_and(UnitTemplate::is_armored));
        let mut factors = vec![(Factor::Strength, odds_between(attack, defence))];
        factors.extend(shifts(theatre, rules, defender, armored));
        let pack = pack_bonus(theatre, rules, attacker, defender);
        if pack > 0 {
            factors.push((Factor::Pack, pack as i8));
        }
        if learned.attack > 0 {
            factors.push((Factor::Experience, learned.attack as i8));
        }
        if facing.defence > 0 {
            factors.push((Factor::DefenderExperience, -(facing.defence as i8)));
        }
        let odds = factors.iter().map(|(_, shift)| shift).sum();
        let overruns = rules.overruns.at(odds).saturating_add(learned.overruns);
        Ok(Self {
            rules,
            odds,
            overruns: overruns.min(100),
            factors,
            attack,
            defence,
            worn: defender.hurt(),
            remaining: defender.strength().remaining(),
            active: defender.strength().active(),
            way_out: way_out(theatre, attacker.position(), target, defender),
        })
    }

    /// The odds of the defender falling back, before any swing.
    fn pressure(&self) -> i8 {
        self.odds.saturating_add(self.worn as i8)
    }

    /// What it comes to once it is known how many companies each loses, whether the defender gives way and
    /// whether the attacker makes the most of it.
    fn settle(&self, [attacker, defender]: [u8; 2], gives_way: bool, overruns: bool) -> Blow {
        let destroyed = defender >= self.remaining;
        let gives_way = gives_way && !destroyed;
        let way_out = self.way_out.filter(|_| gives_way);
        let cornered = gives_way && way_out.is_none();
        let active_left = self.active.saturating_sub(defender);
        let suppressed = if cornered {
            active_left
        } else if defender == 0 && !gives_way {
            // none past those it has active: what holds loses nothing
            self.rules
                .defender_suppressed
                .at(self.odds)
                .min(active_left)
        } else {
            0
        };
        Blow {
            attacker: Damage {
                lost: attacker,
                suppressed: u8::from(attacker == 0),
            },
            defender: Damage {
                lost: defender,
                suppressed,
            },
            fell_back: way_out,
            cornered,
            again: overruns && (destroyed || way_out.is_some()),
        }
    }

    /// What it comes to on average: as many companies as each loses taking one time with another, the likelier
    /// of two when it is one or the other.
    fn settle_on_average(&self) -> Blow {
        let rules = self.rules;
        let losing = |table| {
            let chances = rules.chances(table, self.odds).into_iter();
            let companies: u32 = chances
                .map(|chance| u32::from(chance.companies) * u32::from(chance.percent))
                .sum();
            ((companies + 50) / 100) as u8
        };
        self.settle(
            [losing(rules.attacker_loses), losing(rules.defender_loses)],
            self.leaves() >= 5_000,
            self.overruns >= 50,
        )
    }

    /// The chance that the defender falls back unless it is destroyed, in hundredths of a percent.
    fn leaves(&self) -> u32 {
        let swings = self.rules.swings();
        swings
            .map(|(swing, chance)| {
                let odds = self.pressure().saturating_add(swing);
                chance * u32::from(self.rules.falls_back.at(odds))
            })
            .sum()
    }
}

/// What an attack does to the two units, before it is dealt to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    pub attacker: Damage,
    pub defender: Damage,
    /// Where the defender falls back to, if it does.
    pub fell_back: Option<CubeCoords>,
    /// Whether it had to, with nowhere to go.
    pub cornered: bool,
    /// Whether the attacker can attack again.
    pub again: bool,
}

impl Blow {
    /// What the attack leaves its unit to do, its losses aside.
    pub fn spend(&self, attacker: &mut Unit) {
        attacker.spend_attack(self.again);
    }

    /// Shake the defender, and drive it off if it falls back: its losses aside.
    pub fn shake(&self, defender: &mut Unit) {
        let strength = defender.strength();
        let lost = self.defender.lost.min(strength.remaining());
        defender.wear(lost + self.defender.suppressed.min(strength.active()));
        if let Some(way_out) = self.fell_back {
            defender.fall_back(way_out);
        }
    }
}

/// What a lack of supply does to a unit that learned to do without for a while.
fn shortage_for(rules: &CombatRules, learned: Bonuses) -> Shortage {
    let (shortage, later) = (rules.shortage, learned.shortage);
    Shortage {
        no_attack: shortage.no_attack.saturating_add(later.no_attack),
        suppressed: shortage.suppressed.saturating_add(later.suppressed),
        losing: shortage.losing.saturating_add(later.losing),
        loses: shortage.loses,
    }
}

/// The odds two strengths make: three times the logarithm of their ratio in base 3, to the nearest whole. Even
/// strengths make 0, and three times as much makes 3.
///
/// `n` is the nearest whole from 3^(n - 1/2)/3 on: both sides to the power of 6, whole numbers are enough.
fn odds_between(attack: u16, defence: u16) -> i8 {
    if defence == 0 {
        return BEST_ODDS;
    }
    let steps = |more: u16, less: u16| {
        let [more, less] = [more, less].map(|strength| u128::from(strength).pow(6));
        (1..=BEST_ODDS)
            .take_while(|&step| more >= 3u128.pow(2 * step as u32 - 1) * less)
            .count() as i8
    };
    if attack >= defence {
        steps(attack, defence)
    } else {
        -steps(defence, attack)
    }
}

/// What the ground, forts and armour do to the odds of attacking a unit where it stands.
fn shifts(
    theatre: &impl Theatre,
    rules: &CombatRules,
    defender: &Unit,
    [attacker_armored, defender_armored]: [bool; 2],
) -> Vec<(Factor, i8)> {
    let cover = rules.cover;
    let shape = theatre.shape();
    let Some((tile, ground)) = shape
        .index_of(defender.position())
        .and_then(|tile| Some((tile, theatre.ground(tile)?)))
    else {
        return Vec::new();
    };
    let relief = match ground.terrain {
        TerrainKind::Hills => (Factor::Hills, cover.hills),
        TerrainKind::Mountains => (Factor::Mountains, cover.mountains),
        TerrainKind::RoughIce => (Factor::RoughIce, cover.rough_ice),
        _ => (Factor::Hills, 0),
    };
    let wooded = ground.vegetation.is_forest();
    let forest = (Factor::Forest, if wooded { cover.forest } else { 0 });
    let ground = if forest.1 > relief.1 { forest } else { relief };
    let seated = theatre.seats().any(|seat| seat == (tile, defender.owner()));
    let fort = outposts::shelter_of(theatre, defender);

    let mut shifts = vec![ground];
    if seated {
        shifts.push((Factor::Settlement, cover.settlement));
    }
    shifts.push((Factor::Fort, fort));
    if experience::is_dug_in(theatre, defender) {
        shifts.push((Factor::DugIn, cover.dug_in));
    }
    let mut shifts: Vec<(Factor, i8)> = shifts
        .into_iter()
        .map(|(factor, lowered)| (factor, -(lowered as i8)))
        .collect();
    if attacker_armored {
        let uneven = matches!(relief.0, Factor::Mountains | Factor::RoughIce);
        if wooded || uneven || seated || fort > 0 {
            shifts.push((Factor::Armor, -(rules.armor.rough as i8)));
        } else if !defender_armored {
            shifts.push((Factor::Armor, rules.armor.open as i8));
        }
    }
    shifts.retain(|&(_, shift)| shift != 0);
    shifts
}

/// How much better the odds are for a unit that hunts in packs, for every other one of its nation's that does and
/// is next to the one it attacks, fit to fight: as much as the scenario allows.
fn pack_bonus(theatre: &impl Theatre, rules: &CombatRules, attacker: &Unit, defender: &Unit) -> u8 {
    let hunts = |unit: &Unit| {
        let template = theatre.unit_template(unit.template());
        template.is_some_and(UnitTemplate::hunts_in_packs)
    };
    if rules.pack == 0 || !hunts(attacker) {
        return 0;
    }
    let shape = theatre.shape();
    let others = theatre.units().filter(|(_, unit)| {
        unit.owner() == attacker.owner()
            && unit.position() != attacker.position()
            && shape.distance(unit.position(), defender.position()) == 1
            && unit.strength().active() > 0
            && hunts(unit)
    });
    others.take(usize::from(rules.pack)).count() as u8
}

/// Where a unit attacked from `from` falls back to: a free tile away from its enemies, as far as it goes in a
/// turn. One its nation supplies if there is any, then the nearest, then the farthest from the attack.
fn way_out(
    theatre: &impl Theatre,
    from: CubeCoords,
    id: UnitId,
    unit: &Unit,
) -> Option<CubeCoords> {
    let obstacles = Obstacles::facing(theatre, id);
    let shape = theatre.shape();
    let points = experience::movement_of(theatre, unit);
    let spread = movement::spread(
        shape,
        unit.position(),
        points.saturating_mul(movement::POINT),
        |at, onto, left| {
            let step = movement::step_cost(theatre, &obstacles, at, onto, left);
            let (cost, entered) = step.ok()?;
            let index = shape.index_of(entered)?;
            let clear = obstacles.stop(index).is_none() && shape.distance(from, entered) > 1;
            clear.then_some((cost, entered))
        },
    );
    spread
        .into_iter()
        .filter_map(|(index, (cost, _))| Some((index, cost, shape.coords_at(index)?)))
        .filter(|&(_, _, coords)| coords != unit.position())
        .min_by_key(|&(index, cost, coords)| {
            let supplied = theatre.supplies(unit.owner(), index);
            let away = shape.distance(from, coords);
            (!supplied, cost, std::cmp::Reverse(away), index)
        })
        .map(|(_, _, coords)| coords)
}

/// What comes of `unit` attacking `target`, for the nation that commands it: `Ok(None)` when either is not
/// there, or is not its to ask about.
///
/// Told out of what the nation knows, like `movement::reachable`: units out of its sight are not reckoned with,
/// and a rival's fort is taken to work.
pub fn forecast(
    world: &World,
    viewer: NationId,
    unit: UnitId,
    target: UnitId,
) -> Result<Option<Forecast>, AttackRefusal> {
    let theatre = KnownTo {
        world,
        nation: viewer,
    };
    let commanded = theatre.unit(unit);
    if commanded.is_none_or(|unit| unit.owner() != viewer) {
        return Ok(None);
    }
    weigh_up(&theatre, unit, target)
}

/// What comes of a unit attacking another on a field: `Ok(None)` when either is not there.
pub fn weigh_up(
    theatre: &impl Theatre,
    unit: UnitId,
    target: UnitId,
) -> Result<Option<Forecast>, AttackRefusal> {
    let Some((attacker, defender)) = theatre.unit(unit).zip(theatre.unit(target)) else {
        return Ok(None);
    };
    let clash = Clash::weigh(theatre, attacker, target, defender)?;
    let rules = clash.rules;
    let defender_loses = rules.chances(rules.defender_loses, clash.odds);
    let destroyed: u32 = defender_loses
        .iter()
        .filter(|chance| chance.companies >= clash.remaining)
        .map(|chance| u32::from(chance.percent))
        .sum();
    // out of hundredths of a percent, to the nearest
    let falls_back = ((100 - destroyed) * clash.leaves() + 5_000) / 10_000;
    Ok(Some(Forecast {
        odds: clash.odds,
        attack: clash.attack,
        defence: clash.defence,
        attacker_loses: rules.chances(rules.attacker_loses, clash.odds),
        defender_loses,
        destroyed: destroyed as u8,
        falls_back: falls_back as u8,
        overruns: clash.overruns,
        worn: clash.worn,
        cornered: clash.way_out.is_none(),
        factors: clash.factors,
    }))
}

/// What an attack would come to on a field, on average: for a plan to go on from. `Ok(None)` when either unit is
/// not there.
pub fn play_out(
    theatre: &impl Theatre,
    unit: UnitId,
    target: UnitId,
) -> Result<Option<Blow>, AttackRefusal> {
    let Some((attacker, defender)) = theatre.unit(unit).zip(theatre.unit(target)) else {
        return Ok(None);
    };
    let clash = Clash::weigh(theatre, attacker, target, defender)?;
    Ok(Some(clash.settle_on_average()))
}

/// Every enemy next to a unit that the nation commanding it sees, in ID order, with what would come of
/// attacking it, or why it cannot be: see `forecast`. None for a unit that is not the viewer's.
pub fn targets_of(
    world: &World,
    viewer: NationId,
    unit: UnitId,
) -> Vec<(UnitId, Result<Forecast, AttackRefusal>)> {
    let Some(attacker) = world
        .units()
        .get(unit)
        .filter(|unit| unit.owner() == viewer)
    else {
        return Vec::new();
    };
    world
        .units()
        .iter()
        .filter(|(_, other)| other.owner() != viewer)
        .filter(|(_, other)| {
            world
                .shape()
                .distance(other.position(), attacker.position())
                == 1
        })
        .filter_map(|(target, _)| {
            let told = forecast(world, viewer, unit, target).transpose()?;
            Some((target, told))
        })
        .collect()
}

/// Have a unit attack another, there and then, and tell of it.
///
/// Drawn from a stream of the attack's own: how one fight goes never depends on what any other drew.
pub fn attack(
    world: &mut WorldMut<'_>,
    unit: UnitId,
    target: UnitId,
    events: &mut EventBuffer,
) -> Result<(), AttackRefusal> {
    let state = world.world();
    let units = state.units();
    let (Some(attacker), Some(defender)) = (units.get(unit), units.get(target)) else {
        return Ok(());
    };
    let theatre = Truth(state);
    let clash = Clash::weigh(&theatre, attacker, target, defender)?;
    let rules = clash.rules;

    // all of them drawn whatever comes of it, and always in this order
    let mut rng = state.next_attack_rng();
    let [attacker_swing, defender_swing, falling_swing] =
        [(); 3].map(|()| rules.draw_swing(&mut rng));
    let [falling, overrunning] = [(); 2].map(|()| rng.random_range(0..100u8));
    let blow = clash.settle(
        [
            rules.attacker_loses.at(clash.odds + attacker_swing),
            rules.defender_loses.at(clash.odds + defender_swing),
        ],
        falling < rules.falls_back.at(clash.pressure() + falling_swing),
        overrunning < clash.overruns,
    );

    let index_of = |coords| state.tile_index(coords).unwrap_or_default();
    let side = |id, unit: &Unit, damage: Damage| Side {
        unit: id,
        nation: unit.owner(),
        tile: index_of(unit.position()),
        lost: damage.lost.min(unit.strength().remaining()),
        suppressed: damage.suppressed.min(unit.strength().active()),
        destroyed: damage.lost >= unit.strength().remaining(),
    };
    let fight = Fight {
        odds: clash.odds,
        attacker: side(unit, attacker, blow.attacker),
        defender: side(target, defender, blow.defender),
        fell_back: blow.fell_back.map(index_of),
        cornered: blow.cornered,
        again: blow.again,
    };

    let attacked = defender.template().clone();
    let fighters = [attacker, defender].map(|unit| Fighter::of(state, unit));
    let helpers = helpers_against(state, unit, attacker.owner(), defender);
    world.count_attack();
    if let Some(suffering) = world.nation_mut(fight.defender.nation) {
        suffering.attacks_suffered_mut().count(&fight, attacked);
    }
    if let Some(attacker) = world.unit_mut(unit) {
        blow.spend(attacker);
    }
    if let Some(defender) = world.unit_mut(target) {
        blow.shake(defender);
        defender.attacked_by(unit);
    }
    let tiles = [
        Some(fight.attacker.tile),
        Some(fight.defender.tile),
        fight.fell_back,
    ];
    for tile in tiles.into_iter().flatten() {
        world.mark_tile_index(tile);
    }
    // whoever is destroyed is told of after the attack that did it
    events.push(GameEvent::UnitAttacked(fight));
    truces::break_off(world, fight.defender.nation, fight.attacker.nation, events);
    damage_unit(world, unit, blow.attacker, events);
    damage_unit(world, target, blow.defender, events);
    experience::learn_from_fight(world, &fight, fighters, &helpers, events);
    Ok(())
}

/// The others of an attacker's nation that attacked the defender before it, since the turn began.
fn helpers_against(
    world: &World,
    attacker: UnitId,
    nation: NationId,
    defender: &Unit,
) -> Vec<UnitId> {
    let others = defender.assailants().iter().copied();
    others
        .filter(|&other| other != attacker)
        // the ID of one that is gone may be another nation's by now
        .filter(|&other| {
            let unit = world.units().get(other);
            unit.is_some_and(|unit| unit.owner() == nation)
        })
        .collect()
}

/// What out of supply does to a nation's units as its turn begins, past what `logistics` makes of it: from a
/// turn on, no company of theirs fights any longer, and from a later one those next to an enemy lose some.
pub fn wear_unsupplied(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let state = world.world();
    let Some(rules) = state.combat_rules() else {
        return;
    };
    let enemies: BTreeSet<TileIndex> = state
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() != nation)
        .flat_map(|(_, unit)| state.tiles_within(unit.position(), ZONE_REACH))
        .collect();
    let worn: Vec<(UnitId, TileIndex, Damage)> = state
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() == nation)
        .filter_map(|(id, unit)| {
            let shortage = shortage_for(rules, bonuses_of(&Truth(state), unit));
            if unit.turns_unsupplied() < shortage.suppressed {
                return None;
            }
            let tile = state.tile_index(unit.position())?;
            let losing = unit.turns_unsupplied() >= shortage.losing && enemies.contains(&tile);
            let lost = if losing { shortage.loses } else { 0 };
            let damage = Damage {
                lost: lost.min(unit.strength().remaining()),
                suppressed: unit.strength().active().saturating_sub(lost),
            };
            (damage != Damage::default()).then_some((id, tile, damage))
        })
        .collect();
    for (unit, tile, damage) in worn {
        if damage.lost > 0 {
            events.push(GameEvent::UnitStarved {
                nation,
                unit,
                tile,
                lost: damage.lost,
            });
        }
        damage_unit(world, unit, damage, events);
    }
}

/// The tiles in the zone of control of an enemy of `nation`.
pub fn zones(theatre: &impl Theatre, nation: NationId) -> BTreeSet<TileIndex> {
    let Some(rules) = theatre.combat_rules() else {
        return BTreeSet::new();
    };
    let shape = theatre.shape();
    theatre
        .units()
        .filter(|(_, unit)| unit.owner() != nation && holds_ground(rules, unit))
        .filter_map(|(_, unit)| shape.index_of(unit.position()))
        .flat_map(|tile| tiles_within(shape, tile, ZONE_REACH))
        .collect()
}

/// Those as things stand, for supply. What the nation knows of them is `known_zones`.
pub fn zones_against(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    zones(&Truth(world), nation)
}

/// The tiles where a nation has to expect an enemy to stop it: in the zones of the units it sees.
pub fn known_zones(world: &World, nation: NationId) -> BTreeSet<TileIndex> {
    zones(&KnownTo { world, nation }, nation)
}

/// Whether a unit holds the ground it stands on, by the rules of its field: without any, none does.
pub fn is_holding(theatre: &impl Theatre, unit: &Unit) -> bool {
    theatre
        .combat_rules()
        .is_some_and(|rules| holds_ground(rules, unit))
}

/// Whether a unit has a zone of control: one that just fell back has none until a new turn begins.
fn holds_ground(rules: &CombatRules, unit: &Unit) -> bool {
    unit.strength().active() >= rules.zone_companies && !unit.has_fallen_back()
}

/// Those of `zones` where a nation's supply is stopped: not where a unit of its own stands, which keeps the
/// way open, nor on its settlements or its lairs, which supply starts from.
pub fn stopping_supply(
    world: &World,
    nation: NationId,
    mut zones: BTreeSet<TileIndex>,
) -> BTreeSet<TileIndex> {
    if zones.is_empty() {
        return zones;
    }
    let units = world
        .units()
        .iter()
        .map(|(_, unit)| (unit.owner(), unit.position()));
    let seats = world
        .settlements()
        .iter()
        .map(|(_, seat)| (seat.owner(), seat.position()));
    let lairs = lairs_of(world, nation).map(|(_, lair)| (nation, lair.position()));
    for (owner, position) in units.chain(seats).chain(lairs) {
        if owner == nation
            && let Some(index) = world.tile_index(position)
        {
            zones.remove(&index);
        }
    }
    zones
}

#[cfg(test)]
mod tests;

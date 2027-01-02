//! Lairs: where raiders live - a camp, a nest.
//!
//! A lair is an outpost nobody can order. Like one, it stands away from any settlement, holds its tile, and watches
//! and shelters as its level says. But it supplies itself and needs nothing, and whoever enters it destroys it
//! rather than takes it, its raiders with it, wherever they are.
//!
//! Those that guard it are there from the start, the first of them on its very tile. They go on no raid.
//!
//! It lives off the nation nearest to it: as its side's turn begins, it gathers strength by what the scenario makes
//! of that nation, and spends some on guards in place of those it lost. Left alone, it rises from level to level, and
//! founds others from the last ones.

use std::collections::{BTreeMap, BTreeSet};

use rand::seq::IndexedRandom;

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        rng::GameRng,
        state::{TileIndex, World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
    simulation::{
        buildings::Building,
        effects::Figure,
        experience::{self, Deed},
        fog::TileVisibility,
        ids::{BuildingId, NationId, SimulationID, UnitId},
        incidents::consequences::{Consequence, foresee},
        logistics,
        military::Unit,
        movement, outposts,
        recruiting::room_near,
        research, storage,
        storage::Storage,
    },
};

use super::{
    Founding, Gathering, LairLevel, are_raiders, complaint, prey,
    raids::{self, Bearing, Raid},
    side_of, truces, weighed,
};

/// How far from its lair a raider comes out, at most.
pub const LAIR_GROUND: u32 = 2;

/// What a lair has gathered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lair {
    strength: u32,
    /// The turns it spent at its level, or since it last founded another.
    age: u16,
    /// What its raiders brought back.
    loot: Storage,
    /// The raid it has under way.
    raid: Option<Raid>,
}

impl Lair {
    pub fn strength(&self) -> u32 {
        self.strength
    }

    pub fn age(&self) -> u16 {
        self.age
    }

    pub fn loot(&self) -> &Storage {
        &self.loot
    }

    pub fn raid(&self) -> Option<&Raid> {
        self.raid.as_ref()
    }

    pub(super) fn raid_mut(&mut self) -> Option<&mut Raid> {
        self.raid.as_mut()
    }

    /// Spend this much strength on a raid.
    pub(super) fn start_raid(&mut self, strength: u32, raid: Raid) {
        self.strength = self.strength.saturating_sub(strength);
        self.raid = Some(raid);
    }

    pub(super) fn end_raid(&mut self) {
        self.raid = None;
    }

    /// Keep what its raiders bring back, and the strength it gives them.
    pub(super) fn take_in(&mut self, goods: &Storage, strength: u32) {
        for (&resource, &amount) in goods {
            let held = self.loot.entry(resource).or_default();
            *held = held.saturating_add(amount);
        }
        self.strength = self.strength.saturating_add(strength);
    }
}

/// The lairs of a side, in ID order.
pub fn lairs_of(world: &World, nation: NationId) -> impl Iterator<Item = (BuildingId, &Building)> {
    let buildings = world.buildings().iter();
    buildings
        .filter(move |(_, building)| building.owner() == nation && building.as_lair().is_some())
}

/// Every lair there is, whosever it is.
fn all_lairs(world: &World) -> impl Iterator<Item = (BuildingId, &Building)> {
    let buildings = world.buildings().iter();
    buildings.filter(|(_, building)| building.as_lair().is_some())
}

/// What a lair's level is for its raiders.
pub fn level_of<'a>(world: &'a World, lair: &Building) -> Option<&'a LairLevel> {
    let levels = &side_of(world, lair.owner())?.levels;
    levels.get(usize::from(lair.level()).checked_sub(1)?)
}

/// The nation a lair on a tile lives off: that of the nearest settlement, the shortest way round the map.
pub fn prey_near(world: &World, tile: CubeCoords) -> Option<NationId> {
    let shape = world.shape();
    let seats = world.settlements().iter();
    seats
        .filter(|(_, seat)| prey(world).any(|(nation, _)| nation == seat.owner()))
        .min_by_key(|(id, seat)| (shape.distance(seat.position(), tile), *id))
        .map(|(_, seat)| seat.owner())
}

/// How many lairs live off a nation, whosever they are.
pub fn lairs_by(world: &World, nation: NationId) -> u32 {
    all_lairs(world)
        .filter(|(_, lair)| prey_near(world, lair.position()) == Some(nation))
        .count() as u32
}

/// Found a lair of a side's, standing at a level, with those that guard it. Nobody, if the nation is no side of
/// raiders.
pub fn found(
    world: &mut WorldMut<'_>,
    nation: NationId,
    tile: CubeCoords,
    level: u8,
) -> Option<BuildingId> {
    let template = side_of(world.world(), nation)?.lair.clone();
    let lair = world.insert_building(Building::lair(template, nation, tile, level));
    world.count_raiders_draw();
    outposts::settle_in(world, lair);
    let state = world.world();
    let building = state.buildings().get(lair);
    let level = building.and_then(|building| level_of(state, building));
    for guard in level.map_or(Vec::new(), |level| level.guards.clone()) {
        // they came with it
        raise(world, lair, &guard, 0);
    }
    // it is supplied from there on, which is no news of any of its others'
    logistics::resupply_nations(world, &[nation], &mut EventBuffer::new());
    Some(lair)
}

/// Open the turn of a side of raiders' lairs: each gathers strength, grows, takes back those who are home from a
/// raid, raises who guards it and has its raid get on, and new ones are founded.
pub fn begin_turn(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    if side_of(world.world(), nation).is_none() {
        return;
    }
    let lairs: Vec<BuildingId> = lairs_of(world.world(), nation).map(|(id, _)| id).collect();
    for lair in lairs {
        gather(world, lair, events);
        raids::run(world, lair, events);
        rest(world, lair);
        raise_guards(world, lair);
        if let Some(tile) = spread(world, lair) {
            settle(world, nation, tile, events);
        }
    }
    for tile in come_back(world, nation) {
        settle(world, nation, tile, events);
    }
}

/// Have a lair gather a turn's strength, as much as it keeps, and rise once it is time.
fn gather(world: &mut WorldMut<'_>, id: BuildingId, events: &mut EventBuffer) {
    let state = world.world();
    let Some((lair, level, pace)) = state.buildings().get(id).and_then(|lair| {
        let level = level_of(state, lair)?;
        Some((lair, level, state.raider_pace()?))
    }) else {
        return;
    };
    let nation = lair.owner();
    let prey = prey_near(state, lair.position()).and_then(|prey| weighed(state, prey));
    // with nobody left to live off, it stays as it is
    let side = state.nations().get(nation).zip(prey);
    let gathered = side.map_or(Ok(0), |(side, prey)| {
        pace.gathered(&Gathering {
            side: side.definition().clone(),
            level: lair.level(),
            turn: state.turn(),
            prey,
        })
    });
    let (keeps, rises_after) = (level.keeps, level.rises_after);
    let gathered = gathered.unwrap_or_else(|message| {
        events.push(complaint(nation, message));
        0
    });
    let Some(building) = world.building_mut(id) else {
        return;
    };
    let Some(lair) = building.lair_mut() else {
        return;
    };
    // what its raiders brought on top of what it keeps is not lost
    let most = keeps.max(lair.strength);
    lair.strength = lair.strength.saturating_add(gathered).min(most);
    lair.age = lair.age.saturating_add(1);
    if rises_after.is_some_and(|turns| lair.age >= turns) {
        lair.age = 0;
        building.rise();
    }
}

/// The raiders of a lair, wherever they are.
pub fn raiders_of(world: &World, lair: BuildingId) -> impl Iterator<Item = (UnitId, &Unit)> {
    let units = world.units().iter();
    units.filter(move |(_, unit)| unit.home() == Some(lair))
}

/// Have those of a lair's raiders that are home and on no raid rest: each has one of the companies it lost replaced,
/// for its share of what the unit takes, and those the lair has no use for as guards give it back their strength.
fn rest(world: &mut WorldMut<'_>, id: BuildingId) {
    let state = world.world();
    let Some((lair, guards, side)) = state.buildings().get(id).and_then(|lair| {
        let guards = level_of(state, lair)?.guards.clone();
        Some((lair, guards, side_of(state, lair.owner())?))
    }) else {
        return;
    };
    let mut wanted = guards;
    let mut left = lair.as_lair().map_or(0, Lair::strength);
    let (mut healed, mut back) = (Vec::new(), Vec::new());
    for (raider, unit) in raiders_of(state, id) {
        if unit.is_raiding() || !raids::is_home(state, unit, lair.position()) {
            continue;
        }
        let price = side.units.get(unit.template());
        let price = price.map_or(0, |price| price.strength);
        let strength = unit.strength();
        let companies = u32::from(strength.remaining() + strength.lost()).max(1);
        let guard = wanted.iter().position(|guard| guard == unit.template());
        if let Some(guard) = guard {
            wanted.swap_remove(guard);
            if strength.lost() > 0 && left >= price / companies {
                left -= price / companies;
                healed.push(raider);
            }
        } else {
            left += price * u32::from(strength.remaining()) / companies;
            back.push(raider);
        }
    }
    for raider in healed {
        if let Some(raider) = world.unit_mut(raider) {
            raider.strength_mut().replace();
        }
    }
    for raider in back {
        world.remove_unit(raider);
    }
    if let Some(lair) = world.building_mut(id).and_then(|lair| lair.lair_mut()) {
        lair.strength = left;
    }
}

/// Have a lair raise the first of those that guard it it has not, if it has the strength and the room.
fn raise_guards(world: &mut WorldMut<'_>, id: BuildingId) {
    let state = world.world();
    let Some((guards, side)) = state.buildings().get(id).and_then(|lair| {
        let guards = &level_of(state, lair)?.guards;
        Some((guards, side_of(state, lair.owner())?))
    }) else {
        return;
    };
    let mut standing: BTreeMap<&SimulationID, usize> = BTreeMap::new();
    for (_, unit) in raiders_of(state, id).filter(|(_, unit)| !unit.is_raiding()) {
        *standing.entry(unit.template()).or_default() += 1;
    }
    let missing = guards.iter().find(|&guard| match standing.get_mut(guard) {
        Some(count) if *count > 0 => {
            *count -= 1;
            false
        }
        _ => true,
    });
    if let Some((guard, price)) = missing.and_then(|guard| side.units.get_key_value(guard)) {
        let (guard, strength) = (guard.clone(), price.strength);
        raise(world, id, &guard, strength);
    }
}

/// Have a lair raise a unit next to it for this much strength. `None` if it has not as much, or no room.
pub(super) fn raise(
    world: &mut WorldMut<'_>,
    id: BuildingId,
    template: &SimulationID,
    strength: u32,
) -> Option<UnitId> {
    let state = world.world();
    let building = state.buildings().get(id)?;
    let left = building.as_lair()?.strength.checked_sub(strength)?;
    let template = state.unit_template(template)?;
    let place = room_near(state, building.position(), template.climbs(), LAIR_GROUND)?;
    let unit = Unit::recruit(template, building.owner(), place).of_lair(id);
    world.building_mut(id)?.lair_mut()?.strength = left;
    Some(world.insert_unit(unit))
}

/// Where a lair founds another, if it is time and there is a place.
fn spread(world: &mut WorldMut<'_>, id: BuildingId) -> Option<CubeCoords> {
    let state = world.world();
    let building = state.buildings().get(id)?;
    let founding = level_of(state, building)?.spreads?;
    if building.as_lair()?.age < founding.after || !has_room_by(state, building.position())? {
        return None;
    }
    let tile = site_around(state, building.position(), founding)?;
    world.building_mut(id)?.lair_mut()?.age = 0;
    Some(tile)
}

/// Whether the nation a tile is nearest to has fewer lairs around than there are at most.
fn has_room_by(world: &World, tile: CubeCoords) -> Option<bool> {
    let prey = prey_near(world, tile)?;
    Some(lairs_by(world, prey) < world.raider_rules()?.most)
}

/// Where a side comes back, by the nations that have gone without any of its lairs for long enough.
fn come_back(world: &mut WorldMut<'_>, nation: NationId) -> Vec<CubeCoords> {
    let state = world.world();
    let Some((founding, most)) = side_of(state, nation)
        .and_then(|side| side.returns)
        .zip(state.raider_rules().map(|rules| rules.most))
    else {
        return Vec::new();
    };
    let around: BTreeSet<NationId> = lairs_of(state, nation)
        .filter_map(|(_, lair)| prey_near(state, lair.position()))
        .collect();
    let before = state.nations().get(nation).and_then(|it| it.raiders());
    let turns_alone = |prey: NationId| -> u16 {
        let before = before.and_then(|before| before.left_alone.get(&prey));
        before.map_or(1, |before| before.saturating_add(1))
    };
    let left_alone: BTreeMap<NationId, u16> = prey(state)
        .filter(|(prey, _)| !around.contains(prey))
        .map(|(prey, _)| (prey, turns_alone(prey)))
        .collect();
    let due = left_alone
        .iter()
        .filter(|&(_, &turns)| turns >= founding.after);
    let sites = due
        .filter(|&(&prey, _)| lairs_by(state, prey) < most)
        .filter_map(|(&prey, _)| {
            let capital = state.nations().get(prey)?.capital()?;
            let capital = state.settlements().get(capital)?.position();
            site_around(state, capital, founding)
        })
        .collect();
    if let Some(raiders) = world
        .nation_mut(nation)
        .and_then(|nation| nation.raiders_mut())
    {
        raiders.left_alone = left_alone;
    }
    sites
}

/// Found a lair somewhere, and have the nation it lives off hear of it.
fn settle(world: &mut WorldMut<'_>, nation: NationId, tile: CubeCoords, events: &mut EventBuffer) {
    let Some(building) = found(world, nation, tile, 1) else {
        return;
    };
    let state = world.world();
    if let Some(prey) = prey_near(state, tile) {
        events.push(GameEvent::LairFounded {
            nation: prey,
            from: nation,
            building,
            side: Bearing::from_capital(state, prey, tile),
        });
    }
}

/// A tile for a lair, this far from another on foot: next to a deposit if there is one, drawn out of them all.
fn site_around(world: &World, center: CubeCoords, founding: Founding) -> Option<CubeCoords> {
    let sites: Vec<CubeCoords> = on_foot(world, center, founding.farthest)
        .into_iter()
        .filter(|&(_, steps)| steps >= founding.nearest)
        .filter(|&(tile, _)| is_site(world, tile))
        .map(|(tile, _)| tile)
        .collect();
    let shape = world.shape();
    let rich: Vec<CubeCoords> = sites
        .iter()
        .copied()
        .filter(|&site| shape.neighbors(site).any(|tile| has_deposit(world, tile)))
        .collect();
    let sites = if rich.is_empty() { sites } else { rich };
    let mut rng: GameRng = world.next_raiders_rng();
    sites.choose(&mut rng).copied()
}

/// The tiles anyone can walk to from a tile in so many steps at most, with how many each takes, the nearest first.
fn on_foot(world: &World, from: CubeCoords, most: u32) -> Vec<(CubeCoords, u32)> {
    let shape = world.shape();
    let mut seen: BTreeSet<TileIndex> = world.tile_index(from).into_iter().collect();
    let mut ring = vec![from];
    let mut reached = Vec::new();
    for steps in 1..=most {
        let around = ring.iter().flat_map(|&tile| shape.neighbors(tile));
        ring = around
            .filter(|&tile| is_walked(world, tile))
            .filter(|&tile| {
                let index = world.tile_index(tile);
                index.is_some_and(|index| seen.insert(index))
            })
            .collect();
        reached.extend(ring.iter().map(|&tile| (tile, steps)));
    }
    reached
}

fn is_walked(world: &World, tile: CubeCoords) -> bool {
    let ground = world.tile(tile).map(|tile| tile.natural().terrain());
    ground.is_some_and(|ground| movement::is_open_to(false, ground))
}

fn has_deposit(world: &World, tile: CubeCoords) -> bool {
    let ground = world.tile(tile).map(|tile| tile.natural().deposits());
    let mut deposits = ground.into_iter().flatten();
    deposits.any(|&deposit| {
        let deposit = world.deposits().get(deposit);
        deposit.is_some_and(|deposit| deposit.amount() > 0)
    })
}

/// Whether a lair can be founded on a tile: on nobody's land, away from all that is built and from every other lair,
/// and out of everyone's sight.
fn is_site(world: &World, tile: CubeCoords) -> bool {
    let Some((rules, (index, ground))) = world
        .raider_rules()
        .zip(world.tile_index(tile).zip(world.tile(tile)))
    else {
        return false;
    };
    let artificial = ground.artificial();
    if artificial.owner().is_some()
        || !artificial.buildings().is_empty()
        || artificial.settlement().is_some()
        || has_deposit(world, tile)
    {
        return false;
    }
    let shape = world.shape();
    let is_near = |position, tiles| shape.distance(position, tile) < tiles;
    let seats = world.settlements().iter();
    let mut seats = seats.map(|(_, seat)| seat.position());
    if seats.any(|seat| is_near(seat, rules.clear_of)) {
        return false;
    }
    let outposts = world.buildings().iter();
    let mut outposts = outposts.filter(|(_, building)| building.is_outpost());
    if outposts.any(|(_, outpost)| {
        let away = match outpost.as_lair() {
            Some(_) => rules.apart,
            None => rules.clear_of,
        };
        is_near(outpost.position(), away)
    }) {
        return false;
    }
    let mut units = world.units().iter();
    if units.any(|(_, unit)| world.tile_index(unit.position()) == Some(index)) {
        return false;
    }
    world.contenders().all(|(nation, _)| {
        let fog = world.fog_of(nation);
        fog.is_none_or(|fog| fog.visibility(index as usize) != TileVisibility::Visible)
    })
}

/// What to make of what raiders stole, telling what is in their lair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loot {
    Counted,
    /// For one that cannot know of it.
    Left,
}

/// What a nation would find in a lair, as far as it has room for it.
pub fn found_in(world: &World, nation: NationId, lair: &Building, loot: Loot) -> Vec<Consequence> {
    let reward = level_of(world, lair).map(|level| level.reward.clone());
    let reward = reward.unwrap_or_default();
    let mut goods = reward.goods;
    let stolen = lair.as_lair().filter(|_| loot == Loot::Counted);
    for (&resource, &amount) in stolen.into_iter().flat_map(Lair::loot) {
        let held = goods.entry(resource).or_default();
        *held = held.saturating_add(amount);
    }
    let goods = goods.into_iter().filter(|&(_, amount)| amount > 0);
    let mut list: Vec<Consequence> = goods
        .map(|(resource, amount)| Consequence::gain(resource, amount))
        .collect();
    if reward.research > 0 && !world.technologies().is_empty() {
        list.push(Consequence::Research {
            points: reward.research,
            lost: 0,
        });
    }
    foresee(world, nation, &Storage::new(), &list)
}

/// Have a unit that entered a lair destroy it: its raiders are gone with it, and what is there is the unit's
/// nation's - or its own lair's, for a raider.
pub fn clear(world: &mut WorldMut<'_>, id: BuildingId, by: UnitId, events: &mut EventBuffer) {
    let state = world.world();
    let Some((lair, unit)) = state.buildings().get(id).zip(state.units().get(by)) else {
        return;
    };
    let (nation, home) = (unit.owner(), unit.home());
    let (from, level) = (lair.owner(), lair.level());
    let tile = state.tile_index(lair.position()).unwrap_or_default();
    let loot = lair.as_lair().map(|lair| lair.loot.clone());
    let came = match are_raiders(state, nation) {
        true => Vec::new(),
        false => found_in(state, nation, lair, Loot::Counted),
    };
    let scattered: Vec<UnitId> = raiders_of(state, id).map(|(unit, _)| unit).collect();

    truces::break_off(world, from, nation, events);
    raids::end(world, id);
    for unit in scattered {
        world.remove_unit(unit);
    }
    world.remove_building(id);
    for consequence in &came {
        match *consequence {
            Consequence::Gain {
                resource, amount, ..
            } => {
                storage::take_in(world, nation, &[(resource, amount)].into());
            }
            Consequence::Research { points, .. } => {
                research::give(world, nation, Figure::whole(points), events);
            }
            // nothing else is found in one: see `found_in`
            _ => {}
        }
    }
    let home = home.and_then(|home| world.building_mut(home)?.lair_mut());
    if let Some((home, loot)) = home.zip(loot) {
        home.take_in(&loot, 0);
    }
    events.push(GameEvent::LairCleared {
        nation,
        from,
        building: id,
        tile,
        level,
        came,
    });
    let raiders = world.world().nations().get(from);
    if let Some(raiders) = raiders.map(|raiders| raiders.definition().clone()) {
        experience::learn(world, by, &Deed::ClearedLair { raiders, level }, events);
    }
    logistics::resupply_nations(world, &[nation, from], events);
}

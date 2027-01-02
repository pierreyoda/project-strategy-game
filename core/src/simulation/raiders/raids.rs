//! Raids: what raiders do to nations, several together and never out of nowhere.
//!
//! A lair spends strength on a raid, which gathers around it for some turns, while the nation it is against hears
//! that it does and from which side it will come. Then it sets out, and its raiders go where they like until one of
//! them sacks a settlement: that is the end of it, as is the loss of them all. Away from a raid, a raider keeps to
//! the ground around its lair, or is on its way back and harms nobody.
//!
//! What they enter they do not keep. A settlement is sacked, by what the scenario makes of it, and left alone for a
//! while; an outpost is razed.

use std::collections::BTreeMap;

use rand::seq::SliceRandom;

use crate::{
    game::{
        GameTurnScalar,
        events::{EventBuffer, GameEvent},
        state::{TileIndex, World, WorldMut},
    },
    hex_map::coordinates::{CubeCoords, OffsetCoords},
    simulation::{
        conquest::{PrizeOf, prize_on},
        fog::TileVisibility,
        ids::{BuildingId, NationId, SettlementId, SimulationID, UnitId},
        logistics,
        military::Unit,
        outposts,
        resources::{Resource, ResourceDataStore},
        settlements::{Settlement, SettlementStage},
        storage::{self, Storage},
    },
};

use super::{
    RaiderPace,
    lairs::{self, LAIR_GROUND, raiders_of},
    side_of, truces,
};

/// A raid of a lair's, from the order on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raid {
    /// The nation it is against.
    pub on: NationId,
    /// The tile of the settlement or the outpost it is after.
    pub target: TileIndex,
    /// The turn it sets out on.
    pub sets_out: GameTurnScalar,
    /// The raiders that have yet to come out.
    pub(super) coming: Vec<SimulationID>,
    /// Whether any was seen away from the lair: once they are all back from there, it is over.
    pub(super) has_left: bool,
}

impl Raid {
    pub fn is_out(&self, turn: GameTurnScalar) -> bool {
        turn >= self.sets_out
    }
}

/// A raid on a nation, as it is told of it: what for, and about when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidAhead {
    /// Whose it is.
    pub from: NationId,
    pub target: CubeCoords,
    /// Where it comes from, seen from its target.
    pub side: Bearing,
    /// The turns left before it sets out: none once it has.
    pub sets_out_in: GameTurnScalar,
    /// The lair it comes from, for a nation that explored the ground it is on.
    pub lair: Option<CubeCoords>,
    /// How many raiders it counts, for one that watches them gather there.
    pub count: Option<u32>,
}

/// A settlement about to be sacked, as the scenario's rules weigh it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SackedSettlement {
    pub settlement: SettlementId,
    pub stage: SettlementStage,
    pub capital: bool,
    /// Its people, across its population groups.
    pub population: u32,
}

/// What a sack comes to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sack {
    /// How much of each of its nation's stocks is carried off, out of 100.
    pub stolen: BTreeMap<Resource, u8>,
    /// How many of its people leave, out of 100.
    pub leaving: u8,
    /// How many of its buildings are razed.
    pub razed: u8,
    /// The strength it gives the raiders' lair.
    pub strength: u32,
}

/// Where something is, seen from somewhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bearing {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Bearing {
    /// Where a tile is, seen from a nation's capital.
    pub fn from_capital(world: &World, nation: NationId, tile: CubeCoords) -> Option<Self> {
        let capital = world.nations().get(nation)?.capital()?;
        Self::between(world, world.settlements().get(capital)?.position(), tile)
    }

    /// The one from a tile to another, the shortest way round the map. `None` for the same one.
    pub fn between(world: &World, from: CubeCoords, to: CubeCoords) -> Option<Self> {
        let shape = world.shape();
        let [from, to] = [from, to].map(|tile| shape.wrap(tile).map(OffsetCoords::from));
        let (from, to) = from.zip(to)?;
        // in half tiles, every other row being half a tile further
        let along = |tile: OffsetCoords| 2 * i32::from(tile.col()) + i32::from(tile.row() & 1);
        let lap = 2 * i32::from(shape.columns());
        let east = (along(to) - along(from)).rem_euclid(lap);
        let east = if 2 * east > lap { east - lap } else { east };
        let south = i32::from(to.row()) - i32::from(from.row());
        // a row is the square root of 3 half tiles high, and the sectors part 22.5 degrees from each axis, whose
        // tangent is 5/12
        let (x, y) = (east * 1_000, south * 1_732);
        let is_flat = |rise: i32, run: i32| 12 * rise.abs() < 5 * run.abs();
        Some(match (x.signum(), y.signum()) {
            (0, 0) => return None,
            (1, _) if is_flat(y, x) => Self::East,
            (-1, _) if is_flat(y, x) => Self::West,
            (_, 1) if is_flat(x, y) => Self::South,
            (_, -1) if is_flat(x, y) => Self::North,
            (1, 1) => Self::SouthEast,
            (1, _) => Self::NorthEast,
            (_, 1) => Self::SouthWest,
            _ => Self::NorthWest,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::NorthEast => "north-east",
            Self::East => "east",
            Self::SouthEast => "south-east",
            Self::South => "south",
            Self::SouthWest => "south-west",
            Self::West => "west",
            Self::NorthWest => "north-west",
        }
    }
}

/// The raids there are against a nation, gathering or out, each with the lair it comes from.
pub fn raids_on(world: &World, nation: NationId) -> impl Iterator<Item = (BuildingId, &Raid)> {
    let buildings = world.buildings().iter();
    buildings
        .filter_map(|(id, building)| Some((id, building.as_lair()?.raid()?)))
        .filter(move |(_, raid)| raid.on == nation)
}

/// The raids on a nation, as it is told of them.
pub fn told_to(world: &World, nation: NationId) -> impl Iterator<Item = RaidAhead> {
    raids_on(world, nation).filter_map(move |(id, raid)| {
        let lair = world.buildings().get(id)?;
        let target = world.tile_coords(raid.target)?;
        let stands = world.tile_index(lair.position())?;
        let fog = world.fog_of(nation)?.visibility(stands as usize);
        let is_gathering = !raid.is_out(world.turn());
        Some(RaidAhead {
            from: lair.owner(),
            target,
            side: Bearing::between(world, target, lair.position())?,
            sets_out_in: raid.sets_out.saturating_sub(world.turn()),
            lair: (fog != TileVisibility::Unexplored).then(|| lair.position()),
            count: (is_gathering && fog == TileVisibility::Visible).then(|| {
                let out = raiders_of(world, id).filter(|(_, unit)| unit.is_raiding());
                // and those that have yet to come out
                (out.count() + raid.coming.len()) as u32
            }),
        })
    })
}

/// Whether raiders can order a raid on a nation: it has few enough on its hands, the last one is not just over, and
/// it did not pay them to go elsewhere.
fn is_open_to_one_more(world: &World, from: NationId, on: NationId) -> bool {
    let Some((rules, nation)) = world.raider_rules().zip(world.nations().get(on)) else {
        return false;
    };
    let respite = u32::from(rules.respite);
    let is_resting = |over: GameTurnScalar| world.turn() < over + respite;
    truces::left(world, from, on).is_none()
        && !nation.raided_on().is_some_and(is_resting)
        && raids_on(world, on).count() < usize::from(rules.at_once)
}

/// Why a settlement is not to be sacked, if it is not: it was a short while ago.
fn is_spared(world: &World, seat: &Settlement) -> bool {
    let spared = world.raider_rules().map_or(0, |rules| rules.spared);
    let sacked = seat.sacked_on();
    sacked.is_some_and(|turn| world.turn() < turn + u32::from(spared))
}

/// Something of someone else's that raiders could raid, as their spies tell it: as it is, wherever they look.
#[derive(Debug)]
pub struct Mark<'a> {
    pub tile: TileIndex,
    pub of: PrizeOf,
    pub owner: NationId,
    /// Whether a lair could be ordered to raid it now, had it the means.
    pub open: bool,
    /// For a settlement: its people, the levels of its buildings, and the credits its nation holds.
    pub people: u32,
    pub industry: u32,
    pub riches: u32,
    /// The units of its nation that are near.
    pub guards: Vec<(UnitId, &'a Unit)>,
}

/// How far from a mark spies count its guards, in tiles.
const GUARDED_WITHIN: u32 = 2;

/// All there is to raid for a side of raiders, the settlements first.
pub fn marks_for(world: &World, nation: NationId) -> Vec<Mark<'_>> {
    let seats = world.settlements().iter();
    let outposts = world.buildings().iter();
    let outposts = outposts.filter(|(_, building)| building.is_outpost());
    let tiles = seats
        .map(|(_, seat)| seat.position())
        .chain(outposts.map(|(_, outpost)| outpost.position()));
    tiles
        .filter_map(|position| {
            let of = prize_on(world, nation, position)?;
            let tile = world.tile_index(position)?;
            let open = target_on(world, nation, position)
                .is_ok_and(|(owner, _)| is_open_to_one_more(world, nation, owner));
            let (owner, seat) = match of {
                PrizeOf::Settlement(id) => {
                    let seat = world.settlements().get(id)?;
                    (seat.owner(), Some((id, seat)))
                }
                PrizeOf::Outpost(id) | PrizeOf::Lair(id) => {
                    (world.buildings().get(id)?.owner(), None)
                }
            };
            let buildings = world.buildings().iter();
            let industry = buildings
                .filter(|(_, building)| {
                    seat.is_some_and(|(id, _)| building.settlement() == Some(id))
                })
                .map(|(_, building)| u32::from(building.level()));
            let stock = world.nations().get(owner)?.resources();
            let units = world.units().iter();
            Some(Mark {
                tile,
                of,
                owner,
                open,
                people: seat.map_or(0, |(_, seat)| world.population_of(seat)),
                industry: industry.sum(),
                riches: seat.map_or(0, |_| stock.quantity_of(Resource::Credits)),
                guards: units
                    .filter(|(_, unit)| {
                        let away = world.shape().distance(unit.position(), position);
                        unit.owner() == owner && away <= GUARDED_WITHIN
                    })
                    .collect(),
            })
        })
        .collect()
}

/// What a raid takes of a lair, or why it cannot be.
pub fn terms_of(
    world: &World,
    nation: NationId,
    lair: BuildingId,
    target: CubeCoords,
    with: &[SimulationID],
) -> Result<(u32, Raid), &'static str> {
    let found = world
        .buildings()
        .get(lair)
        .filter(|building| building.owner() == nation)
        .and_then(|building| {
            Some((
                building,
                building.as_lair()?,
                lairs::level_of(world, building)?,
            ))
        });
    let (Some((building, lair, level)), Some(rules), Some(side)) =
        (found, world.raider_rules(), side_of(world, nation))
    else {
        return Err("it comes from no lair of theirs");
    };
    if lair.raid().is_some() {
        return Err("the lair has one under way");
    }
    if with.is_empty() {
        return Err("nobody goes");
    }
    if with.len() > usize::from(level.sends) {
        return Err("the lair sends no such crowd");
    }
    let mut strength = 0u32;
    for raider in with {
        let price = side.units.get(raider);
        let Some(price) = price.filter(|price| price.level <= building.level()) else {
            return Err("the lair does not raise all of them");
        };
        strength = strength.saturating_add(price.strength);
    }
    if strength > lair.strength() {
        return Err("the lair is not strong enough");
    }
    let (on, target) = target_on(world, nation, target)?;
    if truces::left(world, nation, on).is_some() {
        return Err(PAID);
    }
    if !is_open_to_one_more(world, nation, on) {
        return Err("they have enough to deal with");
    }
    let raid = Raid {
        on,
        target,
        sets_out: world.turn() + u32::from(rules.gathers),
        coming: with.to_vec(),
        has_left: false,
    };
    Ok((strength, raid))
}

/// Whose settlement or outpost there is to raid on a tile.
fn target_on(
    world: &World,
    nation: NationId,
    target: CubeCoords,
) -> Result<(NationId, TileIndex), &'static str> {
    let prize = prize_on(world, nation, target).zip(world.tile_index(target));
    let (prize, tile) = prize.ok_or("there is nothing to raid there")?;
    let owner = match prize {
        PrizeOf::Settlement(id) => world.settlements().get(id).and_then(|seat| {
            let owner = seat.owner();
            (!is_spared(world, seat)).then_some(owner)
        }),
        PrizeOf::Outpost(id) | PrizeOf::Lair(id) => {
            world.buildings().get(id).map(|building| building.owner())
        }
    };
    Ok((
        owner.ok_or("there is nothing left there to take yet")?,
        tile,
    ))
}

/// Have a lair raid something. The nation it is against hears of it there and then.
pub fn order(
    world: &mut WorldMut<'_>,
    nation: NationId,
    lair: BuildingId,
    target: CubeCoords,
    with: &[SimulationID],
    events: &mut EventBuffer,
) -> Result<(), &'static str> {
    let state = world.world();
    let (strength, raid) = terms_of(state, nation, lair, target, with)?;
    let position = state.buildings().get(lair).map(|lair| lair.position());
    let side = position.and_then(|lair| Bearing::between(state, target, lair));
    let gathers = raid.sets_out - state.turn();
    let (on, target) = (raid.on, raid.target);
    if let Some(lair) = world.building_mut(lair).and_then(|lair| lair.lair_mut()) {
        lair.start_raid(strength, raid);
    }
    events.push(GameEvent::RaidGathering {
        nation: on,
        from: nation,
        target,
        // it cannot come from where it goes
        side: side.unwrap_or(Bearing::North),
        turns: gathers as u16,
    });
    Ok(())
}

/// Have the raid of a lair's get on by a turn: some more of its raiders come out, and it is over once none is left
/// or those left are back.
pub(super) fn run(world: &mut WorldMut<'_>, id: BuildingId, events: &mut EventBuffer) {
    let state = world.world();
    let Some((lair, raid)) = state
        .buildings()
        .get(id)
        .and_then(|lair| Some((lair, lair.as_lair()?.raid()?)))
    else {
        return;
    };
    let (turn, from, on) = (state.turn(), lair.owner(), raid.on);
    let lasts = state.raider_rules().map_or(0, |rules| rules.lasts);
    let left = raiders_of(state, id).filter(|(_, unit)| unit.is_raiding());
    let (mut count, mut away) = (0u32, 0u32);
    for (_, unit) in left {
        count += 1;
        away += u32::from(!is_home(state, unit, lair.position()));
    }
    let is_late = turn >= raid.sets_out + u32::from(lasts);
    let is_back = raid.has_left && away == 0;
    // what it was after may be gone, taken, or sacked by others
    let target = state.tile_coords(raid.target);
    let target = target.and_then(|tile| target_on(state, from, tile).ok());
    let is_pointless = target.is_none_or(|(owner, _)| owner != on);
    // the turn it sets out, it is all there still
    let is_over = is_late || is_pointless || raid.coming.is_empty() && (is_back || count == 0);
    if turn > raid.sets_out && is_over {
        end(world, id);
        events.push(GameEvent::RaidOver {
            nation: on,
            from,
            beaten: count == 0,
        });
        return;
    }

    let (coming, sets_out) = (raid.coming.clone(), raid.sets_out);
    if away > 0
        && let Some(lair) = world.building_mut(id).and_then(|lair| lair.lair_mut())
        && let Some(raid) = lair.raid_mut()
    {
        raid.has_left = true;
    }

    // as many every turn until it sets out
    let turns = sets_out.saturating_sub(turn) + 1;
    let share = coming.len().div_ceil(turns as usize);
    for raider in coming.into_iter().take(share) {
        // paid for as it was ordered
        let Some(unit) = lairs::raise(world, id, &raider, 0) else {
            // no room: they come out once there is
            break;
        };
        if let Some(unit) = world.unit_mut(unit) {
            unit.set_raiding(true);
        }
        if let Some(raid) = world
            .building_mut(id)
            .and_then(|lair| lair.lair_mut()?.raid_mut())
        {
            raid.coming.remove(0);
        }
    }
}

/// Have the raid of a lair's be over: its raiders are on their way back, and the nation it was on is left alone.
pub(super) fn end(world: &mut WorldMut<'_>, lair: BuildingId) {
    let state = world.world();
    let (turn, building) = (state.turn(), state.buildings().get(lair));
    let raid = building.and_then(|lair| lair.as_lair()?.raid());
    if let Some(nation) = raid.map(|raid| raid.on).and_then(|on| world.nation_mut(on)) {
        nation.set_raided_on(turn);
    }
    let raiders = raiders_of(world.world(), lair).filter(|(_, unit)| unit.is_raiding());
    let raiders: Vec<UnitId> = raiders.map(|(id, _)| id).collect();
    for raider in raiders {
        if let Some(raider) = world.unit_mut(raider) {
            raider.set_raiding(false);
        }
    }
    if let Some(lair) = world.building_mut(lair).and_then(|lair| lair.lair_mut()) {
        lair.end_raid();
    }
}

/// Whether a raider is on the ground around its lair.
pub(super) fn is_home(world: &World, unit: &Unit, lair: CubeCoords) -> bool {
    world.shape().distance(unit.position(), lair) <= LAIR_GROUND
}

/// What a raider is free to do, by what its lair is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Out on a raid, or of no lair: it does as it likes.
    Free,
    /// Around its lair: it goes no further, and fights whoever comes.
    Home,
    /// On its way back: it harms nobody.
    Back,
}

impl Leave {
    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Home => "home",
            Self::Back => "back",
        }
    }
}

pub fn leave_of(world: &World, unit: &Unit) -> Leave {
    let home = unit.home().and_then(|home| world.buildings().get(home));
    let Some(home) = home else {
        return Leave::Free;
    };
    let raid = home.as_lair().and_then(|lair| lair.raid());
    let is_out = unit.is_raiding() && raid.is_some_and(|raid| raid.is_out(world.turn()));
    if is_out {
        Leave::Free
    } else if is_home(world, unit, home.position()) {
        Leave::Home
    } else {
        Leave::Back
    }
}

/// Why a raider cannot end its move on a tile, if it cannot.
pub fn keeps_from(world: &World, unit: &Unit, to: CubeCoords) -> Option<&'static str> {
    let home = unit.home().and_then(|home| world.buildings().get(home))?;
    let strays = world.shape().distance(home.position(), to) > LAIR_GROUND;
    (leave_of(world, unit) == Leave::Home && strays).then_some("it only leaves its lair on a raid")
}

/// Why raiders do a nation no harm, while they have a truce with it.
const PAID: &str = "they were paid to leave them alone";

/// Why a raider that enters a settlement would not sack it, if it would not.
pub(in crate::simulation) fn sack_refusal(
    world: &World,
    unit: &Unit,
    seat: &Settlement,
) -> Option<&'static str> {
    if is_spared(world, seat) {
        Some("it was sacked a short while ago")
    } else if truces::left(world, unit.owner(), seat.owner()).is_some() {
        Some(PAID)
    } else {
        (leave_of(world, unit) != Leave::Free).then_some("it is on no raid")
    }
}

/// Have a raider that entered a settlement sack it, unless one did a short while ago. The raid it is on is over.
pub(in crate::simulation) fn sack(
    world: &mut WorldMut<'_>,
    id: SettlementId,
    by: UnitId,
    events: &mut EventBuffer,
) {
    let state = world.world();
    let (Some(seat), Some(unit), Some(pace)) = (
        state.settlements().get(id),
        state.units().get(by),
        state.raider_pace(),
    ) else {
        return;
    };
    if sack_refusal(state, unit, seat).is_some() {
        return;
    }
    let (nation, from, home) = (seat.owner(), unit.owner(), unit.home());
    let tile = state.tile_index(seat.position()).unwrap_or_default();
    let sacked = weigh(state, pace, id, seat);
    let (people, sack) = match sacked {
        Ok(sacked) => sacked,
        Err(message) => {
            events.push(super::complaint(from, message));
            (0, Sack::default())
        }
    };
    let stock = state.nations().get(nation).map(|nation| nation.resources());
    let stolen: Storage = sack
        .stolen
        .iter()
        .filter_map(|(&resource, &share)| {
            let held = u64::from(stock?.quantity_of(resource));
            // no more than there is
            Some((resource, (held * u64::from(share.min(100)) / 100) as u32))
        })
        .filter(|&(_, amount)| amount > 0)
        .collect();
    // whatever happens there, someone stays
    let left = u64::from(people) * u64::from(sack.leaving.min(100)) / 100;
    let left = (left as u32).min(people.saturating_sub(1));
    let razed = razed_in(state, id, sack.razed);

    if let Some(victim) = world.nation_mut(nation) {
        for (&resource, &amount) in &stolen {
            victim.resources_mut().consume(resource, amount);
        }
    }
    if left > 0 {
        world.set_population(id, people - left);
    }
    let razed: Vec<SimulationID> = razed
        .into_iter()
        .filter_map(|building| raze(world, building))
        .collect();
    world.count_raiders_draw();
    let turn = world.world().turn();
    if let Some(seat) = world.settlement_mut(id) {
        seat.set_sacked_on(turn);
    }
    if let Some(home) = home {
        let lair = world.building_mut(home).and_then(|lair| lair.lair_mut());
        if let Some(lair) = lair {
            lair.take_in(&stolen, sack.strength);
        }
        end(world, home);
    }
    events.push(GameEvent::SettlementSacked {
        nation,
        from,
        settlement: id,
        tile,
        stolen,
        left,
        razed,
    });
}

/// The people of a settlement, and what the scenario makes of its sack.
fn weigh(
    world: &World,
    pace: &dyn RaiderPace,
    id: SettlementId,
    seat: &Settlement,
) -> Result<(u32, Sack), String> {
    let population = world.population_of(seat);
    let nation = world.nations().get(seat.owner());
    let sack = pace.sacked(&SackedSettlement {
        settlement: id,
        stage: seat.stage(),
        capital: nation.is_some_and(|nation| nation.capital() == Some(id)),
        population,
    })?;
    Ok((population, sack))
}

/// Some of the buildings that stand in a settlement, drawn out of them all.
fn razed_in(world: &World, settlement: SettlementId, count: u8) -> Vec<BuildingId> {
    let standing = world.buildings().iter();
    let mut standing: Vec<BuildingId> = standing
        .filter(|(_, building)| {
            building.settlement() == Some(settlement) && building.is_operating()
        })
        .map(|(id, _)| id)
        .collect();
    let mut rng = world.next_raiders_rng();
    let (drawn, _) = standing.partial_shuffle(&mut rng, usize::from(count));
    drawn.to_vec()
}

/// Take a building down, and what no longer fits with it. Returns what it was.
fn raze(world: &mut WorldMut<'_>, id: BuildingId) -> Option<SimulationID> {
    let gone = world.remove_building(id)?;
    storage::spill(world, &gone);
    Some(gone.template().clone())
}

/// Have a raider that entered an outpost raze it, with what stands next to it and on the land it alone opened. The
/// raid it is on is over if that is what it was after.
pub(in crate::simulation) fn raze_outpost(
    world: &mut WorldMut<'_>,
    id: BuildingId,
    by: UnitId,
    events: &mut EventBuffer,
) {
    let state = world.world();
    let Some((outpost, unit)) = state
        .buildings()
        .get(id)
        .zip(state.units().get(by))
        .filter(|(_, unit)| leave_of(state, unit) == Leave::Free)
        .filter(|(outpost, unit)| truces::left(state, unit.owner(), outpost.owner()).is_none())
    else {
        return;
    };
    let (nation, from, home) = (outpost.owner(), unit.owner(), unit.home());
    let tile = state.tile_index(outpost.position()).unwrap_or_default();
    let falling = outposts::falling_with(state, id, outpost);
    for building in falling.into_iter().chain([id]) {
        raze(world, building);
    }
    let raid = |home: &BuildingId| {
        let lair = world.world().buildings().get(*home)?.as_lair()?;
        Some(lair.raid()?.target)
    };
    if let Some(home) = home.filter(|home| raid(home) == Some(tile)) {
        end(world, home);
    }
    events.push(GameEvent::OutpostRazed {
        nation,
        from,
        building: id,
        tile,
    });
    logistics::resupply_nations(world, &[nation, from], events);
}

//! Taking what a rival has, by standing on it.
//!
//! A unit that holds the ground it stands on takes the settlement or the outpost there for its nation, as its
//! move ends or as its nation's turn begins. An outpost is taken as it stands. A settlement is hurt by it: all
//! that was under way in it is lost, whoever ran it is gone, and the scenario says the rest.
//!
//! A nation that loses its last settlement falls, and the last one standing wins. Raiders take nothing, and are
//! not among them: see `raiders`.
//!
//! What goes with a settlement or an outpost is `handover`'s to say.

use std::{
    collections::BTreeSet,
    fmt::{self, Debug},
};

use crate::{
    game::{
        GameTurnScalar,
        events::{EventBuffer, GameEvent},
        state::{TileIndex, World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    combat,
    experience::{self, Deed},
    handover,
    ids::{BuildingId, NationId, SettlementId, UnitId},
    logistics, movement,
    raiders::{self, lairs, raids},
    settlements::SettlementStage,
    theatre::{Theatre, Truth},
};

/// What the scenario makes of a settlement that is taken.
pub trait ConquestRules: Debug {
    /// What becomes of it - or why it cannot be taken.
    fn aftermath(&self, taken: &TakenSettlement) -> Result<Aftermath, String>;
}

/// A settlement about to be taken, as the scenario's rules weigh it: as its old nation had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakenSettlement {
    pub settlement: SettlementId,
    /// The level it was raised to: a capital's too, its role being `capital`.
    pub stage: SettlementStage,
    pub capital: bool,
    /// Its people, across its population groups.
    pub population: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aftermath {
    /// How many of its people leave, out of 100.
    pub leaving: u8,
    pub buildings: BuildingsFate,
}

/// What is taken as it stands.
const UNHURT: Aftermath = Aftermath {
    leaving: 0,
    buildings: BuildingsFate::Kept,
};

/// What becomes of the buildings that stand in a settlement that is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingsFate {
    Kept,
    Razed,
}

impl BuildingsFate {
    pub const ALL: [Self; 2] = [Self::Kept, Self::Razed];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Razed => "razed",
        }
    }
}

/// A settlement a nation lost to a rival.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LostSettlement {
    pub settlement: SettlementId,
    /// As it was called then.
    pub name: String,
    pub tile: TileIndex,
    /// The nation that took it.
    pub to: NationId,
}

/// The settlements a nation lost: those since its turn began, and those from the turn before it to that point,
/// which are what its player - or its script - is told of all through the turn. Like `combat::AttacksSuffered`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    told: Vec<LostSettlement>,
    since: Vec<LostSettlement>,
}

impl Losses {
    pub fn told(&self) -> &[LostSettlement] {
        &self.told
    }

    /// Its turn begins: what happened since the last one is what there is to tell.
    pub fn turn_begins(&mut self) {
        self.told = std::mem::take(&mut self.since);
    }
}

/// How a nation fell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fall {
    pub turn: GameTurnScalar,
    /// Its last settlement, as it was called, and the nation that took it.
    pub seat: String,
    pub by: NationId,
}

/// Something of a rival's a unit can end its move on this turn, and so take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prize {
    pub tile: TileIndex,
    pub of: PrizeOf,
    /// What would become of it, or why the unit cannot take it.
    pub terms: Result<Aftermath, PrizeRefusal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrizeOf {
    Settlement(SettlementId),
    Outpost(BuildingId),
    /// One of raiders', which is destroyed rather than taken: see `raiders::lairs`.
    Lair(BuildingId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrizeRefusal {
    /// The unit has fewer companies fit to fight than it takes to hold the ground: this many.
    TooFewCompanies(u8),
    /// It just fell back: it holds nothing before its next turn.
    FellBack,
    /// The scenario's rules.
    Rules(String),
}

impl fmt::Display for PrizeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewCompanies(least) => {
                write!(f, "it takes a division with {least} active companies")
            }
            Self::FellBack => write!(f, "the division just fell back"),
            Self::Rules(reason) => write!(f, "{reason}"),
        }
    }
}

/// What `viewer`'s `unit` could take this turn by going there, by tile: only on the ground its nation explored,
/// for nothing else is within its reach.
pub fn prizes_of(world: &World, viewer: NationId, unit: UnitId) -> Vec<Prize> {
    let Some((rules, reach)) = world
        .combat_rules()
        .filter(|_| world.conquest_rules().is_some())
        .zip(movement::reachable(world, viewer, unit))
    else {
        return Vec::new();
    };
    let Some(unit) = world.units().get(unit) else {
        return Vec::new();
    };
    let holds = if unit.has_fallen_back() {
        Err(PrizeRefusal::FellBack)
    } else if !combat::is_holding(&Truth(world), unit) {
        Err(PrizeRefusal::TooFewCompanies(rules.zone_companies))
    } else {
        Ok(())
    };
    let here = world.tile_index(unit.position());
    let ahead = reach.tiles.into_iter().filter(|&tile| Some(tile) != here);
    ahead
        .filter_map(|tile| {
            let of = prize_on(world, viewer, world.tile_coords(tile)?)?;
            let terms = match (&holds, of) {
                (Err(refusal), _) => Err(refusal.clone()),
                // they take nothing: what a sack comes to is theirs to find out
                (Ok(()), PrizeOf::Settlement(id)) if raiders::are_raiders(world, viewer) => {
                    let refused = raids::sack_refusal(world, unit, world.settlements().get(id)?);
                    let refused = refused.map(|reason| PrizeRefusal::Rules(reason.to_string()));
                    refused.map_or(Ok(UNHURT), Err)
                }
                (Ok(()), PrizeOf::Settlement(id)) => {
                    let (_, aftermath) = aftermath_of(world, id)?;
                    aftermath.map_err(PrizeRefusal::Rules)
                }
                // it changes hands as it stands, or there is nothing left of it
                (Ok(()), PrizeOf::Outpost(_) | PrizeOf::Lair(_)) => Ok(UNHURT),
            };
            Some(Prize { tile, of, terms })
        })
        .collect()
}

/// What a rival of `nation`'s has on a tile that can be taken: its settlement, or its outpost.
pub(super) fn prize_on(world: &World, nation: NationId, coords: CubeCoords) -> Option<PrizeOf> {
    let ground = world.tile(coords)?.artificial();
    let seat = ground.settlement().filter(|&id| {
        let seat = world.settlements().get(id);
        seat.is_some_and(|seat| seat.owner() != nation)
    });
    if let Some(seat) = seat {
        return Some(PrizeOf::Settlement(seat));
    }
    let standing = ground.buildings().iter();
    let mut standing = standing.filter_map(|&id| Some((id, world.buildings().get(id)?)));
    let (id, outpost) =
        standing.find(|(_, building)| building.is_outpost() && building.owner() != nation)?;
    Some(match outpost.as_lair() {
        Some(_) => PrizeOf::Lair(id),
        None => PrizeOf::Outpost(id),
    })
}

/// A settlement as the scenario's rules weigh it, and what they make of it being taken.
fn aftermath_of(
    world: &World,
    id: SettlementId,
) -> Option<(TakenSettlement, Result<Aftermath, String>)> {
    let (seat, rules) = world.settlements().get(id).zip(world.conquest_rules())?;
    let nation = world.nations().get(seat.owner());
    let taken = TakenSettlement {
        settlement: id,
        stage: seat.stage(),
        capital: nation.is_some_and(|nation| nation.capital() == Some(id)),
        population: world.population_of(seat),
    };
    Some((taken, rules.aftermath(&taken)))
}

/// The tiles of the settlements `nation` could take: entering one stops a unit of its for the turn.
pub fn seats(theatre: &impl Theatre, nation: NationId) -> BTreeSet<TileIndex> {
    let seats = theatre.seats().filter(|_| theatre.is_conquest_on());
    seats
        .filter(|&(_, owner)| owner != nation)
        .map(|(tile, _)| tile)
        .collect()
}

/// Have a unit take the settlement or the outpost it stands on, or destroy the lair, if a rival has one there and
/// it holds the ground. Raiders sack the one and raze the other.
///
/// Both nations' supply is worked out again there and then: what is taken supplies its new owner, and the unit
/// that took it first of all.
pub fn take_ground(world: &mut WorldMut<'_>, unit: UnitId, events: &mut EventBuffer) {
    let state = world.world();
    let units = state.units();
    let Some(taker) = units
        .get(unit)
        .filter(|unit| combat::is_holding(&Truth(state), unit))
    else {
        return;
    };
    let (nation, position) = (taker.owner(), taker.position());
    let prize = prize_on(state, nation, position);
    if let Some(PrizeOf::Lair(lair)) = prize {
        lairs::clear(world, lair, unit, events);
        return;
    }
    // raiders have no use for what they would have to run
    if raiders::are_raiders(state, nation) {
        match prize {
            Some(PrizeOf::Settlement(seat)) => raids::sack(world, seat, unit, events),
            Some(PrizeOf::Outpost(outpost)) => raids::raze_outpost(world, outpost, unit, events),
            Some(PrizeOf::Lair(_)) | None => {}
        }
        return;
    }
    if state.conquest_rules().is_none() {
        return;
    }
    match state.tile_index(position).zip(prize) {
        Some((tile, PrizeOf::Settlement(settlement))) => {
            take_settlement(world, settlement, unit, nation, tile, events);
        }
        Some((tile, PrizeOf::Outpost(outpost))) => {
            take_outpost(world, outpost, unit, nation, tile, events);
        }
        Some((_, PrizeOf::Lair(_))) | None => {}
    }
}

fn take_outpost(
    world: &mut WorldMut<'_>,
    id: BuildingId,
    by: UnitId,
    nation: NationId,
    tile: TileIndex,
    events: &mut EventBuffer,
) {
    let Some(outpost) = world.world().buildings().get(id) else {
        return;
    };
    let from = outpost.owner();
    let deed = Deed::TookOutpost {
        template: outpost.template().clone(),
        level: outpost.level(),
    };
    handover::outpost(world, id, nation);
    events.push(GameEvent::OutpostTaken {
        nation,
        from,
        building: id,
        tile,
    });
    experience::learn(world, by, &deed, events);
    logistics::resupply_nations(world, &[nation, from], events);
}

fn take_settlement(
    world: &mut WorldMut<'_>,
    id: SettlementId,
    by: UnitId,
    nation: NationId,
    tile: TileIndex,
    events: &mut EventBuffer,
) {
    let state = world.world();
    let Some((seat, (taken, aftermath))) = state.settlements().get(id).zip(aftermath_of(state, id))
    else {
        return;
    };
    let (from, name) = (seat.owner(), seat.name().to_string());
    let aftermath = match aftermath {
        Ok(aftermath) => aftermath,
        Err(reason) => {
            events.push(GameEvent::Log {
                nation: Some(nation),
                message: format!("{name} cannot be taken: {reason}."),
            });
            return;
        }
    };

    handover::settlement(world, id, nation);
    drop_works(world, id, aftermath.buildings);
    let leaving = u64::from(taken.population) * u64::from(aftermath.leaving.min(100)) / 100;
    // no more than there are, out of 100
    let leaving = leaving as u32;
    if leaving > 0 {
        world.set_population(id, taken.population - leaving);
    }
    world.replace_mayor(id);
    if let Some(bereft) = world.nation_mut(from) {
        bereft.losses_mut().since.push(LostSettlement {
            settlement: id,
            name: name.clone(),
            tile,
            to: nation,
        });
    }

    events.push(GameEvent::SettlementTaken {
        nation,
        from,
        settlement: id,
        tile,
        left: leaving,
    });
    let state = world.world();
    let left = match leaving {
        0 => String::new(),
        people => format!(" {people} of its people left."),
    };
    let mayor = state.mayor_of(id).map_or_else(String::new, |mayor| {
        format!(" {} runs it from now on.", mayor.id_card().name())
    });
    let taker = state
        .nations()
        .get(nation)
        .map_or("a rival", |taker| taker.name());
    events.push(GameEvent::Log {
        nation: Some(from),
        message: format!("{name} was lost to {taker}."),
    });
    events.push(GameEvent::Log {
        nation: Some(nation),
        message: format!("{name} was taken.{left}{mayor}"),
    });
    let deed = Deed::TookSettlement {
        stage: taken.stage,
        capital: taken.capital,
    };
    experience::learn(world, by, &deed, events);
    let old_nation = world.world().nations().get(from);
    if old_nation.is_some_and(|nation| nation.settlements().is_empty()) {
        let turn = world.world().turn();
        let seat = name;
        fall(
            world,
            from,
            Fall {
                turn,
                seat,
                by: nation,
            },
            events,
        );
    }
    logistics::resupply_nations(world, &[nation, from], events);
}

/// Take a nation that lost its last settlement out of the game: its units disband for nothing, and its outposts
/// go, with what stands next to them.
fn fall(world: &mut WorldMut<'_>, nation: NationId, fall: Fall, events: &mut EventBuffer) {
    let state = world.world();
    let by = fall.by;
    let units = state.units().iter();
    let units: Vec<UnitId> = units
        .filter(|(_, unit)| unit.owner() == nation)
        .map(|(id, _)| id)
        .collect();
    let buildings = state.buildings().iter();
    let mut buildings: Vec<(bool, BuildingId)> = buildings
        .filter(|(_, building)| building.owner() == nation)
        .map(|(id, building)| (building.is_outpost(), id))
        .collect();
    // an outpost last, once nothing depends on it any more
    buildings.sort_unstable();
    for unit in units {
        world.remove_unit(unit);
    }
    for (_, building) in buildings {
        world.remove_building(building);
    }
    if let Some(nation) = world.nation_mut(nation) {
        nation.fall(fall);
    }
    events.push(GameEvent::NationFell { nation, by });
    if let Some(outcome) = world.world().outcome() {
        let nation = outcome.winner;
        events.push(GameEvent::GameWon { nation });
    }
}

/// What was under way in a settlement is lost: its own works, the unit it was raising, the districts being laid
/// out and the buildings under construction - and those that stand as well, if they are razed.
fn drop_works(world: &mut WorldMut<'_>, id: SettlementId, fate: BuildingsFate) {
    if let Some(seat) = world.settlement_mut(id) {
        seat.drop_works();
    }
    let state = world.world();
    let unfinished: Vec<_> = state
        .districts_of(id)
        .into_iter()
        .filter(|(_, district)| !district.is_laid_out())
        .map(|(tile, _)| tile)
        .collect();
    let buildings: Vec<(BuildingId, bool)> = state
        .buildings()
        .iter()
        .filter(|(_, building)| building.settlement() == Some(id))
        .map(|(id, building)| (id, building.is_operating() && fate == BuildingsFate::Kept))
        .collect();
    for tile in unfinished {
        if let Some(ground) = world.tile_mut(tile) {
            ground.artificial_mut().set_district(None);
        }
    }
    for (id, stands) in buildings {
        if !stands {
            world.remove_building(id);
        } else if let Some(building) = world.building_mut(id) {
            building.drop_works();
        }
    }
}

#[cfg(test)]
mod tests;

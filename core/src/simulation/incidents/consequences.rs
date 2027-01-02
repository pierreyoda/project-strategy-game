//! What an event does, said before it is done.
//!
//! An option of an event is a list of these, and nothing else of it touches the world: a player reads the list, the
//! AI weighs it, and `carry_out` does it. What is shown is so what happens, its odds included.
//!
//! A script says what it would have happen, `foresee` what that comes to as things stand: a share of the people in
//! so many of them, no more oil than there is room for, no more credits lost than there are. Whoever shows a list
//! shows that one, and it is the one carried out.

use std::collections::BTreeMap;

use rand::RngExt;

use crate::{
    game::{
        GameTurnScalar,
        events::{EventBuffer, GameEvent},
        rng::GameRng,
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
    simulation::{
        effects::{Effects, Figure, Modifier},
        experience,
        ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        memory::Plain,
        military::{Unit, UnitTemplate, damage_unit},
        raiders::truces,
        recruiting, research,
        resources::{Resource, ResourceDataStore, ResourceQuantity},
        storage::{self, Storage},
        strength::Damage,
    },
};

use super::Subject;

/// How far from a settlement a unit an event brings comes out, at most, when there is no room nearer.
const UNIT_REACH: u32 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Consequence {
    /// A stock grows. What there is no room for is `lost`.
    Gain {
        resource: Resource,
        amount: ResourceQuantity,
        lost: ResourceQuantity,
    },
    Lose {
        resource: Resource,
        amount: ResourceQuantity,
    },
    /// People come to a settlement, or leave it: so many of them once foreseen, and no longer a share.
    People {
        settlement: SettlementId,
        change: Modifier,
    },
    /// What moves figures for a while, this turn's included: a settlement's, or all its nation has.
    Lasting {
        settlement: Option<SettlementId>,
        turns: u16,
        effects: Effects,
    },
    /// A unit comes out next to a settlement.
    Unit {
        template: SimulationID,
        settlement: SettlementId,
    },
    /// Some of the companies a unit lost are replaced, or it loses more: it is gone with the last of them.
    Companies { unit: UnitId, change: i8 },
    /// Whoever runs a settlement leaves, and someone else takes over.
    ReplaceMayor { settlement: SettlementId },
    /// Points for what the nation researches. Those its queue does not take are `lost`.
    Research { points: u32, lost: u32 },
    /// One or the other, the first so many times out of 100.
    Chance {
        percent: u8,
        then: Vec<Consequence>,
        otherwise: Vec<Consequence>,
    },
    /// Something nobody is told of before it happens.
    Unknown(Vec<Consequence>),
    /// Said so that it is known: nothing happens.
    Nothing,
    /// Raiders leave the nation alone for so many turns, this one included, and a lair of theirs gets `strength`
    /// out of it: see `raiders::truces`.
    Truce {
        /// The definition of their nation.
        raiders: SimulationID,
        turns: u16,
        strength: u32,
    },
    /// Another event happens, so many turns later.
    Follow {
        incident: SimulationID,
        turns: u16,
        subject: Subject,
    },
    /// Something is kept for the events to come. Nobody is told.
    Remember { name: String, value: Plain },
}

impl Consequence {
    /// So much of a resource, whatever room there is.
    pub fn gain(resource: Resource, amount: ResourceQuantity) -> Self {
        Self::Gain {
            resource,
            amount,
            lost: 0,
        }
    }
}

/// What moves figures for a while, since an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lasting {
    /// The event it comes of, as it was called.
    pub title: String,
    /// `None` for all its nation has.
    pub settlement: Option<SettlementId>,
    pub effects: Effects,
    /// The last turn it counts for.
    pub until: GameTurnScalar,
}

/// Why a list is not one to carry out for a nation: what it names is not there, or not the nation's. A mistake of
/// whoever wrote it.
pub fn check(world: &World, nation: NationId, list: &[Consequence]) -> Result<(), String> {
    for consequence in list {
        match consequence {
            Consequence::Gain { resource, .. } | Consequence::Lose { resource, .. } => {
                if !resource.is_stored() {
                    let name = resource.name();
                    return Err(format!("{name} is never in stock, to be gained or lost"));
                }
            }
            Consequence::People { settlement, .. } | Consequence::ReplaceMayor { settlement } => {
                check_settlement(world, nation, *settlement)?;
            }
            Consequence::Lasting { settlement, .. } => {
                settlement.map_or(Ok(()), |id| check_settlement(world, nation, id))?;
            }
            Consequence::Unit {
                template,
                settlement,
            } => {
                check_settlement(world, nation, *settlement)?;
                if world.unit_template(template).is_none() {
                    return Err(format!("there is no unit template `{}`", template.name()));
                }
            }
            Consequence::Companies { unit, .. } => check_unit(world, nation, *unit)?,
            Consequence::Research { .. } => {
                if world.technologies().is_empty() {
                    return Err("there is nothing to research in this game".to_string());
                }
            }
            Consequence::Truce { raiders, .. } => {
                if truces::side_called(world, raiders).is_none() {
                    let raiders = raiders.name();
                    return Err(format!("there are no raiders `{raiders}` in this game"));
                }
            }
            Consequence::Chance {
                then, otherwise, ..
            } => {
                check(world, nation, then)?;
                check(world, nation, otherwise)?;
            }
            Consequence::Unknown(list) => check(world, nation, list)?,
            Consequence::Follow {
                incident, subject, ..
            } => {
                let (id, kind) = (incident.name(), subject.kind());
                let table = world.incident_rules().map(|(table, ..)| table);
                let followed = table.and_then(|table| table.get(incident));
                let about = followed.map(|followed| followed.about);
                let about = about.ok_or_else(|| format!("there is no event `{id}` to follow"))?;
                if about != kind {
                    let (about, kind) = (about.name(), kind.name());
                    return Err(format!(
                        "event `{id}` is about a {about}, and follows with a {kind}"
                    ));
                }
                match *subject {
                    Subject::Nation => {}
                    Subject::Settlement(id) => check_settlement(world, nation, id)?,
                    Subject::Unit(id) => check_unit(world, nation, id)?,
                }
            }
            Consequence::Nothing | Consequence::Remember { .. } => {}
        }
    }
    Ok(())
}

fn check_settlement(world: &World, nation: NationId, id: SettlementId) -> Result<(), String> {
    let settlement = world.settlements().get(id);
    match settlement.is_some_and(|settlement| settlement.owner() == nation) {
        true => Ok(()),
        false => Err(format!("settlement {} is none of its nation's", id.index())),
    }
}

fn check_unit(world: &World, nation: NationId, id: UnitId) -> Result<(), String> {
    let unit = world.units().get(id);
    match unit.is_some_and(|unit| unit.owner() == nation) {
        true => Ok(()),
        false => Err(format!("unit {} is none of its nation's", id.index())),
    }
}

/// What a list comes to for a nation as things stand, once it has paid `cost`. What is not there any more, or
/// comes to nothing, is left out.
pub fn foresee(
    world: &World,
    nation: NationId,
    cost: &Storage,
    list: &[Consequence],
) -> Vec<Consequence> {
    let Some(holder) = world.nations().get(nation) else {
        return Vec::new();
    };
    let held = |resource: Resource| {
        let held = holder.resources().quantity_of(resource);
        let spent = cost.get(&resource).copied().unwrap_or(0);
        (resource, held.saturating_sub(spent))
    };
    let mut ahead = Ahead {
        world,
        nation,
        limits: storage::limits_of(world, nation),
        stock: Resource::ALL.into_iter().map(held).collect(),
        people: BTreeMap::new(),
    };
    ahead.foresee(list)
}

/// A nation as it will be, one consequence after the other.
#[derive(Clone)]
struct Ahead<'a> {
    world: &'a World,
    nation: NationId,
    limits: Storage,
    stock: BTreeMap<Resource, ResourceQuantity>,
    /// Those of the settlements that were gone through so far.
    people: BTreeMap<SettlementId, u32>,
}

impl Ahead<'_> {
    fn foresee(&mut self, list: &[Consequence]) -> Vec<Consequence> {
        list.iter()
            .filter_map(|consequence| self.next(consequence))
            .collect()
    }

    fn next(&mut self, consequence: &Consequence) -> Option<Consequence> {
        Some(match consequence {
            &Consequence::Gain {
                resource,
                amount,
                lost,
            } => {
                let offered = amount.saturating_add(lost);
                let stock = self.stock.entry(resource).or_default();
                let room = self.limits.get(&resource);
                let room = room.map_or(ResourceQuantity::MAX, |limit| limit.saturating_sub(*stock));
                let amount = offered.min(room);
                *stock = stock.saturating_add(amount);
                Consequence::Gain {
                    resource,
                    amount,
                    lost: offered - amount,
                }
            }
            &Consequence::Lose { resource, amount } => {
                let stock = self.stock.entry(resource).or_default();
                let amount = amount.min(*stock);
                *stock -= amount;
                (amount > 0).then_some(Consequence::Lose { resource, amount })?
            }
            &Consequence::People { settlement, change } => {
                check_settlement(self.world, self.nation, settlement).ok()?;
                let seat = self.world.settlements().get(settlement)?;
                let people = self.people.entry(settlement);
                let people = people.or_insert_with(|| self.world.population_of(seat));
                // whatever happens there, someone stays
                let left = change.apply(*people).rounded().max((*people).min(1));
                let moved = i64::from(left) - i64::from(*people);
                let moved = i32::try_from(moved).unwrap_or(i32::MAX);
                *people = people.saturating_add_signed(moved);
                let change = Modifier::units(moved);
                (moved != 0).then_some(Consequence::People { settlement, change })?
            }
            Consequence::Unit {
                template,
                settlement,
            } => {
                check_settlement(self.world, self.nation, *settlement).ok()?;
                place_of(self.world, template, *settlement)?;
                consequence.clone()
            }
            &Consequence::Companies { unit, change } => {
                check_unit(self.world, self.nation, unit).ok()?;
                let strength = self.world.units().get(unit)?.strength();
                // of 8 companies at most
                let [lost, left] = [strength.lost(), strength.remaining()].map(|count| count as i8);
                let change = change.clamp(-left, lost);
                (change != 0).then_some(Consequence::Companies { unit, change })?
            }
            &Consequence::Research { points, lost } => {
                let points = points.saturating_add(lost);
                let technologies = self.world.technologies();
                let research = self.world.nations().get(self.nation)?.research();
                let taken = research.takes(technologies).hundredths().div_ceil(100);
                let taken = u32::try_from(taken).unwrap_or(u32::MAX).min(points);
                Consequence::Research {
                    points: taken,
                    lost: points - taken,
                }
            }
            Consequence::Chance {
                percent,
                then,
                otherwise,
            } => Consequence::Chance {
                percent: *percent,
                then: self.clone().foresee(then),
                otherwise: self.clone().foresee(otherwise),
            },
            Consequence::Unknown(list) => Consequence::Unknown(self.foresee(list)),
            Consequence::Lasting { settlement, .. } => {
                let of = settlement.map(|id| check_settlement(self.world, self.nation, id));
                of.transpose().ok()?;
                consequence.clone()
            }
            Consequence::ReplaceMayor { settlement } => {
                check_settlement(self.world, self.nation, *settlement).ok()?;
                // nobody to replace, in a scenario without mayors
                self.world.mayor_of(*settlement)?;
                consequence.clone()
            }
            Consequence::Follow { subject, .. } => {
                match *subject {
                    Subject::Nation => {}
                    Subject::Settlement(id) => {
                        check_settlement(self.world, self.nation, id).ok()?;
                    }
                    Subject::Unit(id) => check_unit(self.world, self.nation, id).ok()?,
                }
                consequence.clone()
            }
            Consequence::Truce { .. } | Consequence::Nothing | Consequence::Remember { .. } => {
                consequence.clone()
            }
        })
    }
}

/// Where a unit an event brings next to a settlement comes out, if there is room.
fn place_of(
    world: &World,
    template: &SimulationID,
    settlement: SettlementId,
) -> Option<CubeCoords> {
    let climbs = world
        .unit_template(template)
        .is_some_and(UnitTemplate::climbs);
    let seat = world.settlements().get(settlement)?.position();
    recruiting::room_near(world, seat, climbs, UNIT_REACH)
}

/// What a nation is told of a list: nothing of what is kept for the events to come, and of what nobody knows, only
/// that there is some. A list with nothing else to tell says that nothing happens.
pub fn told(list: &[Consequence]) -> Vec<Consequence> {
    let mut told: Vec<Consequence> = Vec::with_capacity(list.len().max(1));
    told.extend(list.iter().filter_map(|consequence| match consequence {
        Consequence::Remember { .. } => None,
        Consequence::Unknown(_) => Some(Consequence::Unknown(Vec::new())),
        Consequence::Chance {
            percent,
            then,
            otherwise,
        } => Some(Consequence::Chance {
            percent: *percent,
            then: self::told(then),
            otherwise: self::told(otherwise),
        }),
        other => Some(other.clone()),
    }));
    if told.is_empty() {
        told.push(Consequence::Nothing);
    }
    told
}

/// Do what was foreseen, in order, `title` being what the event is called. Returns what came of it: of each chance
/// what was drawn, and what nobody was told of.
///
/// The price of it is paid already.
pub fn carry_out(
    world: &mut WorldMut<'_>,
    nation: NationId,
    title: &str,
    foreseen: &[Consequence],
    rng: &mut GameRng,
    events: &mut EventBuffer,
) -> Vec<Consequence> {
    let mut came = Vec::new();
    for consequence in foreseen {
        match consequence {
            Consequence::Chance {
                percent,
                then,
                otherwise,
            } => {
                let drawn = rng.random_range(0..100u32) < u32::from(*percent);
                let drawn = if drawn { then } else { otherwise };
                came.extend(carry_out(world, nation, title, drawn, rng, events));
                continue;
            }
            Consequence::Unknown(list) => {
                came.extend(carry_out(world, nation, title, list, rng, events));
                continue;
            }
            &Consequence::Gain {
                resource, amount, ..
            } => {
                storage::take_in(world, nation, &[(resource, amount)].into());
            }
            &Consequence::Lose { resource, amount } => {
                if let Some(holder) = world.nation_mut(nation) {
                    holder.resources_mut().consume(resource, amount);
                }
            }
            &Consequence::People { settlement, change } => {
                let state = world.world();
                let seat = state.settlements().get(settlement);
                let people = seat.map_or(0, |seat| state.population_of(seat));
                world.set_population(settlement, people.saturating_add_signed(change.units));
            }
            Consequence::Lasting {
                settlement,
                turns,
                effects,
            } => {
                // this turn is the first of them
                let until = world.world().turn() + u32::from(turns.saturating_sub(1));
                let lasting = Lasting {
                    title: title.to_string(),
                    settlement: *settlement,
                    effects: effects.clone(),
                    until,
                };
                if let Some(holder) = world.nation_mut(nation) {
                    holder.incidents_mut().add_lasting(lasting);
                }
            }
            Consequence::Unit {
                template,
                settlement,
            } => {
                let state = world.world();
                let place = place_of(state, template, *settlement);
                let unit = state
                    .unit_template(template)
                    .zip(place)
                    .map(|(template, place)| Unit::recruit(template, nation, place));
                if let Some(unit) = unit {
                    let unit = world.insert_unit(unit);
                    events.push(GameEvent::UnitRaised {
                        nation,
                        unit,
                        settlement: *settlement,
                    });
                }
            }
            &Consequence::Companies { unit, change } => {
                if change < 0 {
                    let lost = change.unsigned_abs();
                    let damage = Damage {
                        lost,
                        ..Damage::default()
                    };
                    damage_unit(world, unit, damage, events);
                } else {
                    for _ in 0..change {
                        experience::dilute(world, unit, events);
                        if let Some(unit) = world.unit_mut(unit) {
                            unit.strength_mut().replace();
                        }
                    }
                }
            }
            &Consequence::ReplaceMayor { settlement } => world.replace_mayor(settlement),
            &Consequence::Research { points, .. } => {
                research::give(world, nation, Figure::whole(points), events);
            }
            Consequence::Truce {
                raiders,
                turns,
                strength,
            } => {
                if let Some(raiders) = truces::side_called(world.world(), raiders) {
                    truces::call(world, raiders, nation, *turns, *strength, events);
                }
            }
            Consequence::Follow {
                incident,
                turns,
                subject,
            } => {
                let turn = world.world().turn() + u32::from((*turns).max(1));
                if let Some(holder) = world.nation_mut(nation) {
                    let incidents = holder.incidents_mut();
                    incidents.expect(incident.clone(), *subject, turn);
                }
            }
            Consequence::Remember { name, value } => {
                let holder = world.nation_mut(nation);
                let kept = holder.map(|holder| {
                    let memory = holder.incidents_mut().memory_mut();
                    memory.keep(name.clone(), value.clone())
                });
                if let Some(Err(message)) = kept {
                    events.push(super::complaint(nation, message));
                }
            }
            Consequence::Nothing => {}
        }
        came.push(consequence.clone());
    }
    came
}

#[cfg(test)]
mod tests;

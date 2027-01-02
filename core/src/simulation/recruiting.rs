//! Raising units, and keeping them.
//!
//! A settlement raises units out of its own people, one at a time, once its level lets it. They leave it
//! the day the order is given; the unit is there some turns later, next to them or on their very tile.
//!
//! Every unit then has an upkeep, those a nation started with included. It is paid last of all, so that a
//! bad turn costs an army before it costs the plants and the mines that pay for it. A unit that goes
//! unpaid gets by as one out of supply does: see `logistics`. Its nation can disband it, and has back what
//! its template says of what it was equipped with, for the companies it has left. The people who joined it
//! are gone.
//!
//! The companies a unit lost are replaced one at a time, each for its share of what raising the unit takes, out
//! of the people of the nearest settlement that can spare them.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{TileIndex, World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    economy::{self, ConstructionCosts, MaintenanceCosts},
    experience::once_reinforced,
    ids::{NationId, SettlementId, UnitId},
    military::{Recruitment, Unit, UnitTemplate},
    movement,
    resources::{Resource, ResourceDataStorage, ResourceQuantity, quantity},
    storage::{self, Storage},
};

/// Why a settlement cannot raise a unit of a template, its price aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiseRefusal {
    /// Nobody raises any: a nation has those it started with.
    NeverRaised,
    /// The settlement's level raises none.
    LevelTooLow,
    /// One at a time.
    RaisingAlready,
    /// It would be left with fewer than its level keeps.
    TooFewPeople { missing: u32 },
}

/// The people a settlement can raise units out of, whatever each takes; `None` at a level that raises none.
pub fn recruits_in(world: &World, settlement: SettlementId) -> Option<u32> {
    let (people, kept) = people_and_kept(world, settlement)?;
    Some(people.saturating_sub(kept))
}

/// The people of a settlement, and how many it keeps whatever it raises.
fn people_and_kept(world: &World, settlement: SettlementId) -> Option<(u32, u32)> {
    let seat = world.settlements().get(settlement)?;
    let kept = world.settlement_levels().of(seat.stage()).recruits_above?;
    Some((world.population_of(seat), kept))
}

/// What raising a unit of `template` in a settlement asks, if nothing but its price is in the way.
pub fn terms_of<'a>(
    world: &World,
    settlement: SettlementId,
    template: &'a UnitTemplate,
) -> Result<&'a Recruitment, RaiseRefusal> {
    let terms = template.recruitment().ok_or(RaiseRefusal::NeverRaised)?;
    let (people, kept) = people_and_kept(world, settlement).ok_or(RaiseRefusal::LevelTooLow)?;
    let seat = world.settlements().get(settlement);
    if seat.is_some_and(|seat| seat.raising().is_some()) {
        return Err(RaiseRefusal::RaisingAlready);
    }
    match kept.saturating_add(terms.people).saturating_sub(people) {
        0 => Ok(terms),
        missing => Err(RaiseRefusal::TooFewPeople { missing }),
    }
}

/// One turn of the units a nation's settlements raise, in settlement ID order. One in the dark waits, like
/// its other works; one that is ready waits for room.
pub fn run_raising(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let raising: Vec<SettlementId> = world
        .world()
        .settlements()
        .iter()
        .filter(|(_, seat)| seat.owner() == nation && !seat.dark() && seat.raising().is_some())
        .map(|(id, _)| id)
        .collect();
    for id in raising {
        let state = world.world();
        let Some(seat) = state.settlements().get(id) else {
            continue;
        };
        let Some(raising) = seat.raising() else {
            continue;
        };
        let template = state.unit_template(raising.template());
        let climbs = template.is_some_and(UnitTemplate::climbs);
        let place = room_near(state, seat.position(), climbs, 1);
        if raising.works().turns_left() == 1 && place.is_none() {
            continue;
        }
        let unit = template
            .zip(place)
            .map(|(template, place)| Unit::recruit(template, nation, place));
        let ready = world
            .settlement_mut(id)
            .is_some_and(|seat| seat.advance_raising());
        if ready && let Some(unit) = unit {
            let unit = world.insert_unit(unit);
            events.push(GameEvent::UnitRaised {
                nation,
                unit,
                settlement: id,
            });
        }
    }
}

/// Where a unit raised in a settlement comes out: on its tile, else on the nearest it can walk to that no unit
/// stands on, no more than `reach` tiles away, over mountains if it `climbs`. A tile takes one unit.
pub(super) fn room_near(
    world: &World,
    seat: CubeCoords,
    climbs: bool,
    reach: u32,
) -> Option<CubeCoords> {
    let occupied: BTreeSet<TileIndex> = world
        .units()
        .iter()
        .filter_map(|(_, unit)| world.tile_index(unit.position()))
        .collect();
    let is_walked = |&coords: &CubeCoords| {
        let ground = world.tile(coords).map(|tile| tile.natural());
        ground.is_some_and(|ground| movement::is_open_to(climbs, ground.terrain()))
    };
    let shape = world.shape();
    let mut seen: BTreeSet<TileIndex> = world.tile_index(seat).into_iter().collect();
    let mut ring: Vec<CubeCoords> = Some(seat).filter(is_walked).into_iter().collect();
    for _ in 0..=reach {
        let is_free = |&&coords: &&CubeCoords| {
            let index = world.tile_index(coords);
            index.is_some_and(|index| !occupied.contains(&index))
        };
        if let Some(&free) = ring.iter().find(is_free) {
            return Some(free);
        }
        let around = ring.iter().flat_map(|&tile| shape.neighbors(tile));
        ring = around
            .filter(is_walked)
            .filter(|&coords| {
                world
                    .tile_index(coords)
                    .is_some_and(|index| seen.insert(index))
            })
            .collect();
    }
    None
}

/// What replacing one of a unit's lost companies takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub cost: ConstructionCosts,
    pub people: u32,
    /// The settlement they leave.
    pub from: SettlementId,
    /// The experience the unit is left with: see `experience`.
    pub experience: u32,
}

/// Why none of a unit's companies can be replaced, its price aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceRefusal {
    NoneLost,
    /// Nobody raises any: a nation has those it started with.
    NeverRaised,
    /// One a turn.
    ReplacedAlready,
    OutOfSupply,
    /// No settlement of the nation's raises any unit, at its level.
    NoSettlement,
    /// None can spare so many: the one closest to it is so many short.
    TooFewPeople {
        missing: u32,
    },
}

impl ReplaceRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::NoneLost => "it has lost none",
            Self::NeverRaised => "nobody raises any of these",
            Self::ReplacedAlready => "one was replaced already this turn",
            Self::OutOfSupply => "the unit is out of supply",
            Self::NoSettlement => "no settlement is large enough to raise divisions",
            Self::TooFewPeople { .. } => "no settlement can spare the people",
        }
    }
}

/// What replacing one of a unit's lost companies takes, if nothing but its price is in the way: its share of
/// what raising the unit does, rounded up.
pub fn replacement_for(world: &World, unit: &Unit) -> Result<Replacement, ReplaceRefusal> {
    if unit.strength().lost() == 0 {
        return Err(ReplaceRefusal::NoneLost);
    }
    let template = world.unit_template(unit.template());
    let (companies, whole) = template
        .and_then(|template| Some((template.companies(), template.recruitment()?)))
        .ok_or(ReplaceRefusal::NeverRaised)?;
    if unit.had_one_replaced() {
        return Err(ReplaceRefusal::ReplacedAlready);
    }
    // as it is, and as its turn began: what gets back in supply is in it from the next turn on
    let nation = unit.owner();
    if unit.turns_unsupplied() > 0 || !world.supplies(nation, unit.position()) {
        return Err(ReplaceRefusal::OutOfSupply);
    }
    let people = whole.people.div_ceil(u32::from(companies));
    let raising: Vec<(SettlementId, u32, u32)> = world
        .settlements()
        .iter()
        .filter(|(_, seat)| seat.owner() == nation)
        .filter_map(|(id, seat)| {
            let away = world.shape().distance(seat.position(), unit.position());
            Some((id, recruits_in(world, id)?, away))
        })
        .collect();
    let most = raising
        .iter()
        .map(|&(_, spare, _)| spare)
        .max()
        .ok_or(ReplaceRefusal::NoSettlement)?;
    let from = raising
        .iter()
        .filter(|&&(_, spare, _)| spare >= people)
        .min_by_key(|&&(id, _, away)| (away, id))
        .map(|&(id, ..)| id)
        .ok_or(ReplaceRefusal::TooFewPeople {
            missing: people.saturating_sub(most),
        })?;
    let share = |(&resource, &amount): (&Resource, &ResourceQuantity)| {
        (resource, amount.div_ceil(companies.into()))
    };
    Ok(Replacement {
        cost: whole.cost.iter().map(share).collect(),
        people,
        from,
        // a rule that fails is told of as the company is replaced, and then costs nothing
        experience: once_reinforced(world, unit).unwrap_or(unit.experience()),
    })
}

/// What a nation has back of a unit it disbands, room aside: the more companies it lost, the less there is.
pub fn left_by(world: &World, unit: &Unit) -> Storage {
    let strength = unit.strength();
    let [remaining, companies] = [strength.remaining(), strength.companies()].map(u64::from);
    let whole = world
        .unit_template(unit.template())
        .map(UnitTemplate::returned);
    whole
        .into_iter()
        .flatten()
        .map(|(&resource, &amount)| {
            let left = u64::from(amount) * remaining / companies;
            (resource, quantity(left))
        })
        .filter(|&(_, amount)| amount > 0)
        .collect()
}

/// Disband a unit, and put back in stock what it leaves behind, as far as there is room. Returns that.
pub fn disband(world: &mut WorldMut<'_>, unit: UnitId) -> Storage {
    let Some(gone) = world.remove_unit(unit) else {
        return Storage::new();
    };
    let left = left_by(world.world(), &gone);
    storage::take_in(world, gone.owner(), &left)
}

/// What a nation's units take of its next turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Payroll {
    /// What those that can be paid take between them.
    pub paid: BTreeMap<Resource, ResourceQuantity>,
    /// Those there is too little left for, in ID order.
    pub unpaid: Vec<UnitId>,
}

/// Pay a nation's units out of a stockpile, in ID order. The one place it is decided, for the turn and its
/// forecast to agree.
pub fn pay_units(world: &World, nation: NationId, stockpile: &mut ResourceDataStorage) -> Payroll {
    let mut payroll = Payroll::default();
    for (id, unit) in world.units().iter() {
        if unit.owner() != nation {
            continue;
        }
        let none = MaintenanceCosts::new();
        let upkeep = world
            .unit_template(unit.template())
            .map_or(&none, UnitTemplate::upkeep);
        if economy::shortfall(stockpile, upkeep).is_some() {
            payroll.unpaid.push(id);
            continue;
        }
        economy::take(stockpile, upkeep);
        for (&resource, &amount) in upkeep {
            let paid = payroll.paid.entry(resource).or_default();
            *paid = paid.saturating_add(amount);
        }
    }
    payroll
}

/// Pay a nation's units for the turn. One that goes unpaid is told the turn it begins, once.
pub fn run_payroll(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let state = world.world();
    let Some(payer) = state.nations().get(nation) else {
        return;
    };
    let mut stockpile = payer.resources().clone();
    let payroll = pay_units(state, nation, &mut stockpile);
    let changed: Vec<(UnitId, bool)> = state
        .units()
        .iter()
        .filter(|(_, unit)| unit.owner() == nation)
        .map(|(id, unit)| (id, unit.unpaid(), payroll.unpaid.contains(&id)))
        .filter(|&(_, before, now)| before != now)
        .map(|(id, _, now)| (id, now))
        .collect();
    if !payroll.paid.is_empty()
        && let Some(payer) = world.nation_mut(nation)
    {
        *payer.resources_mut() = stockpile;
    }
    for (id, unpaid) in changed {
        if let Some(unit) = world.unit_mut(id) {
            unit.set_unpaid(unpaid);
        }
        if unpaid {
            events.push(GameEvent::UnitUnpaid { nation, unit: id });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        game::{
            commands::{CommandRejection, GameCommand},
            events::GameEvent,
            journal::TurnChanges,
            session::GameSession,
            state::{World, WorldMut},
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            terrain::TerrainKind,
            tile::HexMapTile,
        },
        simulation::{
            economy,
            ids::{NationId, SettlementId, SimulationID, UnitId},
            military::{Recruitment, Unit, UnitTemplate, damage_unit},
            movement::POINT,
            nations::Nation,
            resources::{Resource, ResourceDataStore, ResourceQuantity},
            settlements::{Settlement, SettlementLevel, SettlementLevels},
            strength::{Damage, Recovery},
        },
    };

    use super::ReplaceRefusal;

    /// 50 people and 30 credits, in 2 turns; then 2 credits a turn.
    const GUARD: &str = "guard";
    /// Never raised, and 3 credits a turn.
    const VETERAN: &str = "veteran";
    /// Never raised, costs nothing, and leaves 20 small arms behind.
    const ARMED: &str = "armed";
    /// As a guard, and it climbs.
    const CLIMBER: &str = "climber";

    fn named(id: &str) -> SimulationID {
        SimulationID::new_abstract_id(id)
    }

    fn at(col: i16, row: i16) -> CubeCoords {
        OffsetCoords::new(col, row).into()
    }

    fn template(id: &str, upkeep: ResourceQuantity) -> UnitTemplate {
        UnitTemplate::new(named(id), id.to_string(), 3, 2, 4, Recovery::All)
            .kept_for([(Resource::Credits, upkeep)].into())
    }

    /// A nation with a colony of 200 people on (4, 4), which keeps 100 of them, drawing 1 electricity
    /// when it `draws`; and another nation with nothing.
    struct Field {
        session: GameSession,
        first: NationId,
        second: NationId,
        seat: SettlementId,
    }

    impl Field {
        fn new(
            terrain: impl Fn(i16, i16) -> TerrainKind,
            credits: ResourceQuantity,
            draws: ResourceQuantity,
        ) -> Self {
            let shape = RectangularHexMapShape::new(12, 9);
            let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
            for coords in shape.coords() {
                tiles.insert(coords, HexMapTile::from_properties(120));
            }
            let mut world = World::new(shape, HexMap::from_tiles(tiles));
            let kinds: Vec<TerrainKind> = shape
                .coords()
                .map(OffsetCoords::from)
                .map(|offset| terrain(offset.col(), offset.row()))
                .collect();
            world.paint_terrain(&kinds);
            let raised = Recruitment {
                cost: [(Resource::Credits, 30)].into(),
                people: 50,
                turns: 2,
            };
            let guard = template(GUARD, 2).raised_for(raised.clone());
            world.register_unit_template(guard);
            let climber = template(CLIMBER, 2).raised_for(raised).climbing();
            world.register_unit_template(climber);
            world.register_unit_template(template(VETERAN, 3));
            let left = [(Resource::SmallArms, 20)].into();
            world.register_unit_template(template(ARMED, 0).giving_back(left));
            world.set_storage([(Resource::SmallArms, 50)].into());
            world.set_settlement_levels(SettlementLevels::new(vec![
                SettlementLevel::default(),
                SettlementLevel {
                    recruits_above: Some(100),
                    power_demand: draws,
                    ..SettlementLevel::default()
                },
            ]));
            let [first, second] = ["first", "second"].map(|name| {
                let mut nation = Nation::new(named(name), name.to_string());
                nation.resources_mut().replenish(Resource::Credits, credits);
                world.register_nation(nation)
            });
            let mut changes = TurnChanges::new();
            let mut writer = WorldMut::new(&mut world, &mut changes);
            let mut colony = Settlement::found("Seat".to_string(), first, at(4, 4));
            colony.start_upgrade(1);
            colony.advance_works();
            let seat = writer.insert_settlement(colony);
            writer.set_population(seat, 200);
            Self {
                session: GameSession::new(world, 7, first),
                first,
                second,
                seat,
            }
        }

        fn world(&self) -> &World {
            self.session.world()
        }

        fn place(&mut self, id: &str, owner: NationId, col: i16, row: i16) -> UnitId {
            let unit = Unit::recruit(&template(id, 0), owner, at(col, row));
            self.session.write(|world| world.insert_unit(unit))
        }

        fn raise(&mut self, id: &str) -> Result<(), CommandRejection> {
            let settlement = self.seat;
            self.session.submit(GameCommand::RaiseUnit {
                settlement,
                template: named(id),
            })
        }

        fn credits(&self) -> ResourceQuantity {
            let nation = self.world().nations().get(self.first).unwrap();
            nation.resources().quantity_of(Resource::Credits)
        }

        fn people(&self) -> u32 {
            let seat = self.world().settlements().get(self.seat).unwrap();
            self.world().population_of(seat)
        }

        fn unit(&self, unit: UnitId) -> &Unit {
            self.world().units().get(unit).expect("it stands")
        }

        /// Play a turn, the credits changing as its forecast told, and say what it told of its units.
        fn play_turn(&mut self) -> Vec<GameEvent> {
            let forecast = economy::forecast(self.world(), self.first);
            let told = forecast.stocks.get(&Resource::Credits);
            let change = told.map_or(0, |told| i64::from(told.gained) - i64::from(told.spent));
            let held = i64::from(self.credits());
            self.session.drain_events();
            self.session.begin_turn().expect("nothing holds it back");
            while !matches!(
                self.session.step(StepBudget::default()),
                TurnProgress::Done { .. }
            ) {}
            assert_eq!(i64::from(self.credits()), held + change, "as forecast");
            let mut events = self.session.drain_events();
            events.retain(|event| match event {
                GameEvent::UnitRaised { nation, .. } | GameEvent::UnitUnpaid { nation, .. } => {
                    *nation == self.first
                }
                _ => false,
            });
            events
        }
    }

    fn plain(_: i16, _: i16) -> TerrainKind {
        TerrainKind::Flat
    }

    #[test]
    fn test_a_unit_is_raised_out_of_the_people_of_its_settlement() {
        let mut field = Field::new(plain, 100, 0);
        field.raise(GUARD).expect("people and credits enough");
        assert_eq!((field.people(), field.credits()), (150, 70), "at once");
        let ordered = field.world().settlements().get(field.seat).unwrap();
        let raising = ordered.raising().expect("under way");
        assert_eq!(
            (raising.template(), raising.works().turns_left()),
            (&named(GUARD), 2)
        );
        assert_eq!(
            field.raise(GUARD),
            Err(CommandRejection::UnitRefused(
                "the settlement is raising one already"
            ))
        );

        assert_eq!(field.play_turn(), []);
        assert_eq!(field.world().units().iter().count(), 0);
        let told = field.play_turn();
        let [GameEvent::UnitRaised { unit, .. }] = told[..] else {
            panic!("one raised, got {told:?}");
        };
        let raised = field.unit(unit);
        assert_eq!(raised.owner(), field.first);
        assert_eq!(raised.position(), at(4, 4), "where it was raised");
        assert_eq!(raised.movement_left(), 3 * POINT, "ready to go");
        assert_eq!(field.credits(), 70, "no upkeep before it is there");
        field.play_turn();
        assert_eq!((field.people(), field.credits()), (150, 68));

        // and another one, down to the last the colony can spare
        field.raise(GUARD).expect("the first is done");
        assert_eq!(field.people(), 100);
        field.play_turn();
        field.play_turn();
        assert_eq!(
            field.raise(GUARD),
            Err(CommandRejection::TooFewPeople { missing: 50 })
        );
    }

    #[test]
    fn test_a_unit_comes_out_on_a_mountain_only_if_it_climbs() {
        // the settlement's tile is taken, and the ground around it is all mountains but for one tile
        let peaks = |col, row| match (col, row) {
            (4, 4) | (3, 4) => TerrainKind::Flat,
            _ => TerrainKind::Mountains,
        };
        let raised_at = |id: &str| {
            let mut field = Field::new(peaks, 100, 0);
            let resident = field.place(ARMED, field.first, 4, 4);
            field.raise(id).expect("people and credits enough");
            field.play_turn();
            field.play_turn();
            let mut units = field.world().units().iter();
            let raised = units.find(|&(id, _)| id != resident);
            raised.expect("it is there").1.position()
        };
        assert_eq!(raised_at(GUARD), at(3, 4), "the only one it can walk on");
        assert_eq!(raised_at(CLIMBER), at(5, 4), "the first there is");
    }

    #[test]
    fn test_what_keeps_a_settlement_from_raising_a_unit() {
        let mut field = Field::new(plain, 29, 0);
        assert_eq!(
            field.raise("ghost"),
            Err(CommandRejection::UnknownDefinition(named("ghost")))
        );
        assert_eq!(
            field.raise(VETERAN),
            Err(CommandRejection::UnitRefused("nobody raises any of these"))
        );
        assert!(matches!(
            field.raise(GUARD),
            Err(CommandRejection::InsufficientResources { .. })
        ));
        let (first, second) = (field.first, field.second);
        let [foothold, theirs] = [(first, 9), (second, 1)].map(|(owner, col)| {
            field.session.write(|world| {
                let seat = Settlement::found("Other".to_string(), owner, at(col, 4));
                let seat = world.insert_settlement(seat);
                world.set_population(seat, 1_000);
                seat
            })
        });
        let mut order = |settlement| {
            let template = named(GUARD);
            field.session.submit(GameCommand::RaiseUnit {
                settlement,
                template,
            })
        };
        assert_eq!(
            order(foothold),
            Err(CommandRejection::UnitRefused(
                "the settlement is too small to raise any"
            ))
        );
        assert!(matches!(order(theirs), Err(CommandRejection::NotYours(_))));
        assert_eq!((field.people(), field.credits()), (200, 29), "untouched");
    }

    #[test]
    fn test_a_unit_that_is_ready_waits_for_room() {
        // a causeway: (4, 4) has land on either side, and water everywhere else
        let causeway = |_: i16, row: i16| match row {
            4 => TerrainKind::Flat,
            _ => TerrainKind::ShallowWater,
        };
        let mut field = Field::new(causeway, 100, 0);
        let first = field.first;
        let [_, west, _] = [4, 3, 5].map(|col| field.place(GUARD, first, col, 4));
        field.raise(GUARD).expect("room is only looked for later");
        for _ in 0..4 {
            assert_eq!(field.play_turn(), []);
        }
        let go = GameCommand::MoveUnit {
            unit: west,
            path: vec![at(2, 4)],
        };
        field.session.submit(go).expect("out of the way");
        let told = field.play_turn();
        let [GameEvent::UnitRaised { unit, .. }] = told[..] else {
            panic!("one raised, got {told:?}");
        };
        assert_eq!(field.unit(unit).position(), at(3, 4), "the tile it left");
    }

    #[test]
    fn test_a_settlement_in_the_dark_raises_nobody() {
        let mut field = Field::new(plain, 100, 1);
        let first = field.first;
        field.raise(GUARD).expect("whatever its electricity");
        let power = |field: &mut Field, supply| {
            field.session.write(|world| {
                world.nation_mut(first).unwrap().set_power_supply(supply);
            });
        };
        let left = |field: &Field| {
            let seat = field.world().settlements().get(field.seat).unwrap();
            seat.raising().map(|raising| raising.works().turns_left())
        };
        for (supply, turns_left) in [(1, Some(1)), (0, Some(1)), (0, Some(1)), (1, None)] {
            power(&mut field, supply);
            field.play_turn();
            assert_eq!(left(&field), turns_left);
        }
    }

    #[test]
    fn test_units_are_paid_in_turn_and_one_that_is_not_gets_by_as_one_out_of_supply() {
        // 2 for the guard, then 3 for the veteran: a turn of both, then the guard alone
        let mut field = Field::new(plain, 7, 0);
        let (first, second) = (field.first, field.second);
        let guard = field.place(GUARD, first, 5, 4);
        let veteran = field.place(VETERAN, first, 6, 4);
        field.place(VETERAN, second, 10, 4);
        let payroll = economy::forecast(field.world(), first).payroll;
        assert_eq!(payroll.paid, [(Resource::Credits, 5)].into());
        assert_eq!(payroll.unpaid, []);
        assert_eq!(field.play_turn(), []);
        assert_eq!(field.credits(), 2);

        field.session.write(|world| {
            let mut events = crate::game::events::EventBuffer::new();
            let blow = Damage {
                suppressed: 2,
                lost: 0,
            };
            damage_unit(world, veteran, blow, &mut events);
        });
        let payroll = economy::forecast(field.world(), first).payroll;
        assert_eq!(payroll.paid, [(Resource::Credits, 2)].into());
        assert_eq!(payroll.unpaid, [veteran]);
        let look = |field: &Field, unit| {
            let unit = field.unit(unit);
            (
                unit.unpaid(),
                unit.turns_unsupplied(),
                unit.strength().suppressed(),
                unit.movement_left() / POINT,
            )
        };
        let told = GameEvent::UnitUnpaid {
            nation: first,
            unit: veteran,
        };
        assert_eq!(field.play_turn(), [told]);
        assert_eq!(field.credits(), 0);
        assert_eq!(
            look(&field, veteran),
            (true, 1, 2, 3),
            "it does not recover"
        );
        assert_eq!(look(&field, guard), (false, 0, 0, 3));

        let give = |field: &mut Field, credits| {
            field.session.write(|world| {
                let purse = world.nation_mut(first).unwrap().resources_mut();
                purse.replenish(Resource::Credits, credits);
            });
        };
        // in ID order: the guard is paid, and what is left is too little for the other
        give(&mut field, 2);
        assert_eq!(field.play_turn(), [], "told once");
        assert_eq!(look(&field, veteran), (true, 2, 2, 2), "and slows down");
        give(&mut field, 5);
        assert_eq!(field.play_turn(), []);
        assert_eq!(look(&field, veteran), (false, 0, 0, 3), "paid again");
    }

    #[test]
    fn test_a_unit_is_disbanded_and_costs_nothing_more() {
        let mut field = Field::new(plain, 10, 0);
        let (first, second) = (field.first, field.second);
        let own = field.place(GUARD, first, 5, 4);
        let theirs = field.place(GUARD, second, 10, 4);
        let mut disband = |unit| field.session.submit(GameCommand::DisbandUnit { unit });
        assert!(matches!(
            disband(theirs),
            Err(CommandRejection::NotYours(_))
        ));
        disband(own).expect("the nation's own");
        assert!(matches!(
            disband(own),
            Err(CommandRejection::UnknownEntity(_))
        ));
        assert!(field.world().units().get(own).is_none());
        assert_eq!((field.people(), field.credits()), (200, 10));
        field.play_turn();
        assert_eq!(field.credits(), 10);
    }

    #[test]
    fn test_a_unit_that_is_disbanded_leaves_its_equipment_as_far_as_there_is_room() {
        let mut field = Field::new(plain, 10, 0);
        let first = field.first;
        let armed: Vec<UnitId> = (5..8)
            .map(|col| field.place(ARMED, first, col, 4))
            .collect();
        let arms = |field: &Field| {
            let nation = field.world().nations().get(first).unwrap();
            nation.resources().quantity_of(Resource::SmallArms)
        };
        // room for 50 of them, and 20 come back of each
        for (unit, held, told) in [
            (armed[0], 20, Some("Back in stock: 20 small arms.")),
            (armed[1], 40, Some("Back in stock: 20 small arms.")),
            (armed[2], 50, Some("Back in stock: 10 small arms.")),
        ] {
            field.session.drain_events();
            let disband = GameCommand::DisbandUnit { unit };
            field.session.submit(disband).expect("the nation's own");
            assert_eq!(arms(&field), held);
            let events = field.session.drain_events();
            let logged = events.iter().find_map(|event| match event {
                GameEvent::Log { message, .. } => Some(message.as_str()),
                _ => None,
            });
            assert_eq!(logged, told);
        }
    }

    /// How many of a unit's companies are active, suppressed and lost.
    fn companies(field: &Field, unit: UnitId) -> (u8, u8, u8) {
        let strength = field.unit(unit).strength();
        (strength.active(), strength.suppressed(), strength.lost())
    }

    fn lose(field: &mut Field, unit: UnitId, lost: u8) {
        let blow = Damage {
            lost,
            suppressed: 0,
        };
        let mut events = crate::game::events::EventBuffer::new();
        field
            .session
            .write(|world| damage_unit(world, unit, blow, &mut events));
    }

    #[test]
    fn test_a_lost_company_is_replaced_for_its_share_of_the_unit() {
        // a guard takes 50 people and 30 credits, and has 4 companies: 13 and 8 for each, rounded up
        let mut field = Field::new(plain, 100, 0);
        let first = field.first;
        let guard = field.place(GUARD, first, 5, 4);
        let replace =
            |field: &mut Field, unit| field.session.submit(GameCommand::ReplaceCompany { unit });
        let refused = |refusal| Err(CommandRejection::ReplacementRefused(refusal));
        assert_eq!(
            replace(&mut field, guard),
            refused(ReplaceRefusal::NoneLost)
        );

        lose(&mut field, guard, 3);
        field.session.drain_events();
        replace(&mut field, guard).expect("people, credits and supply enough");
        assert_eq!(companies(&field, guard), (1, 1, 2), "it arrives suppressed");
        assert_eq!((field.people(), field.credits()), (187, 92));
        let told = GameEvent::CompanyReplaced {
            nation: first,
            unit: guard,
            settlement: field.seat,
        };
        assert_eq!(field.session.drain_events(), [told]);
        assert_eq!(
            replace(&mut field, guard),
            refused(ReplaceRefusal::ReplacedAlready)
        );
        field.play_turn();
        assert_eq!(companies(&field, guard), (2, 0, 2));
        replace(&mut field, guard).expect("another turn, another one");
        assert_eq!(companies(&field, guard), (2, 1, 1));
    }

    #[test]
    fn test_what_keeps_a_company_from_being_replaced() {
        let mut field = Field::new(plain, 100, 0);
        let (first, second) = (field.first, field.second);
        let guard = field.place(GUARD, first, 5, 4);
        let veteran = field.place(VETERAN, first, 6, 4);
        let theirs = field.place(GUARD, second, 10, 4);
        for unit in [guard, veteran, theirs] {
            lose(&mut field, unit, 1);
        }
        let seat = field.seat;
        let replace =
            |field: &mut Field, unit| field.session.submit(GameCommand::ReplaceCompany { unit });
        let refused = |refusal| Err(CommandRejection::ReplacementRefused(refusal));
        assert_eq!(
            replace(&mut field, veteran),
            refused(ReplaceRefusal::NeverRaised)
        );
        let of_them = replace(&mut field, theirs);
        assert!(matches!(of_them, Err(CommandRejection::NotYours(_))));

        // one that has been without supply, whether or not it is back in it
        let out_for = |field: &mut Field, turns| {
            let unsupply = |world: &mut WorldMut<'_>| {
                world.unit_mut(guard).unwrap().set_turns_unsupplied(turns);
            };
            field.session.write(unsupply);
        };
        out_for(&mut field, 1);
        assert_eq!(
            replace(&mut field, guard),
            refused(ReplaceRefusal::OutOfSupply)
        );
        out_for(&mut field, 0);

        // 100 stay whatever the colony raises
        let people = |field: &mut Field, people| {
            field
                .session
                .write(|world| world.set_population(seat, people));
        };
        people(&mut field, 110);
        assert_eq!(
            replace(&mut field, guard),
            Err(CommandRejection::TooFewPeople { missing: 3 })
        );
        people(&mut field, 200);
        field.session.write(|world| {
            let purse = world.nation_mut(first).unwrap().resources_mut();
            economy::take(purse, &[(Resource::Credits, 95)].into());
        });
        assert_eq!(
            replace(&mut field, guard),
            Err(CommandRejection::InsufficientResources {
                resource: Resource::Credits,
                missing: 3
            })
        );
        assert_eq!(field.people(), 200, "untouched");
        assert_eq!(companies(&field, guard), (3, 0, 1));
    }

    #[test]
    fn test_a_unit_gives_back_what_its_companies_left_have() {
        let mut field = Field::new(plain, 10, 0);
        let armed = field.place(ARMED, field.first, 5, 4);
        lose(&mut field, armed, 3);
        let disband = GameCommand::DisbandUnit { unit: armed };
        field.session.submit(disband).expect("the nation's own");
        let nation = field.world().nations().get(field.first).unwrap();
        let held = nation.resources().quantity_of(Resource::SmallArms);
        assert_eq!(held, 5, "a quarter of 20");
    }
}

//! What buildings cost and make, and the turn that settles it.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    buildings::{BuildingProduction, HaltCause},
    effects::{Effects, Figure, Flow},
    ids::{BuildingId, DepositId, NationId, SettlementId},
    nations::Nation,
    outposts,
    people::rules::{Lot, Need, Outlook, Surplus},
    power::{self, Consumer, Grid, Ledger},
    recruiting::{self, Payroll},
    resources::{
        Resource, ResourceData, ResourceDataStorage, ResourceDataStore, ResourceDeposit,
        ResourceQuantity, quantity,
    },
    roads,
    storage::{self, Storage},
};

// `BTreeMap` rather than `HashMap`: costs are iterated during turn resolution, and a resolution
// whose outcome depends on iteration order is not reproducible from a seed.

/// Construction cost.
pub type ConstructionCosts = BTreeMap<Resource, ResourceQuantity>;

/// Maintenance cost, per turn.
pub type MaintenanceCosts = BTreeMap<Resource, ResourceQuantity>;

/// The first resource a stockpile holds too little of to pay `bill` in full, and how much is
/// missing; `None` when it can pay all of it.
pub fn shortfall(
    stockpile: &ResourceDataStorage,
    bill: &BTreeMap<Resource, ResourceQuantity>,
) -> Option<(Resource, ResourceQuantity)> {
    bill.iter().find_map(|(&resource, &amount)| {
        let held = stockpile.quantity_of(resource);
        (held < amount).then(|| (resource, amount - held))
    })
}

/// Take `bill` out of a stockpile `shortfall` found enough in.
pub fn take(stockpile: &mut ResourceDataStorage, bill: &BTreeMap<Resource, ResourceQuantity>) {
    for (&resource, &amount) in bill {
        stockpile.consume(resource, amount);
    }
}

/// One turn of a nation's people, settlement by settlement in ID order: each one's pay their taxes,
/// then eat and drink, before anything else takes of the stockpile. All of them do or none does - as
/// with electricity, less than it takes serves nothing, and is left to the next settlement.
pub fn run_people(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    for id in settlements_of(world.world(), nation) {
        let household = household_of(world.world(), id);
        let Some(payer) = world.nation_mut(nation) else {
            return;
        };
        let starving = !household.settle(payer.resources_mut()).is_empty();
        let was_starving = world
            .world()
            .settlements()
            .get(id)
            .is_some_and(|settlement| settlement.starving());
        if starving == was_starving {
            continue;
        }
        if let Some(settlement) = world.settlement_mut(id) {
            settlement.set_starving(starving);
        }
        if starving {
            events.push(GameEvent::FamineStarted {
                nation,
                settlement: id,
            });
        }
    }
}

/// Have the people who come or leave do so, as a turn's `forecast` said.
pub fn move_people(world: &mut WorldMut<'_>, outlooks: &[Outlook]) {
    for outlook in outlooks.iter().filter(|outlook| outlook.change != 0) {
        let people = outlook.people.saturating_add_signed(outlook.change);
        world.set_population(outlook.settlement, people);
    }
}

/// What the people of a settlement pay and take of a turn.
struct Household {
    people: u32,
    /// What moves their settlement's figures.
    effects: Effects,
    taxes: ResourceQuantity,
    meals: BTreeMap<Resource, ResourceQuantity>,
    research: Figure,
}

impl Household {
    /// Have them pay, then eat and drink if there is enough for all of them. Returns what there was
    /// too little of. The one place it is decided, for the turn and its forecast to agree.
    fn settle(&self, stockpile: &mut ResourceDataStorage) -> Vec<Need> {
        if self.taxes > 0 {
            stockpile.replenish(Resource::Credits, self.taxes);
        }
        let missing: Vec<Need> = [(Resource::Food, Need::Food), (Resource::Water, Need::Water)]
            .into_iter()
            .filter(|(resource, _)| stockpile.quantity_of(*resource) < self.meal(*resource))
            .map(|(_, need)| need)
            .collect();
        if missing.is_empty() {
            take(stockpile, &self.meals);
        }
        missing
    }

    fn meal(&self, resource: Resource) -> ResourceQuantity {
        self.meals.get(&resource).copied().unwrap_or(0)
    }
}

fn household_of(world: &World, id: SettlementId) -> Household {
    let people = world
        .settlements()
        .get(id)
        .map_or(0, |settlement| world.population_of(settlement));
    let rules = world.people_rules();
    let effects = world.effects_on(id);
    Household {
        people,
        taxes: rules.taxes(people, &effects),
        meals: rules.meals(people, &effects),
        research: rules.research(people),
        effects,
    }
}

fn settlements_of(world: &World, nation: NationId) -> Vec<SettlementId> {
    world
        .settlements()
        .iter()
        .filter(|(_, settlement)| settlement.owner() == nation)
        .map(|(id, _)| id)
        .collect()
}

/// One turn of a nation's buildings, in `power::settling_order`: each one that works pays its
/// maintenance, draws its electricity and makes its production, then its works advance a turn. Its
/// settlements draw theirs on the way. One that is cut off does none of it, its works included (see
/// `outposts::cut_off`, read before any of it runs).
///
/// Working first is what makes an upgrading building keep its level until the upgrade is done: the
/// turn its works complete, it was already settled at the level it had. The order is fixed so that
/// a playthrough replays: a building's production can pay for a later one's maintenance in the same
/// turn, and when the stockpile or the electricity runs short, the earlier one is the one served. None makes
/// what there is no room for under `limits`, worked out before the turn.
pub fn run_buildings(
    world: &mut WorldMut<'_>,
    nation: NationId,
    limits: &Storage,
    events: &mut EventBuffer,
) {
    let base = world.world().nations().get(nation);
    let mut ledger = Ledger::new(base.map_or(0, |nation| nation.power_supply()));
    let cut_off = outposts::cut_off(world.world(), nation);
    for consumer in power::settling_order(world.world(), nation) {
        match consumer {
            Consumer::Building(building) => {
                operate(
                    world,
                    nation,
                    building,
                    &cut_off,
                    limits,
                    &mut ledger,
                    events,
                );
                if !cut_off.contains(&building) {
                    advance_works(world, nation, building, events);
                }
            }
            Consumer::Settlement(settlement) => {
                light(world, nation, settlement, &mut ledger, events);
            }
        }
    }
}

/// One turn of what a nation's settlements have under way, each in ID order: the works on the
/// settlement itself, which raise it a level on the last, then those of the districts it lays out,
/// which can be built on from there. Those of a settlement without electricity wait for it.
pub fn run_settlement_works(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    raise_settlements(world, nation, events);
    let under_way: Vec<(CubeCoords, String)> = {
        let state = world.world();
        state
            .settlements()
            .iter()
            .filter(|(_, settlement)| settlement.owner() == nation && !settlement.dark())
            .flat_map(|(id, settlement)| {
                state
                    .districts_of(id)
                    .into_iter()
                    .filter(|(_, district)| district.works().is_some())
                    .map(|(coords, _)| (coords, settlement.name().to_string()))
            })
            .collect()
    };
    let mut finished = false;
    for (coords, name) in under_way {
        if let Some(district) = world
            .tile_mut(coords)
            .and_then(|tile| tile.artificial_mut().district_mut())
            && district.advance_works()
        {
            finished = true;
            events.push(GameEvent::Log {
                nation: Some(nation),
                message: format!("A district of {name} is laid out."),
            });
        }
    }
    if finished {
        roads::pave_streets(world);
    }
}

fn raise_settlements(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let under_way: Vec<SettlementId> = world
        .world()
        .settlements()
        .iter()
        .filter(|(_, settlement)| {
            settlement.owner() == nation && !settlement.dark() && settlement.works().is_some()
        })
        .map(|(id, _)| id)
        .collect();
    for id in under_way {
        if let Some(settlement) = world.settlement_mut(id)
            && settlement.advance_works()
        {
            events.push(GameEvent::SettlementUpgraded {
                nation,
                settlement: id,
                stage: settlement.stage(),
            });
        }
    }
}

/// What a stockpile gains and loses over a turn's economy phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Forecast {
    /// Its income, and what buildings make of it.
    pub gained: ResourceQuantity,
    /// Its depletion, and what buildings take of it for their maintenance.
    pub spent: ResourceQuantity,
}

/// What a nation's next economy phase comes to, as things stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NationForecast {
    /// What each of its stockpiles gains and loses. Every resource the turn leaves a stockpile of
    /// is in, at zero if nothing changes it.
    pub stocks: BTreeMap<Resource, Forecast>,
    /// Its electricity, which is no stockpile.
    pub grid: Grid,
    /// What each of its settlements and operating buildings has to do with it, in the order they
    /// are settled in. The nation's own income, depletion and electricity are nobody's share.
    pub shares: Vec<Share>,
    /// The points its research gets.
    pub research: Figure,
    /// What becomes of the people of each of its settlements, in ID order.
    pub people: Vec<Outlook>,
    /// Its buildings that are cut off, those still being built included, in ID order.
    pub cut_off: Vec<BuildingId>,
    /// What its units take, and those there is nothing left for.
    pub payroll: Payroll,
}

impl NationForecast {
    /// What a settlement or a building has to do with it: nothing for one without a share.
    pub fn changes_of(&self, consumer: Consumer) -> BTreeMap<Resource, i64> {
        self.shares
            .iter()
            .find(|share| share.consumer == consumer)
            .map(|share| share.changes.clone())
            .unwrap_or_default()
    }
}

/// What one building or settlement changes of its nation's next turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub consumer: Consumer,
    /// What it makes less what it takes, by resource, without those it leaves as they were: nothing
    /// for a building that is off, cut off or halts. A settlement's are its people's: their taxes, and what
    /// they eat and drink when there is enough of it. Its electricity is there too, what it asks for
    /// being counted served or not, as in `Grid::demand`.
    pub changes: BTreeMap<Resource, i64>,
    /// The points of research it makes, to the hundredth: they are no stock, and none is rounded away.
    pub research: Figure,
}

impl Share {
    fn of(consumer: Consumer) -> Self {
        Self {
            consumer,
            changes: BTreeMap::new(),
            research: Figure::default(),
        }
    }

    fn add(&mut self, resource: Resource, change: i64) {
        let total = self.changes.entry(resource).or_default();
        *total += change;
        if *total == 0 {
            self.changes.remove(&resource);
        }
    }
}

/// What each of a nation's stockpiles gains and loses in its next economy phase, and what its
/// electricity comes to, as things stand.
///
/// The phase itself, played on a copy of the stockpile: its income and depletion, then its people's
/// taxes and meals, then its buildings and settlements in the order they are settled in - each
/// building paid for and powered works and makes what its deposit yields; one that is not, halted or
/// not, makes nothing - and last its units' upkeep. Played rather than summed, so that the figure the player is shown is the
/// change the turn makes, shortfalls and all.
///
/// Who comes and who leaves is read from it too, and so is what research gets: the turn does as it says. See
/// `move_people` and `research::run_research`.
pub fn forecast(world: &World, nation: NationId) -> NationForecast {
    let Some(payer) = world.nations().get(nation) else {
        return NationForecast::default();
    };
    let mut stockpile = payer.resources().clone();
    let mut forecast: BTreeMap<Resource, Forecast> = BTreeMap::new();
    let mut ledger = Ledger::new(payer.power_supply());
    let mut grid = Grid {
        coming: power::coming(world, nation),
        ..Grid::default()
    };
    let limits = storage::limits_of(world, nation);
    stockpile.update_with(&limits, &mut |resource, income, depletion| {
        let entry = forecast.entry(resource).or_default();
        entry.gained = entry.gained.saturating_add(income);
        entry.spent = entry.spent.saturating_add(depletion);
    });

    // each with what its people missed, and what they are housed in - its buildings to come
    let mut households: BTreeMap<SettlementId, (Household, Vec<Need>, u32)> = BTreeMap::new();
    for id in settlements_of(world, nation) {
        let household = household_of(world, id);
        let missing = household.settle(&mut stockpile);
        if household.taxes > 0 {
            let entry = forecast.entry(Resource::Credits).or_default();
            entry.gained = entry.gained.saturating_add(household.taxes);
        }
        if missing.is_empty() {
            for (&resource, &amount) in &household.meals {
                let entry = forecast.entry(resource).or_default();
                entry.spent = entry.spent.saturating_add(amount);
            }
        }
        households.insert(id, (household, missing, world.housing_of(id)));
    }

    let cut_off = outposts::cut_off(world, nation);
    let mut shares = Vec::new();
    for consumer in power::settling_order(world, nation) {
        let mut share = Share::of(consumer);
        let id = match consumer {
            Consumer::Building(id) => id,
            Consumer::Settlement(id) => {
                if let Some((household, missing, _)) = households.get(&id) {
                    share.add(Resource::Credits, i64::from(household.taxes));
                    if missing.is_empty() {
                        for (&resource, &amount) in &household.meals {
                            share.add(resource, -i64::from(amount));
                        }
                    }
                    share.research = household.research;
                }
                let demand = demand_of(world, id);
                grid.settlements += u64::from(demand);
                if !ledger.draw(demand) {
                    grid.dark.push(id);
                }
                share.add(Resource::Electricity, -i64::from(demand));
                shares.push(share);
                continue;
            }
        };
        let Some(shift) = shift_of(world, id, &cut_off) else {
            continue;
        };
        let shift = shift.with_room_in(&limits, &stockpile);
        match shift.judge(&stockpile, &mut ledger) {
            Verdict::Works => {}
            Verdict::Off | Verdict::CutOff | Verdict::Halts(HaltCause::Unpaid) => {
                shares.push(share);
                continue;
            }
            Verdict::Halts(HaltCause::Unpowered) => {
                grid.short.push(id);
                share.add(Resource::Electricity, -i64::from(shift.power_demand));
                shares.push(share);
                continue;
            }
        }
        share.add(
            Resource::Electricity,
            i64::from(shift.power_supply) - i64::from(shift.power_demand),
        );
        if let Some((.., housing)) = world
            .buildings()
            .get(id)
            .and_then(|building| households.get_mut(&building.settlement()?))
        {
            *housing = housing.saturating_add(shift.housing);
        }
        share.research = shift.research;
        let made = output(
            &shift,
            |resource| shift.room_for(&limits, &stockpile, resource),
            |deposit, wanted| {
                world
                    .deposits()
                    .get(deposit)
                    .and_then(held)
                    .map_or(0, |(_, data)| yield_of(data, wanted))
            },
        );
        take(&mut stockpile, &shift.maintenance);
        for (&resource, &amount) in &shift.maintenance {
            let entry = forecast.entry(resource).or_default();
            entry.spent = entry.spent.saturating_add(amount);
            share.add(resource, -i64::from(amount));
        }
        for (resource, amount) in made {
            if amount > 0 {
                stockpile.replenish(resource, amount);
                let entry = forecast.entry(resource).or_default();
                entry.gained = entry.gained.saturating_add(amount);
                share.add(resource, i64::from(amount));
            }
        }
        shares.push(share);
    }
    let payroll = recruiting::pay_units(world, nation, &mut stockpile);
    for (&resource, &amount) in &payroll.paid {
        let entry = forecast.entry(resource).or_default();
        entry.spent = entry.spent.saturating_add(amount);
    }
    for &resource in stockpile.keys() {
        forecast.entry(resource).or_default();
    }
    grid.close(&ledger);

    // what the turn makes beyond what it uses - a meal nobody got being wanted all the same, for no
    // settlement to grow on the food another starves for
    let spare = |resource: Resource| {
        let wanted: i64 = households
            .values()
            .filter(|(_, missing, _)| !missing.is_empty())
            .map(|(household, ..)| i64::from(household.meal(resource)))
            .sum();
        let turn = forecast.get(&resource).copied().unwrap_or_default();
        i64::from(turn.gained) - i64::from(turn.spent) - wanted
    };
    let mut surplus = Surplus {
        food: spare(Resource::Food),
        water: spare(Resource::Water),
    };
    let people = households
        .into_iter()
        .map(|(settlement, (household, missing, housing))| {
            let lot = Lot {
                people: household.people,
                housing,
                missing,
                dark: grid.dark.contains(&settlement),
            };
            let rules = world.people_rules();
            let (change, wants) = rules.change(&lot, &household.effects, &mut surplus);
            Outlook {
                settlement,
                people: lot.people,
                housing: lot.housing,
                change,
                wants,
                starving: !lot.missing.is_empty(),
                taxes: household.taxes,
                meals: household.meals,
            }
        })
        .collect();
    NationForecast {
        stocks: forecast,
        grid,
        research: shares.iter().map(|share| share.research).sum(),
        shares,
        people,
        cut_off: cut_off.into_iter().collect(),
        payroll,
    }
}

/// What a working building's level asks and gives, read before anything is written.
struct Shift {
    /// What it takes out of the stockpile, its electricity left out.
    maintenance: MaintenanceCosts,
    /// What it adds to the stockpile, likewise.
    production: BuildingProduction,
    power_supply: ResourceQuantity,
    power_demand: ResourceQuantity,
    /// The points of research it makes.
    research: Figure,
    /// The people of its settlement it houses.
    housing: u32,
    /// The resource it extracts, and the deposit of it on its tile.
    extracted: Option<(Resource, Option<DepositId>)>,
    /// What it would draw from that deposit a turn, one with another.
    pace: Option<Figure>,
    switched_off: bool,
    /// Out of supply, or on land that is: see `outposts::cut_off`.
    cut_off: bool,
    halt: Option<HaltCause>,
}

/// What a building does of its turn.
enum Verdict {
    Works,
    /// Switched off by its owner.
    Off,
    /// It wants for nothing until supply is back: like one switched off, it is not halted.
    CutOff,
    Halts(HaltCause),
}

impl Shift {
    /// Whether it works this turn, and what it makes and draws of the nation's electricity if so.
    /// The one place it is decided, for the turn and its forecast to agree.
    ///
    /// All or nothing, both for its maintenance and for its electricity. One that cannot be paid
    /// asks for no electricity: it would not use it.
    fn judge(&self, stockpile: &ResourceDataStorage, ledger: &mut Ledger) -> Verdict {
        if self.switched_off {
            return Verdict::Off;
        }
        if self.cut_off {
            return Verdict::CutOff;
        }
        if shortfall(stockpile, &self.maintenance).is_some() {
            return Verdict::Halts(HaltCause::Unpaid);
        }
        if !ledger.draw(self.power_demand) {
            return Verdict::Halts(HaltCause::Unpowered);
        }
        ledger.supply(self.power_supply);
        Verdict::Works
    }

    /// The same one as a turn finds it: with no room left for anything it makes, it leaves alone what it
    /// makes it of. It stays open all the same, and takes its credits and its electricity.
    ///
    /// One that makes or houses something else than goods has its use whatever the stock.
    fn with_room_in(mut self, limits: &Storage, stockpile: &ResourceDataStorage) -> Self {
        let mut goods = self.production.iter().filter(|(_, made)| **made > 0);
        let full = self.power_supply == 0
            && self.research == Figure::default()
            && self.housing == 0
            && goods.clone().next().is_some()
            && goods.all(|(&resource, _)| self.room_for(limits, stockpile, resource) == 0);
        if full {
            self.maintenance
                .retain(|resource, _| *resource == Resource::Credits);
        }
        self
    }

    /// How much more of a resource there is room for once it paid its maintenance.
    fn room_for(
        &self,
        limits: &Storage,
        stockpile: &ResourceDataStorage,
        resource: Resource,
    ) -> ResourceQuantity {
        let spent = self.maintenance.get(&resource).copied().unwrap_or(0);
        storage::room_for(limits, stockpile, resource, spent)
    }
}

fn shift_of(state: &World, id: BuildingId, cut_off: &BTreeSet<BuildingId>) -> Option<Shift> {
    let building = state.buildings().get(id)?;
    // still being built: nothing to pay, nothing to make
    if !building.is_operating() {
        return None;
    }
    let template = state.building_template(building.template())?;
    let level = state.building_figures(
        template,
        building.level(),
        building.owner(),
        building.settlement(),
    )?;
    let extracted = template.deposit().map(|resource| {
        let deposit = state.tile(building.position()).and_then(|tile| {
            tile.natural().deposits().iter().copied().find(|&deposit| {
                state
                    .deposits()
                    .get(deposit)
                    .is_some_and(|deposit| deposit.resource() == Some(resource))
            })
        });
        (resource, deposit)
    });
    let made = |resource| level.production.get(&resource).copied().unwrap_or_default();
    let stored = |flow: &Flow| {
        flow.iter()
            .filter(|(resource, _)| resource.is_stored())
            .map(|(&resource, figure)| (resource, quantity(figure.on_turn(state.turn()))))
            .collect()
    };
    Some(Shift {
        maintenance: stored(&level.maintenance),
        production: stored(&level.production),
        power_supply: level.power_supply(),
        power_demand: level.power_demand(),
        research: made(Resource::Research),
        housing: level.housing,
        pace: template
            .deposit()
            .and_then(|resource| level.production.get(&resource).copied()),
        extracted,
        switched_off: building.switched_off(),
        cut_off: cut_off.contains(&id),
        halt: building.halt(),
    })
}

/// The electricity a settlement asks for, by its level.
fn demand_of(world: &World, id: SettlementId) -> ResourceQuantity {
    world.power_demand_of(id)
}

/// What a paid building makes: its production as far as there is `room` for it, the resource it extracts
/// being what `draw` gets out of the deposit under it - nothing, without one.
fn output(
    shift: &Shift,
    room: impl Fn(Resource) -> ResourceQuantity,
    draw: impl FnOnce(DepositId, ResourceQuantity) -> ResourceQuantity,
) -> BuildingProduction {
    let mut made = shift.production.clone();
    for (&resource, amount) in &mut made {
        *amount = (*amount).min(room(resource));
    }
    if let Some((resource, deposit)) = shift.extracted {
        let wanted = made.get(&resource).copied().unwrap_or(0);
        made.insert(resource, deposit.map_or(0, |deposit| draw(deposit, wanted)));
    }
    made
}

fn operate(
    world: &mut WorldMut<'_>,
    nation: NationId,
    id: BuildingId,
    cut_off: &BTreeSet<BuildingId>,
    limits: &Storage,
    ledger: &mut Ledger,
    events: &mut EventBuffer,
) {
    let Some(shift) = shift_of(world.world(), id, cut_off) else {
        return;
    };
    let Some(payer) = world.world().nations().get(nation) else {
        return;
    };

    let shift = shift.with_room_in(limits, payer.resources());

    // a building that halts takes nothing and makes nothing - told the turn it stops, not every
    // turn it stays stopped
    let verdict = shift.judge(payer.resources(), ledger);
    let halt = match verdict {
        Verdict::Halts(cause) => Some(cause),
        Verdict::Works | Verdict::Off | Verdict::CutOff => None,
    };
    if halt != shift.halt {
        if let Some(building) = world.building_mut(id) {
            building.set_halt(halt);
        }
        if let Some(cause) = halt
            && shift.halt.is_none()
        {
            events.push(GameEvent::BuildingHalted {
                nation,
                building: id,
                cause,
            });
        }
    }
    if !matches!(verdict, Verdict::Works) {
        return;
    }

    let stockpile = world.world().nations().get(nation).map(Nation::resources);
    let rooms: Storage = shift
        .production
        .keys()
        .filter_map(|&resource| Some((resource, shift.room_for(limits, stockpile?, resource))))
        .collect();
    let made = output(
        &shift,
        |resource| rooms.get(&resource).copied().unwrap_or(0),
        |deposit, wanted| draw(world, nation, deposit, wanted, shift.pace, events),
    );
    if let Some(payer) = world.nation_mut(nation) {
        let stockpile = payer.resources_mut();
        take(stockpile, &shift.maintenance);
        for (resource, amount) in made {
            if amount > 0 {
                stockpile.replenish(resource, amount);
            }
        }
    }
}

/// Have a settlement draw its electricity, all of it or none - told the turn it goes dark, once.
fn light(
    world: &mut WorldMut<'_>,
    nation: NationId,
    id: SettlementId,
    ledger: &mut Ledger,
    events: &mut EventBuffer,
) {
    let dark = !ledger.draw(demand_of(world.world(), id));
    let was_dark = world
        .world()
        .settlements()
        .get(id)
        .is_some_and(|settlement| settlement.dark());
    if dark == was_dark {
        return;
    }
    if let Some(settlement) = world.settlement_mut(id) {
        settlement.set_dark(dark);
    }
    if dark {
        events.push(GameEvent::SettlementDark {
            nation,
            settlement: id,
        });
    }
}

/// Take up to `wanted` out of a deposit, and say how much came.
///
/// A deposit that recharges - water - yields up to its recharge every turn and never runs out. One
/// with a stock runs it down, at a rate its `turns_left` is read from, and the turn it runs dry is
/// told once.
fn draw(
    world: &mut WorldMut<'_>,
    nation: NationId,
    id: DepositId,
    wanted: ResourceQuantity,
    pace: Option<Figure>,
    events: &mut EventBuffer,
) -> ResourceQuantity {
    let Some((resource, stock, drawn)) = world.world().deposits().get(id).and_then(|deposit| {
        let (resource, data) = held(deposit)?;
        Some((resource, data.quantity(), yield_of(data, wanted)))
    }) else {
        return 0;
    };
    if stock == 0 {
        // nothing changes on a deposit that springs back, or on one long run dry
        return drawn;
    }

    if let Some(deposit) = world.deposit_mut(id) {
        deposit.resources_mut().consume(resource, drawn);
        if let Some(pace) = pace {
            deposit.set_pace(pace);
        }
    }
    if drawn == stock {
        events.push(GameEvent::DepositExhausted {
            nation,
            deposit: id,
        });
    }
    drawn
}

/// The resource a deposit holds, and how much of it.
fn held(deposit: &ResourceDeposit) -> Option<(Resource, &ResourceData)> {
    let resource = deposit.resource()?;
    Some((resource, deposit.resources().get(&resource)?))
}

/// What a deposit gives of `wanted`: out of its stock while it has one, and of a deposit that
/// springs back - no stock, a recharge - up to its recharge.
fn yield_of(data: &ResourceData, wanted: ResourceQuantity) -> ResourceQuantity {
    match data.quantity() {
        0 => wanted.min(data.income().unwrap_or(0)),
        stock => wanted.min(stock),
    }
}

fn advance_works(
    world: &mut WorldMut<'_>,
    nation: NationId,
    id: BuildingId,
    events: &mut EventBuffer,
) {
    let under_way = world
        .world()
        .buildings()
        .get(id)
        .is_some_and(|building| building.works().is_some());
    if !under_way {
        return;
    }
    if let Some(building) = world.building_mut(id)
        && building.advance_works()
    {
        events.push(GameEvent::BuildingCompleted {
            nation,
            building: id,
            level: building.level(),
        });
        outposts::open_land(world, id);
    }
}

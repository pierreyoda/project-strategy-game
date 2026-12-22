//! What buildings cost and make, and the turn that settles it.

use std::collections::BTreeMap;

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
};

use super::{
    buildings::{BuildingProduction, HaltCause},
    ids::{BuildingId, DepositId, NationId, SettlementId},
    power::{self, Consumer, Grid, Ledger},
    resources::{
        Resource, ResourceData, ResourceDataStorage, ResourceDataStore, ResourceDeposit,
        ResourceQuantity,
    },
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

/// One turn of a nation's buildings, in `power::settling_order`: each one that works pays its
/// maintenance, draws its electricity and makes its production, then its works advance a turn. Its
/// settlements draw theirs on the way.
///
/// Working first is what makes an upgrading building keep its level until the upgrade is done: the
/// turn its works complete, it was already settled at the level it had. The order is fixed so that
/// a playthrough replays: a building's production can pay for a later one's maintenance in the same
/// turn, and when the stockpile or the electricity runs short, the earlier one is the one served.
pub fn run_buildings(world: &mut WorldMut<'_>, nation: NationId, events: &mut EventBuffer) {
    let base = world.world().nations().get(nation);
    let mut ledger = Ledger::new(base.map_or(0, |nation| nation.power_supply()));
    for consumer in power::settling_order(world.world(), nation) {
        match consumer {
            Consumer::Building(building) => {
                operate(world, nation, building, &mut ledger, events);
                advance_works(world, nation, building, events);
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
    for (coords, name) in under_way {
        if let Some(district) = world
            .tile_mut(coords)
            .and_then(|tile| tile.artificial_mut().district_mut())
            && district.advance_works()
        {
            events.push(GameEvent::Log {
                nation: Some(nation),
                message: format!("A district of {name} is laid out."),
            });
        }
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
}

/// What one building or settlement changes of its nation's next turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub consumer: Consumer,
    /// What it makes less what it takes, by resource, without those it leaves as they were: nothing
    /// for a building that is off or halts. Its electricity is there too, what it asks for being
    /// counted served or not, as in `Grid::demand`.
    pub changes: BTreeMap<Resource, i32>,
}

impl Share {
    fn of(consumer: Consumer) -> Self {
        Self {
            consumer,
            changes: BTreeMap::new(),
        }
    }

    fn add(&mut self, resource: Resource, change: i32) {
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
/// The phase itself, played on a copy of the stockpile: its income and depletion, then its
/// buildings and settlements in the order they are settled in - each building paid for and powered
/// works and makes what its deposit yields; one that is not, halted or not, makes nothing. Played
/// rather than summed, so that the figure the player is shown is the change the turn makes,
/// shortfalls and all.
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
    stockpile.update_with(&mut |resource, income, depletion| {
        let entry = forecast.entry(resource).or_default();
        entry.gained = entry.gained.saturating_add(income);
        entry.spent = entry.spent.saturating_add(depletion);
    });

    let mut shares = Vec::new();
    for consumer in power::settling_order(world, nation) {
        let mut share = Share::of(consumer);
        let id = match consumer {
            Consumer::Building(id) => id,
            Consumer::Settlement(id) => {
                let demand = demand_of(world, id);
                grid.settlements += u32::from(demand);
                if !ledger.draw(demand) {
                    grid.dark.push(id);
                }
                share.add(Resource::Electricity, -i32::from(demand));
                shares.push(share);
                continue;
            }
        };
        let Some(shift) = shift_of(world, id) else {
            continue;
        };
        match shift.judge(&stockpile, &mut ledger) {
            Verdict::Works => {}
            Verdict::Off | Verdict::Halts(HaltCause::Unpaid) => {
                shares.push(share);
                continue;
            }
            Verdict::Halts(HaltCause::Unpowered) => {
                grid.short.push(id);
                share.add(Resource::Electricity, -i32::from(shift.power_demand));
                shares.push(share);
                continue;
            }
        }
        share.add(
            Resource::Electricity,
            i32::from(shift.power_supply) - i32::from(shift.power_demand),
        );
        take(&mut stockpile, &shift.maintenance);
        for (&resource, &amount) in &shift.maintenance {
            let entry = forecast.entry(resource).or_default();
            entry.spent = entry.spent.saturating_add(amount);
            share.add(resource, -i32::from(amount));
        }
        let made = output(&shift, |deposit, wanted| {
            world
                .deposits()
                .get(deposit)
                .and_then(held)
                .map_or(0, |(_, data)| yield_of(data, wanted))
        });
        for (resource, amount) in made {
            if amount > 0 {
                stockpile.replenish(resource, amount);
                let entry = forecast.entry(resource).or_default();
                entry.gained = entry.gained.saturating_add(amount);
                share.add(resource, i32::from(amount));
            }
        }
        shares.push(share);
    }
    for &resource in stockpile.keys() {
        forecast.entry(resource).or_default();
    }
    grid.close(&ledger);
    NationForecast {
        stocks: forecast,
        grid,
        shares,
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
    /// The resource it extracts, and the deposit of it on its tile.
    extracted: Option<(Resource, Option<DepositId>)>,
    switched_off: bool,
    halt: Option<HaltCause>,
}

/// What a building does of its turn.
enum Verdict {
    Works,
    /// Switched off by its owner.
    Off,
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
        if shortfall(stockpile, &self.maintenance).is_some() {
            return Verdict::Halts(HaltCause::Unpaid);
        }
        if !ledger.draw(self.power_demand) {
            return Verdict::Halts(HaltCause::Unpowered);
        }
        ledger.supply(self.power_supply);
        Verdict::Works
    }
}

fn shift_of(state: &World, id: BuildingId) -> Option<Shift> {
    let building = state.buildings().get(id)?;
    // still being built: nothing to pay, nothing to make
    if !building.is_operating() {
        return None;
    }
    let template = state.building_template(building.template())?;
    let level = template.level(building.level())?;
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
    let stored = |figures: &BTreeMap<Resource, ResourceQuantity>| {
        figures
            .iter()
            .filter(|(resource, _)| resource.is_stored())
            .map(|(&resource, &amount)| (resource, amount))
            .collect()
    };
    Some(Shift {
        maintenance: stored(&level.maintenance),
        production: stored(&level.production),
        power_supply: level.power_supply(),
        power_demand: level.power_demand(),
        extracted,
        switched_off: building.switched_off(),
        halt: building.halt(),
    })
}

/// The electricity a settlement asks for, by its level.
fn demand_of(world: &World, id: SettlementId) -> ResourceQuantity {
    world
        .settlements()
        .get(id)
        .map_or(0, |settlement| world.power_demand_of(settlement))
}

/// What a paid building makes: its production, the resource it extracts being what `draw` gets out
/// of the deposit under it - nothing, without one.
fn output(
    shift: &Shift,
    draw: impl FnOnce(DepositId, ResourceQuantity) -> ResourceQuantity,
) -> BuildingProduction {
    let mut made = shift.production.clone();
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
    ledger: &mut Ledger,
    events: &mut EventBuffer,
) {
    let Some(shift) = shift_of(world.world(), id) else {
        return;
    };
    let Some(payer) = world.world().nations().get(nation) else {
        return;
    };

    // a building that halts takes nothing and makes nothing - told the turn it stops, not every
    // turn it stays stopped
    let verdict = shift.judge(payer.resources(), ledger);
    let halt = match verdict {
        Verdict::Halts(cause) => Some(cause),
        Verdict::Works | Verdict::Off => None,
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

    let made = output(&shift, |deposit, wanted| {
        draw(world, nation, deposit, wanted, events)
    });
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
        let held = deposit.resources_mut();
        held.consume(resource, drawn);
        held.set_depletion(resource, wanted);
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
    }
}

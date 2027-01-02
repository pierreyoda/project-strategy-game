//! What is asked of the world, and why it can be refused.
//!
//! A command is the *only* way the world changes outside of the systems' own per-turn passes. It is
//! also the only thing an AI produces: `NationController::plan` returns commands, which go through
//! the validation and application below exactly like a player's do.
//!
//! That is deliberate. One path means one set of rules, an AI that cannot cheat by construction, a
//! turn that replays from `seed + command log`, and a headless test that drives the game the way a
//! player does.

use crate::{
    game::{
        events::{EventBuffer, GameEvent},
        state::{World, WorldMut},
    },
    hex_map::coordinates::CubeCoords,
    simulation::{
        buildings::{Building, BuildingTemplate, Seat},
        combat::{self, AttackRefusal},
        conquest,
        districts::{self, District},
        economy::{self, ConstructionCosts},
        experience::{self, Deed},
        ids::{
            BuildingId, EntityRef, NationId, SettlementId, SimulationID, UnitId, WithSimulationID,
        },
        incidents::running::{self, AnswerRefusal},
        market::{self, Lots, Market, TradeRefusal},
        movement::{self, StepRefusal, StoppedBy},
        nations::Nation,
        outposts,
        raiders::{
            self,
            raids::{self, Leave},
        },
        recruiting::{self, RaiseRefusal, ReplaceRefusal},
        research::{ResearchRefusal, Unlock},
        resources::{Resource, ResourceQuantity},
        roads::{
            self,
            planning::{GroundRefusal, RoadSurvey},
            works::RoadWorks,
        },
        settlements::{NameRefusal, Settlement, checked_name},
        storage,
        theatre::Truth,
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameCommand {
    /// Walk a unit along a path of adjacent tiles, each step costing what its road or its ground takes
    /// (see `simulation::movement`). Refused as a whole if any step is; a rival's fort or division on the
    /// way is no refusal, but the unit stops next to it.
    MoveUnit { unit: UnitId, path: Vec<CubeCoords> },
    /// Have a unit attack an enemy next to it, once a turn and at no cost in movement: it is settled at once,
    /// by the odds `combat::forecast` tells of.
    AttackUnit { unit: UnitId, target: UnitId },
    /// Found a settlement where the founding unit stands. The unit is spent. Without a `name`, it is named
    /// out of its nation's culture.
    FoundSettlement {
        founder: UnitId,
        name: Option<String>,
    },
    /// Order a building on a tile of the issuer's own land: level 1's cost is paid at once, and its
    /// turns pass before the building works. One that extracts nothing stands on a laid-out
    /// district and belongs to its settlement; an extractor stands on its deposit, and belongs to
    /// the district's settlement if there is one, to the nearest settlement if not. One that goes with an
    /// outpost stands next to it instead, on ground another outpost could stand on: see
    /// `outposts::host_for`.
    ConstructBuilding {
        template: SimulationID,
        tile: CubeCoords,
    },
    /// Order an outpost on an empty tile, on the issuer's land or on nobody's: in its sight and its
    /// supply, away from rivals' units and with no deposit under it. Level 1's cost is paid at once,
    /// with what the scenario's rules add for the outposts it has already; its turns then pass.
    BuildOutpost {
        template: SimulationID,
        tile: CubeCoords,
    },
    /// Order a building's next level: that level's cost at once, then its turns, during which the
    /// building keeps working at the level it has.
    UpgradeBuilding { building: BuildingId },
    /// Lay out a district for one of the issuer's settlements on a free tile of its land next to
    /// it: the scenario's terms are paid at once, and their turns pass before it can be built on.
    LayOutDistrict {
        settlement: SettlementId,
        tile: CubeCoords,
    },
    /// Lay a road all along a path of adjacent tiles, the one it starts from included: a settlement, a
    /// building or an outpost of the issuer's, or a road there is already. Over ground it explored that is
    /// neither a mountain, water nor a rival's land, and paid at once for the tiles without a road; its
    /// works then go from one tile to the next, each being of use as soon as it is laid.
    LayRoad { path: Vec<CubeCoords> },
    /// Pull down a building of the issuer's, standing or still going up: at once and for free, with
    /// nothing of what it cost coming back. The district under it stays, to build on again. An outpost
    /// lets go of the land it held, and cannot go while a building works with it or stands on land it alone
    /// opens.
    DemolishBuilding { building: BuildingId },
    /// Raise one of the issuer's settlements to its next level, once it has the people for it: the
    /// scenario's cost is paid at once, then its turns pass, the settlement staying as it is
    /// meanwhile.
    UpgradeSettlement { settlement: SettlementId },
    /// Raise a unit of `template` in one of the issuer's settlements, out of its people: they leave and its
    /// price is paid at once, then its turns pass. One at a time to a settlement.
    RaiseUnit {
        settlement: SettlementId,
        template: SimulationID,
    },
    /// Replace one of the companies a unit of the issuer's lost, once a turn and while it is in supply: for its
    /// share of what raising the unit takes, paid at once, its people leaving the nearest settlement that can
    /// spare them. It arrives suppressed.
    ReplaceCompany { unit: UnitId },
    /// Disband one of the issuer's units, at once: what its template says is left of its equipment comes back,
    /// for the companies it still has.
    DisbandUnit { unit: UnitId },
    /// Switch buildings of the issuer's on or off, at once and for free: one switched off neither
    /// costs, makes nor draws anything until it is switched on again, while its works go on. All of
    /// them or, if one cannot be, none.
    SwitchBuildings {
        buildings: Vec<BuildingId>,
        on: bool,
    },
    /// Buy and sell goods at the issuer's market, at once: so many lots of each, bought above zero and sold
    /// below, what the whole comes to being paid or earned in credits. All of it or, if it cannot be, none.
    Trade { lots: Lots },
    /// Research these technologies from now on, one after the other, and nothing else: each one's needs are
    /// known already or earlier in the queue. Those left out keep the points they were given.
    Research { queue: Vec<SimulationID> },
    /// Answer an event that waits for it, by its number and by the name of one of its options: what the option costs
    /// is paid, and what it does comes about, at once.
    AnswerEvent { event: u32, option: String },
    /// Have a lair of the issuer's raid the settlement or the outpost on a tile, `with` these raiders, by their
    /// templates: their strength is paid at once, they gather around it, and then set out. Raiders alone do.
    Raid {
        lair: BuildingId,
        target: CubeCoords,
        with: Vec<SimulationID>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandRejection {
    /// One nation is left: there is nothing more to order.
    GameOver,
    /// Sent by a nation that lost its last settlement.
    Fallen,
    /// Sent by raiders, who have no nation to run.
    NotForRaiders,
    /// Sent by a nation that is not the one being played.
    NotYourTurn {
        active: NationId,
    },
    UnknownEntity(EntityRef),
    UnknownDefinition(SimulationID),
    /// The entity exists, but belongs to someone else.
    NotYours(EntityRef),
    /// It is the issuer's, or the whole nation's when there is none to name, but whoever gave the order commands
    /// only part of it: see `Charge`.
    OutOfCharge(Option<EntityRef>),
    IllegalMove {
        reason: &'static str,
    },
    TileOccupied,
    /// The settlement cannot be called that.
    NameRefused(NameRefusal),
    InsufficientResources {
        resource: Resource,
        missing: ResourceQuantity,
    },
    /// Not the issuer's land, water, or a tile already built on.
    IllegalPlacement {
        reason: &'static str,
    },
    /// The template extracts a resource the tile holds no deposit of - or none with anything left.
    MissingDeposit {
        resource: Resource,
    },
    /// A building needs a settlement to belong to, and the issuer has none.
    NoSettlement,
    AtMaxLevel,
    /// The issuer has to know this technology first.
    Locked {
        technology: String,
    },
    /// Works are already under way on the building or the settlement: one level at a time.
    WorksUnderWay,
    /// The settlement's next level, or the unit it was asked to raise, takes more people than it has.
    TooFewPeople {
        missing: u32,
    },
    /// A building that extracts nothing stands on a laid-out district, and the tile has none.
    NoDistrict,
    /// The scenario's rules give the settlement no district: none defined, or none for it now.
    DistrictRefused(String),
    /// The scenario's rules give the nation no more outposts.
    OutpostRefused(String),
    /// The settlement cannot raise the unit, whatever its price.
    UnitRefused(&'static str),
    /// None of the unit's companies can be replaced, whatever the price.
    ReplacementRefused(ReplaceRefusal),
    /// The unit cannot attack, or not this one.
    AttackRefused(AttackRefusal),
    /// The raid cannot be, or the raider is on none.
    RaidRefused(&'static str),
    /// The market does not make the trade, whatever the issuer holds.
    TradeRefused(TradeRefusal),
    /// There is no following the queue.
    ResearchRefused(ResearchRefusal),
    /// The event cannot be answered so, whatever the issuer holds.
    AnswerRefused(AnswerRefusal),
    /// A building works with the outpost, or stands on the land it opened, and has to go first.
    DependedOn,
    /// Rejected by a rule that has not been written yet.
    NotImplemented(&'static str),
}

impl std::fmt::Display for CommandRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GameOver => write!(f, "the game is over"),
            Self::Fallen => write!(f, "its nation has fallen"),
            Self::NotForRaiders => write!(f, "raiders have no nation to run"),
            Self::NotYourTurn { active } => write!(f, "it is {active}'s turn"),
            Self::UnknownEntity(entity) => write!(f, "no such entity: {entity}"),
            Self::UnknownDefinition(id) => write!(f, "no such definition: {id}"),
            Self::NotYours(entity) => write!(f, "{entity} belongs to another nation"),
            Self::OutOfCharge(Some(entity)) => write!(f, "{entity} is in someone else's charge"),
            Self::OutOfCharge(None) => {
                write!(f, "only what runs the whole nation can order it")
            }
            Self::IllegalMove { reason } => write!(f, "illegal move: {reason}"),
            Self::TileOccupied => write!(f, "the tile is already occupied"),
            Self::NameRefused(refusal) => write!(f, "no name: {refusal}"),
            Self::InsufficientResources { resource, missing } => {
                write!(f, "{missing} more {} needed", resource.label())
            }
            Self::IllegalPlacement { reason } => write!(f, "cannot build here: {reason}"),
            Self::MissingDeposit { resource } => {
                write!(f, "it needs a {resource:?} deposit to stand on")
            }
            Self::NoSettlement => write!(f, "a building needs a settlement to belong to"),
            Self::AtMaxLevel => write!(f, "it is at its last level"),
            Self::Locked { technology } => write!(f, "{technology} has to be researched first"),
            Self::WorksUnderWay => write!(f, "works are already under way"),
            Self::TooFewPeople { missing } => write!(f, "{missing} more people needed"),
            Self::NoDistrict => write!(f, "it needs a district laid out on the tile"),
            Self::DistrictRefused(reason) => write!(f, "no district: {reason}"),
            Self::OutpostRefused(reason) => write!(f, "no outpost: {reason}"),
            Self::UnitRefused(reason) => write!(f, "no division: {reason}"),
            Self::ReplacementRefused(refusal) => {
                write!(f, "no replacement: {}", refusal.reason())
            }
            Self::AttackRefused(refusal) => write!(f, "no attack: {}", refusal.reason()),
            Self::RaidRefused(reason) => write!(f, "no raid: {reason}"),
            Self::TradeRefused(reason) => write!(f, "no trade: {reason}"),
            Self::ResearchRefused(refusal) => write!(f, "no research: {refusal}"),
            Self::AnswerRefused(refusal) => write!(f, "no answer: {refusal}"),
            Self::DependedOn => write!(f, "a building next to it depends on it"),
            Self::NotImplemented(what) => write!(f, "not implemented yet: {what}"),
        }
    }
}

/// Radius, in tiles, a new settlement claims around itself.
const SETTLEMENT_CLAIM_RADIUS: u32 = 1;

/// Validate and apply a command on behalf of `issuer`.
///
/// Validation happens entirely before the first mutation: a command either applies whole or changes
/// nothing, so a rejected command can never leave the world half-updated.
pub fn apply(
    command: &GameCommand,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let state = world.world();
    if state.outcome().is_some() {
        return Err(CommandRejection::GameOver);
    }
    if state.nations().get(issuer).is_some_and(Nation::has_fallen) {
        return Err(CommandRejection::Fallen);
    }
    if raiders::are_raiders(state, issuer) {
        if !raiders::can_order(command) {
            return Err(CommandRejection::NotForRaiders);
        }
    } else if matches!(command, GameCommand::Raid { .. }) {
        return Err(CommandRejection::RaidRefused("only raiders do"));
    }
    match command {
        GameCommand::MoveUnit { unit, path } => move_unit(*unit, path, issuer, world, events),
        GameCommand::AttackUnit { unit, target } => {
            attack_unit(*unit, *target, issuer, world, events)
        }
        GameCommand::FoundSettlement { founder, name } => {
            found_settlement(*founder, name.as_deref(), issuer, world, events)
        }
        GameCommand::ConstructBuilding { template, tile } => {
            construct_building(template, *tile, issuer, world, events)
        }
        GameCommand::BuildOutpost { template, tile } => {
            build_outpost(template, *tile, issuer, world, events)
        }
        GameCommand::UpgradeBuilding { building } => {
            upgrade_building(*building, issuer, world, events)
        }
        GameCommand::LayOutDistrict { settlement, tile } => {
            lay_out_district(*settlement, *tile, issuer, world, events)
        }
        GameCommand::LayRoad { path } => lay_road(path, issuer, world, events),
        GameCommand::DemolishBuilding { building } => {
            demolish_building(*building, issuer, world, events)
        }
        GameCommand::UpgradeSettlement { settlement } => {
            upgrade_settlement(*settlement, issuer, world, events)
        }
        GameCommand::RaiseUnit {
            settlement,
            template,
        } => raise_unit(*settlement, template, issuer, world, events),
        GameCommand::ReplaceCompany { unit } => replace_company(*unit, issuer, world, events),
        GameCommand::DisbandUnit { unit } => disband_unit(*unit, issuer, world, events),
        GameCommand::SwitchBuildings { buildings, on } => {
            switch_buildings(buildings, *on, issuer, world)
        }
        GameCommand::Trade { lots } => trade(lots, issuer, world, events),
        GameCommand::Research { queue } => research(queue, issuer, world),
        GameCommand::AnswerEvent { event, option } => {
            answer_event(*event, option, issuer, world, events)
        }
        GameCommand::Raid { lair, target, with } => {
            raids::order(world, issuer, *lair, *target, with, events)
                .map_err(CommandRejection::RaidRefused)
        }
    }
}

fn move_unit(
    unit: UnitId,
    path: &[CubeCoords],
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    if path.is_empty() {
        return Err(CommandRejection::IllegalMove {
            reason: "empty path",
        });
    }

    let state = world.world();
    let moved = state
        .units()
        .get(unit)
        .ok_or(CommandRejection::UnknownEntity(EntityRef::Unit(unit)))?;
    if moved.owner() != issuer {
        return Err(CommandRejection::NotYours(EntityRef::Unit(unit)));
    }
    let origin = moved.position();
    // every step is judged by the rules the reachability preview runs, so the two agree. What stops it on the
    // way is no refusal, which would tell of an enemy before the unit is anywhere near it
    let walk =
        movement::walk(&Truth(state), unit, moved, path).map_err(|refusal| match refusal {
            StepRefusal::Occupied => CommandRejection::TileOccupied,
            refusal => CommandRejection::IllegalMove {
                reason: refusal.reason(),
            },
        })?;
    // by where it was to go, for the same reason: stopped further than it may be, it comes back
    let end = path.last().copied().unwrap_or(walk.to);
    if let Some(reason) = raids::keeps_from(state, moved, end) {
        return Err(CommandRejection::RaidRefused(reason));
    }
    let [from, to] = [origin, walk.to].map(|at| state.tile_index(at).unwrap_or_default());

    // the tile left behind and the one arrived on both have to be redrawn
    world.mark_tile(origin);
    world.mark_tile(walk.to);
    let moved = world
        .unit_mut(unit)
        .ok_or(CommandRejection::UnknownEntity(EntityRef::Unit(unit)))?;
    moved.set_position(walk.to);
    moved.spend_movement(walk.spent);

    events.push(GameEvent::UnitMoved { unit, from, to });
    for find in experience::finds_of(world.world(), unit) {
        experience::learn(world, unit, &Deed::Found(find), events);
    }
    if let Some(stopped) = walk.stopped {
        let who = match stopped {
            StoppedBy::Fort => "A rival's fort",
            StoppedBy::Settlement => "A rival's settlement",
            StoppedBy::Unit => "A rival's division",
        };
        events.push(GameEvent::Log {
            nation: Some(issuer),
            message: format!("{who} stops the unit on its way."),
        });
    }
    conquest::take_ground(world, unit, events);
    Ok(())
}

fn attack_unit(
    unit: UnitId,
    target: UnitId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let units = world.world().units();
    let entity = EntityRef::Unit(unit);
    let attacker = units
        .get(unit)
        .ok_or(CommandRejection::UnknownEntity(entity))?;
    if attacker.owner() != issuer {
        return Err(CommandRejection::NotYours(entity));
    }
    if units.get(target).is_none() {
        return Err(CommandRejection::UnknownEntity(EntityRef::Unit(target)));
    }
    if raids::leave_of(world.world(), attacker) == Leave::Back {
        return Err(CommandRejection::RaidRefused("it is on its way back"));
    }
    combat::attack(world, unit, target, events).map_err(CommandRejection::AttackRefused)
}

fn found_settlement(
    founder: UnitId,
    name: Option<&str>,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let (position, name) = {
        let state = world.world();
        let unit = state
            .units()
            .get(founder)
            .ok_or(CommandRejection::UnknownEntity(EntityRef::Unit(founder)))?;
        if unit.owner() != issuer {
            return Err(CommandRejection::NotYours(EntityRef::Unit(founder)));
        }
        let position = unit.position();
        let tile = state.tile(position).ok_or(CommandRejection::IllegalMove {
            reason: "off the map",
        })?;
        if tile.artificial().settlement().is_some() {
            return Err(CommandRejection::TileOccupied);
        }
        if !tile.artificial().buildings().is_empty() {
            return Err(CommandRejection::IllegalPlacement {
                reason: "the tile is already built on",
            });
        }
        let name = name_to_found(state, issuer, position, name);
        (position, name.map_err(CommandRejection::NameRefused)?)
    };

    let tile_index = world.world().tile_index(position).unwrap_or_default();
    let settlement = world.insert_settlement(Settlement::found(name.clone(), issuer, position));
    let founders = world.world().people_rules().founders;
    if founders > 0 {
        world.set_population(settlement, founders);
    }
    // the founding unit is spent
    world.remove_unit(founder);

    // claim the ring around the new settlement: what an outpost held of it is the settlement's now
    let claimed: Vec<CubeCoords> = world
        .world()
        .tiles_within(position, SETTLEMENT_CLAIM_RADIUS)
        .into_iter()
        .filter_map(|index| world.world().tile_coords(index))
        .collect();
    for coords in claimed {
        if let Some(tile) = world.tile_mut(coords)
            && tile
                .artificial()
                .owner()
                .is_none_or(|owner| owner == issuer)
        {
            tile.artificial_mut().set_owner(Some(issuer));
            tile.artificial_mut().set_held_by(None);
        }
    }
    roads::pave_streets(world);

    events.push(GameEvent::SettlementFounded {
        settlement,
        nation: issuer,
        tile: tile_index,
    });
    events.push(GameEvent::Log {
        nation: Some(issuer),
        message: match world.world().mayor_of(settlement) {
            Some(mayor) => format!(
                "{name} was founded, with {} as mayor.",
                mayor.id_card().name()
            ),
            None => format!("{name} was founded."),
        },
    });
    Ok(())
}

/// What a settlement about to be founded is called: as it was `asked`, or out of its nation's culture.
fn name_to_found(
    world: &World,
    nation: NationId,
    position: CubeCoords,
    asked: Option<&str>,
) -> Result<String, NameRefusal> {
    let Some(asked) = asked else {
        let named = world.name_for_settlement(nation, position, &[]);
        return named.ok_or(NameRefusal::NoneToGive);
    };
    let name = checked_name(asked)?;
    // among its own only: that a rival has one of the name is not for an order to tell
    let mut settlements = world.settlements().iter();
    if settlements.any(|(_, other)| other.owner() == nation && other.name() == name) {
        return Err(NameRefusal::Taken);
    }
    Ok(name.to_string())
}

fn construct_building(
    template: &SimulationID,
    tile: CubeCoords,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let ordered = {
        let state = world.world();
        let definition = state
            .building_template(template)
            .ok_or_else(|| CommandRejection::UnknownDefinition(template.clone()))?;
        if definition.is_outpost() {
            return Err(CommandRejection::IllegalPlacement {
                reason: "an outpost belongs to no settlement",
            });
        }
        unlocked(state, issuer, building_level(template, 1))?;
        if let Some(beside) = definition.stands_beside() {
            let ordered = construct_beside(definition, beside, tile, issuer, state)?;
            return Ok(place(template, ordered, issuer, world, events));
        }
        let off_map = CommandRejection::IllegalPlacement {
            reason: "the tile is off the map",
        };
        let position = state.shape().wrap(tile).ok_or(off_map.clone())?;
        let ground = state.tile(position).ok_or(off_map)?;
        if ground.artificial().owner() != Some(issuer) {
            return Err(CommandRejection::IllegalPlacement {
                reason: "the tile is not the nation's land",
            });
        }
        if ground.natural().terrain().is_water() {
            return Err(CommandRejection::IllegalPlacement {
                reason: "a building cannot stand on water",
            });
        }
        // one building per tile: the client's single building slot
        if !ground.artificial().buildings().is_empty() {
            return Err(CommandRejection::IllegalPlacement {
                reason: "the tile is already built on",
            });
        }
        let district = ground.artificial().district();
        if district.is_some_and(|district| !district.is_laid_out()) {
            return Err(CommandRejection::IllegalPlacement {
                reason: "a district is still being laid out on the tile",
            });
        }
        if definition.deposit().is_none() && district.is_none() {
            return Err(CommandRejection::NoDistrict);
        }
        // judged against the truth, like every order: an extractor on ground the nation never
        // looked at is refused on what is there, not on what it knows
        if let Some(resource) = definition.deposit() {
            let holds = ground
                .natural()
                .deposits()
                .iter()
                .filter_map(|&deposit| state.deposits().get(deposit))
                .any(|deposit| deposit.resource() == Some(resource) && deposit.amount() > 0);
            if !holds {
                return Err(CommandRejection::MissingDeposit { resource });
            }
        }
        let settlement = state
            .settlement_building_on(issuer, position)
            .ok_or(CommandRejection::NoSettlement)?;
        let seat = state.settlements().get(settlement);
        if seat.is_none_or(|seat| seat.owner() != issuer) {
            return Err(CommandRejection::NotYours(EntityRef::Settlement(
                settlement,
            )));
        }
        // as that settlement has it, whose building it will be
        let level = state
            .building_figures(definition, 1, issuer, Some(settlement))
            .ok_or_else(|| CommandRejection::UnknownDefinition(template.clone()))?;
        affordable(state, issuer, &level.cost)?;
        Ordered {
            position,
            seat: Seat::Settlement(settlement),
            cost: level.cost,
            turns: level.turns,
        }
    };
    place(template, ordered, issuer, world, events);
    Ok(())
}

/// A building there is nothing against, still to be paid for.
struct Ordered {
    position: CubeCoords,
    seat: Seat,
    cost: ConstructionCosts,
    turns: u16,
}

/// Pay for a building and start its construction.
fn place(
    template: &SimulationID,
    ordered: Ordered,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) {
    pay(world, issuer, &ordered.cost);
    let building = world.insert_building(Building::order(
        template.clone(),
        issuer,
        ordered.seat,
        ordered.position,
        ordered.turns,
    ));
    let settlement = match ordered.seat {
        Seat::Settlement(settlement) => Some(settlement),
        Seat::Alone | Seat::Beside(_) => {
            outposts::settle_in(world, building);
            None
        }
    };
    events.push(GameEvent::ConstructionStarted {
        nation: issuer,
        building,
        settlement,
    });
}

/// A building of `definition` next to one of the issuer's outposts `beside`.
fn construct_beside(
    definition: &BuildingTemplate,
    beside: &SimulationID,
    tile: CubeCoords,
    issuer: NationId,
    state: &World,
) -> Result<Ordered, CommandRejection> {
    let host = outposts::host_for(state, issuer, definition, beside, tile)
        .map_err(|reason| CommandRejection::IllegalPlacement { reason })?;
    let level = state
        .building_figures(definition, 1, issuer, None)
        .ok_or_else(|| CommandRejection::UnknownDefinition(definition.id().clone()))?;
    affordable(state, issuer, &level.cost)?;
    Ok(Ordered {
        position: state.shape().wrap(tile).unwrap_or(tile),
        seat: Seat::Beside(host),
        cost: level.cost,
        turns: level.turns,
    })
}

fn build_outpost(
    template: &SimulationID,
    tile: CubeCoords,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let ordered = {
        let state = world.world();
        let definition = state
            .building_template(template)
            .ok_or_else(|| CommandRejection::UnknownDefinition(template.clone()))?;
        if state
            .raider_rules()
            .is_some_and(|rules| rules.is_lair(template))
        {
            return Err(CommandRejection::IllegalPlacement {
                reason: "raiders alone live there",
            });
        }
        if !definition.is_outpost() {
            return Err(CommandRejection::IllegalPlacement {
                reason: "only an outpost stands away from a settlement",
            });
        }
        unlocked(state, issuer, building_level(template, 1))?;
        if let Some(reason) = outposts::site_refusal(state, issuer, tile) {
            return Err(CommandRejection::IllegalPlacement { reason });
        }
        let position = state
            .shape()
            .wrap(tile)
            .ok_or(CommandRejection::IllegalPlacement {
                reason: "the tile is off the map",
            })?;
        let level = state
            .building_figures(definition, 1, issuer, None)
            .ok_or_else(|| CommandRejection::UnknownDefinition(template.clone()))?;
        let mut cost = level.cost;
        let surcharge = state
            .outpost_surcharge(issuer)
            .map_err(CommandRejection::OutpostRefused)?;
        for (resource, amount) in surcharge {
            let price = cost.entry(resource).or_default();
            *price = price.saturating_add(amount);
        }
        affordable(state, issuer, &cost)?;
        Ordered {
            position,
            seat: Seat::Alone,
            cost,
            turns: level.turns,
        }
    };
    place(template, ordered, issuer, world, events);
    Ok(())
}

fn upgrade_building(
    building: BuildingId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let (level, cost, turns) = {
        let state = world.world();
        let target = state
            .buildings()
            .get(building)
            .ok_or(CommandRejection::UnknownEntity(EntityRef::Building(
                building,
            )))?;
        if target.owner() != issuer {
            return Err(CommandRejection::NotYours(EntityRef::Building(building)));
        }
        // a building still under its construction has works too: it is raised once it stands
        if target.works().is_some() {
            return Err(CommandRejection::WorksUnderWay);
        }
        let definition = state
            .building_template(target.template())
            .ok_or_else(|| CommandRejection::UnknownDefinition(target.template().clone()))?;
        let level = target
            .level()
            .checked_add(1)
            .ok_or(CommandRejection::AtMaxLevel)?;
        let next = state
            .building_figures(definition, level, issuer, target.settlement())
            .ok_or(CommandRejection::AtMaxLevel)?;
        unlocked(state, issuer, building_level(target.template(), level))?;
        affordable(state, issuer, &next.cost)?;
        (level, next.cost, next.turns)
    };

    pay(world, issuer, &cost);
    if let Some(target) = world.building_mut(building) {
        target.start_upgrade(turns);
    }

    events.push(GameEvent::UpgradeStarted {
        nation: issuer,
        building,
        level,
    });
    Ok(())
}

fn demolish_building(
    building: BuildingId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let entity = EntityRef::Building(building);
    let state = world.world();
    let target = state
        .buildings()
        .get(building)
        .ok_or(CommandRejection::UnknownEntity(entity))?;
    if target.owner() != issuer {
        return Err(CommandRejection::NotYours(entity));
    }
    if target.is_outpost() && outposts::is_depended_on(state, building, target) {
        return Err(CommandRejection::DependedOn);
    }
    let lost = world
        .remove_building(building)
        .map(|gone| storage::spill(world, &gone));
    events.push(GameEvent::BuildingDemolished {
        nation: issuer,
        building,
    });
    for (resource, amount) in lost.unwrap_or_default() {
        let what = resource.label();
        events.push(GameEvent::Log {
            nation: Some(issuer),
            message: format!("{amount} {what} lost with it, for want of room."),
        });
    }
    Ok(())
}

fn lay_out_district(
    settlement: SettlementId,
    tile: CubeCoords,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let (position, terms, name) = {
        let state = world.world();
        let seat = state
            .settlements()
            .get(settlement)
            .ok_or(CommandRejection::UnknownEntity(EntityRef::Settlement(
                settlement,
            )))?;
        if seat.owner() != issuer {
            return Err(CommandRejection::NotYours(EntityRef::Settlement(
                settlement,
            )));
        }
        if let Some(reason) = districts::site_refusal(state, settlement, tile) {
            return Err(CommandRejection::IllegalPlacement { reason });
        }
        let position = state
            .shape()
            .wrap(tile)
            .ok_or(CommandRejection::IllegalPlacement {
                reason: "the tile is off the map",
            })?;
        let terms = state
            .district_terms(settlement)
            .map_err(CommandRejection::DistrictRefused)?;
        affordable(state, issuer, &terms.cost)?;
        (position, terms, seat.name().to_string())
    };

    pay(world, issuer, &terms.cost);
    if let Some(ground) = world.tile_mut(position) {
        let ground = ground.artificial_mut();
        ground.set_district(Some(District::order(settlement, terms.turns)));
        // the settlement's land from now on, whether it was nobody's or an outpost held it
        ground.set_owner(Some(issuer));
        ground.set_held_by(None);
    }

    events.push(GameEvent::Log {
        nation: Some(issuer),
        message: format!("{name} lays out a district."),
    });
    Ok(())
}

fn lay_road(
    path: &[CubeCoords],
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let refused = |reason: &'static str| CommandRejection::IllegalPlacement { reason };
    let state = world.world();
    let survey =
        RoadSurvey::of(state, issuer).ok_or_else(|| refused("the scenario has no roads"))?;
    let tiles = path
        .iter()
        .map(|&step| state.tile_index(step))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| refused(GroundRefusal::OffMap.reason()))?;
    // the very plan its player was shown the figures of
    let plan = survey
        .plan(&tiles)
        .map_err(|refusal| refused(refusal.reason()))?;
    affordable(state, issuer, &plan.cost)?;
    let path = path
        .iter()
        .filter_map(|&step| state.shape().wrap(step))
        .collect();

    pay(world, issuer, &plan.cost);
    if let Some(nation) = world.nation_mut(issuer) {
        nation.add_road_works(RoadWorks::order(path, plan.turns));
    }
    events.push(GameEvent::Log {
        nation: Some(issuer),
        message: "A road is begun.".to_string(),
    });
    Ok(())
}

fn upgrade_settlement(
    settlement: SettlementId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let (stage, cost, turns) = {
        let state = world.world();
        let seat = state
            .settlements()
            .get(settlement)
            .ok_or(CommandRejection::UnknownEntity(EntityRef::Settlement(
                settlement,
            )))?;
        if seat.owner() != issuer {
            return Err(CommandRejection::NotYours(EntityRef::Settlement(
                settlement,
            )));
        }
        if seat.works().is_some() {
            return Err(CommandRejection::WorksUnderWay);
        }
        let (stage, next) = state
            .next_settlement_level(settlement)
            .ok_or(CommandRejection::AtMaxLevel)?;
        let people = state.population_of(seat);
        if people < next.people {
            return Err(CommandRejection::TooFewPeople {
                missing: next.people - people,
            });
        }
        affordable(state, issuer, &next.cost)?;
        (stage, next.cost, next.turns)
    };

    pay(world, issuer, &cost);
    if let Some(seat) = world.settlement_mut(settlement) {
        seat.start_upgrade(turns);
    }

    events.push(GameEvent::SettlementUpgradeStarted {
        nation: issuer,
        settlement,
        stage,
    });
    Ok(())
}

fn raise_unit(
    settlement: SettlementId,
    template: &SimulationID,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let (terms, people) = {
        let state = world.world();
        let entity = EntityRef::Settlement(settlement);
        let seat = state
            .settlements()
            .get(settlement)
            .ok_or(CommandRejection::UnknownEntity(entity))?;
        if seat.owner() != issuer {
            return Err(CommandRejection::NotYours(entity));
        }
        let definition = state
            .unit_template(template)
            .ok_or_else(|| CommandRejection::UnknownDefinition(template.clone()))?;
        let template = template.clone();
        unlocked(state, issuer, Unlock::Unit { template })?;
        let terms = recruiting::terms_of(state, settlement, definition)?.clone();
        affordable(state, issuer, &terms.cost)?;
        (terms, state.population_of(seat))
    };

    pay(world, issuer, &terms.cost);
    world.set_population(settlement, people.saturating_sub(terms.people));
    if let Some(seat) = world.settlement_mut(settlement) {
        seat.start_raising(template.clone(), terms.turns);
    }
    events.push(GameEvent::RaisingStarted {
        nation: issuer,
        settlement,
    });
    Ok(())
}

impl From<RaiseRefusal> for CommandRejection {
    fn from(refusal: RaiseRefusal) -> Self {
        match refusal {
            RaiseRefusal::NeverRaised => Self::UnitRefused("nobody raises any of these"),
            RaiseRefusal::LevelTooLow => {
                Self::UnitRefused("the settlement is too small to raise any")
            }
            RaiseRefusal::RaisingAlready => {
                Self::UnitRefused("the settlement is raising one already")
            }
            RaiseRefusal::TooFewPeople { missing } => Self::TooFewPeople { missing },
        }
    }
}

fn replace_company(
    unit: UnitId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let state = world.world();
    let entity = EntityRef::Unit(unit);
    let short = state
        .units()
        .get(unit)
        .ok_or(CommandRejection::UnknownEntity(entity))?;
    if short.owner() != issuer {
        return Err(CommandRejection::NotYours(entity));
    }
    let terms = recruiting::replacement_for(state, short)?;
    affordable(state, issuer, &terms.cost)?;
    let settlement = terms.from;
    let people = state
        .settlements()
        .get(settlement)
        .map_or(0, |seat| state.population_of(seat));

    pay(world, issuer, &terms.cost);
    world.set_population(settlement, people.saturating_sub(terms.people));
    experience::dilute(world, unit, events);
    if let Some(short) = world.unit_mut(unit) {
        short.replace_company();
    }
    events.push(GameEvent::CompanyReplaced {
        nation: issuer,
        unit,
        settlement,
    });
    Ok(())
}

impl From<ReplaceRefusal> for CommandRejection {
    fn from(refusal: ReplaceRefusal) -> Self {
        match refusal {
            ReplaceRefusal::TooFewPeople { missing } => Self::TooFewPeople { missing },
            refusal => Self::ReplacementRefused(refusal),
        }
    }
}

fn disband_unit(
    unit: UnitId,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let entity = EntityRef::Unit(unit);
    let disbanded = world
        .world()
        .units()
        .get(unit)
        .ok_or(CommandRejection::UnknownEntity(entity))?;
    if disbanded.owner() != issuer {
        return Err(CommandRejection::NotYours(entity));
    }
    let kept = recruiting::disband(world, unit);
    events.push(GameEvent::UnitDisbanded {
        nation: issuer,
        unit,
    });
    if !kept.is_empty() {
        let kept: Vec<String> = kept
            .iter()
            .map(|(resource, amount)| format!("{amount} {}", resource.label()))
            .collect();
        events.push(GameEvent::Log {
            nation: Some(issuer),
            message: format!("Back in stock: {}.", kept.join(", ")),
        });
    }
    Ok(())
}

fn switch_buildings(
    buildings: &[BuildingId],
    on: bool,
    issuer: NationId,
    world: &mut WorldMut<'_>,
) -> Result<(), CommandRejection> {
    for &id in buildings {
        let entity = EntityRef::Building(id);
        let building = world
            .world()
            .buildings()
            .get(id)
            .ok_or(CommandRejection::UnknownEntity(entity))?;
        if building.owner() != issuer {
            return Err(CommandRejection::NotYours(entity));
        }
    }
    for &id in buildings {
        if let Some(building) = world.building_mut(id) {
            building.switch(on);
        }
    }
    Ok(())
}

fn trade(
    lots: &Lots,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let market = Market::of(world.world(), issuer).ok_or(TradeRefusal::NoMarket)?;
    let quote = market.offer(lots)?;
    market::trade(world, issuer, &quote);
    events.push(GameEvent::Log {
        nation: Some(issuer),
        message: quote.told(),
    });
    Ok(())
}

fn research(
    queue: &[SimulationID],
    issuer: NationId,
    world: &mut WorldMut<'_>,
) -> Result<(), CommandRejection> {
    let unknown = CommandRejection::UnknownEntity(EntityRef::Nation(issuer));
    let state = world.world();
    let learner = state.nations().get(issuer).ok_or(unknown.clone())?;
    let refusal = state.technologies().refusal(learner.research(), queue);
    if let Some(refusal) = refusal {
        return Err(CommandRejection::ResearchRefused(refusal));
    }
    let learner = world.nation_mut(issuer).ok_or(unknown)?;
    learner.research_mut().follow(queue.to_vec());
    Ok(())
}

fn answer_event(
    number: u32,
    option: &str,
    issuer: NationId,
    world: &mut WorldMut<'_>,
    events: &mut EventBuffer,
) -> Result<(), CommandRejection> {
    let state = world.world();
    let choice = running::open_choice(state, issuer, number, option);
    let choice = choice.map_err(CommandRejection::AnswerRefused)?.clone();
    affordable(state, issuer, &choice.cost)?;
    pay(world, issuer, &choice.cost);
    running::answer(world, issuer, number, &choice, events);
    Ok(())
}

impl From<TradeRefusal> for CommandRejection {
    fn from(refusal: TradeRefusal) -> Self {
        match refusal {
            TradeRefusal::Short { resource, missing } => {
                Self::InsufficientResources { resource, missing }
            }
            refusal => Self::TradeRefused(refusal),
        }
    }
}

fn building_level(template: &SimulationID, level: u8) -> Unlock {
    let template = template.clone();
    Unlock::Building { template, level }
}

/// Refuse what the issuer has yet to learn how to have.
fn unlocked(state: &World, issuer: NationId, wanted: Unlock) -> Result<(), CommandRejection> {
    match state.locked_behind(issuer, &wanted) {
        Some(technology) => Err(CommandRejection::Locked {
            technology: technology.name.clone(),
        }),
        None => Ok(()),
    }
}

/// Refuse a bill the issuer cannot pay in full: it is checked before a single resource is spent.
fn affordable(
    state: &World,
    issuer: NationId,
    cost: &ConstructionCosts,
) -> Result<(), CommandRejection> {
    let nation = state
        .nations()
        .get(issuer)
        .ok_or(CommandRejection::UnknownEntity(EntityRef::Nation(issuer)))?;
    match economy::shortfall(nation.resources(), cost) {
        Some((resource, missing)) => {
            Err(CommandRejection::InsufficientResources { resource, missing })
        }
        None => Ok(()),
    }
}

/// Pay a bill `affordable` accepted.
fn pay(world: &mut WorldMut<'_>, issuer: NationId, cost: &ConstructionCosts) {
    if let Some(nation) = world.nation_mut(issuer) {
        economy::take(nation.resources_mut(), cost);
    }
}

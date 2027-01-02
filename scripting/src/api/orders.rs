//! A script's orders: the only thing it can do to the world.
//!
//! Nothing is validated here. The orders are applied, in the order they were given, through
//! `commands::apply` - like a player's - and one that breaks a rule comes back as a
//! `CommandRejected` event, the bug report it is.

use std::{cell::RefCell, rc::Rc};

use rhai::{Array, Dynamic, Engine, INT, ImmutableString, Map, NativeCallContext};

use asterra_core::{
    game::commands::GameCommand,
    hex_map::coordinates::CubeCoords,
    simulation::{
        ids::{BuildingId, SettlementId, SimulationID, UnitId},
        memory::Memory,
    },
};

use super::{ScriptResult, common::lots_from, coords, entity_id, memory::plain_from};

/// The orders given during one `plan`.
///
/// A shared handle, so that the host still holds what was ordered when the script stops on an
/// error halfway through: those orders go through all the same.
#[derive(Clone, Debug, Default)]
pub struct Orders(Rc<RefCell<Given>>);

/// What a script asked for in one `plan`.
#[derive(Debug, Default)]
pub struct Given {
    /// Everything it ordered, in order.
    pub commands: Vec<GameCommand>,
    /// Whether it is to plan again once those are carried out.
    pub look_again: bool,
    /// What it remembers from now on: what it did already, but for what it changed.
    pub memory: Memory,
}

impl Orders {
    /// For a script that remembers this much already.
    pub fn new(memory: Memory) -> Self {
        Self(Rc::new(RefCell::new(Given {
            memory,
            ..Given::default()
        })))
    }

    /// Everything asked for so far. Empties the handle.
    pub fn take(&self) -> Given {
        self.0.take()
    }

    fn push(&self, command: GameCommand) {
        self.0.borrow_mut().commands.push(command);
    }
}

fn path_from(path: &Array) -> ScriptResult<Vec<CubeCoords>> {
    path.iter()
        .map(|step| {
            step.read_lock::<Map>()
                .ok_or_else(|| format!("a path is made of coordinates, got {step}").into())
                .and_then(|step| coords::from_map(&step))
        })
        .collect()
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Orders>("Orders")
        // how many were given so far: a view is taken once, so what they change does not show in it
        .register_get("count", |orders: &mut Orders| {
            orders.0.borrow().commands.len() as INT
        })
        .register_fn(
            "builds_on",
            // whether one given so far already puts something up on a tile
            |orders: &mut Orders, tile: Map| -> ScriptResult<bool> {
                let wanted = coords::from_map(&tile)?;
                let given = orders.0.borrow();
                Ok(given.commands.iter().any(|command| match command {
                    GameCommand::BuildOutpost { tile, .. }
                    | GameCommand::ConstructBuilding { tile, .. } => *tile == wanted,
                    _ => false,
                }))
            },
        )
        .register_fn(
            "look_again",
            // have `plan` called again this turn once these orders are carried out, with a view of what came
            // of them: to see what a scout found, or how an attack went, before ordering the next. Without
            // any order there is nothing new to see, and the turn goes on; so it does after an error
            |orders: &mut Orders| orders.0.borrow_mut().look_again = true,
        )
        .register_fn(
            "remember",
            // plain data, read back as `view.memory.goal` from the next `plan` on; `()` to forget it
            |context: NativeCallContext,
             orders: &mut Orders,
             name: ImmutableString,
             value: Dynamic|
             -> ScriptResult<()> {
                let value = plain_from(&value, context.engine())?;
                let memory = &mut orders.0.borrow_mut().memory;
                Ok(memory.keep(name.to_string(), value)?)
            },
        )
        .register_fn(
            "move_unit",
            |orders: &mut Orders, unit: INT, path: Array| -> ScriptResult<()> {
                let path = path_from(&path)?;
                orders.push(GameCommand::MoveUnit {
                    unit: entity_id::<UnitId>(unit, "unit")?,
                    path,
                });
                Ok(())
            },
        )
        .register_fn(
            "attack",
            // an enemy next to it, once a turn: settled at once, on the odds `view.forecast` gives
            |orders: &mut Orders, unit: INT, target: INT| -> ScriptResult<()> {
                orders.push(GameCommand::AttackUnit {
                    unit: entity_id::<UnitId>(unit, "unit")?,
                    target: entity_id::<UnitId>(target, "unit")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "raid",
            // have a lair of raiders' send these, by their templates, against one of `view.marks`: they gather first
            |orders: &mut Orders, lair: INT, target: Map, with: Array| -> ScriptResult<()> {
                let with = with
                    .iter()
                    .map(|raider| {
                        let id = raider.clone().into_string();
                        let id = id.map_err(|_| {
                            format!("a raider is told by its template's ID, got {raider}")
                        })?;
                        Ok(SimulationID::new_abstract_id(&id))
                    })
                    .collect::<ScriptResult<_>>()?;
                orders.push(GameCommand::Raid {
                    lair: entity_id::<BuildingId>(lair, "building")?,
                    target: coords::from_map(&target)?,
                    with,
                });
                Ok(())
            },
        )
        .register_fn(
            "lay_road",
            // all along a path, the tile it starts from included: the `path` of `view.road_to`
            |orders: &mut Orders, path: Array| -> ScriptResult<()> {
                let path = path_from(&path)?;
                orders.push(GameCommand::LayRoad { path });
                Ok(())
            },
        )
        .register_fn(
            "found_settlement",
            |orders: &mut Orders, founder: INT, name: ImmutableString| -> ScriptResult<()> {
                orders.push(GameCommand::FoundSettlement {
                    founder: entity_id::<UnitId>(founder, "unit")?,
                    name: Some(name.to_string()),
                });
                Ok(())
            },
        )
        .register_fn(
            "found_settlement",
            // named out of the nation's culture
            |orders: &mut Orders, founder: INT| -> ScriptResult<()> {
                orders.push(GameCommand::FoundSettlement {
                    founder: entity_id::<UnitId>(founder, "unit")?,
                    name: None,
                });
                Ok(())
            },
        )
        .register_fn(
            "construct_building",
            // on a tile of the nation's own land: it belongs to the nearest settlement. Or, for one that
            // goes with an outpost, on one of its `outbuilding_sites`
            |orders: &mut Orders, template: ImmutableString, tile: Map| -> ScriptResult<()> {
                orders.push(GameCommand::ConstructBuilding {
                    template: SimulationID::new_abstract_id(&template),
                    tile: coords::from_map(&tile)?,
                });
                Ok(())
            },
        )
        .register_fn(
            "build_outpost",
            // on one of the nation's `outpost_sites`
            |orders: &mut Orders, template: ImmutableString, tile: Map| -> ScriptResult<()> {
                orders.push(GameCommand::BuildOutpost {
                    template: SimulationID::new_abstract_id(&template),
                    tile: coords::from_map(&tile)?,
                });
                Ok(())
            },
        )
        .register_fn(
            "upgrade_building",
            |orders: &mut Orders, building: INT| -> ScriptResult<()> {
                orders.push(GameCommand::UpgradeBuilding {
                    building: entity_id::<BuildingId>(building, "building")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "demolish_building",
            // for free, and for nothing: its district stays, free for another
            |orders: &mut Orders, building: INT| -> ScriptResult<()> {
                orders.push(GameCommand::DemolishBuilding {
                    building: entity_id::<BuildingId>(building, "building")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "upgrade_settlement",
            // to its `next_level`, once enough people live there
            |orders: &mut Orders, settlement: INT| -> ScriptResult<()> {
                orders.push(GameCommand::UpgradeSettlement {
                    settlement: entity_id::<SettlementId>(settlement, "settlement")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "raise_unit",
            // out of the settlement's `recruits`, for what its template is `raised` for
            |orders: &mut Orders, settlement: INT, template: ImmutableString| -> ScriptResult<()> {
                orders.push(GameCommand::RaiseUnit {
                    settlement: entity_id::<SettlementId>(settlement, "settlement")?,
                    template: SimulationID::new_abstract_id(&template),
                });
                Ok(())
            },
        )
        .register_fn(
            "disband_unit",
            // at once, for what its template gives back
            |orders: &mut Orders, unit: INT| -> ScriptResult<()> {
                orders.push(GameCommand::DisbandUnit {
                    unit: entity_id::<UnitId>(unit, "unit")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "replace_company",
            // one of those it lost, once a turn, for the unit's `replacement`
            |orders: &mut Orders, unit: INT| -> ScriptResult<()> {
                orders.push(GameCommand::ReplaceCompany {
                    unit: entity_id::<UnitId>(unit, "unit")?,
                });
                Ok(())
            },
        )
        .register_fn(
            "lay_out_district",
            // on a free tile of the nation's land next to the settlement
            |orders: &mut Orders, settlement: INT, tile: Map| -> ScriptResult<()> {
                orders.push(GameCommand::LayOutDistrict {
                    settlement: entity_id::<SettlementId>(settlement, "settlement")?,
                    tile: coords::from_map(&tile)?,
                });
                Ok(())
            },
        )
        .register_fn(
            "switch_buildings",
            // all of them on, or all of them off
            |orders: &mut Orders, buildings: Array, on: bool| -> ScriptResult<()> {
                let buildings = buildings
                    .iter()
                    .map(|building| {
                        let id = building
                            .as_int()
                            .map_err(|_| format!("a building is told by its ID, got {building}"))?;
                        entity_id::<BuildingId>(id, "building")
                    })
                    .collect::<ScriptResult<Vec<_>>>()?;
                orders.push(GameCommand::SwitchBuildings { buildings, on });
                Ok(())
            },
        )
        .register_fn(
            "trade",
            // `#{ metals: 7, oil: -4 }`: so many lots of each good, bought above zero and sold below
            |orders: &mut Orders, lots: Map| -> ScriptResult<()> {
                let lots = lots_from(&lots)?;
                orders.push(GameCommand::Trade { lots });
                Ok(())
            },
        )
        .register_fn(
            "answer",
            // one of `view.events`, by its number, with one of its `options`, by its ID: it pays its `cost`, and what it
            // `does` comes about at once
            |orders: &mut Orders, event: INT, option: ImmutableString| -> ScriptResult<()> {
                orders.push(GameCommand::AnswerEvent {
                    event: u32::try_from(event)
                        .map_err(|_| format!("there is no event {event} to answer"))?,
                    option: option.to_string(),
                });
                Ok(())
            },
        )
        .register_fn(
            "research",
            // `["irrigation", "census"]`: these, one after the other, and nothing else. Each one's needs are known
            // or earlier in the list: `view.research_route` gives them in order
            |orders: &mut Orders, queue: Array| -> ScriptResult<()> {
                let queue = queue
                    .iter()
                    .map(|technology| {
                        let id = technology.clone().into_string().map_err(|_| {
                            format!("a technology is told by its ID, got {technology}")
                        })?;
                        Ok(SimulationID::new_abstract_id(&id))
                    })
                    .collect::<ScriptResult<_>>()?;
                orders.push(GameCommand::Research { queue });
                Ok(())
            },
        );
}

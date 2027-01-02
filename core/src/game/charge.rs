//! What of its nation a controller commands: all of it, or the settlements and the units it was given.
//!
//! One that plays a whole nation has everything in its charge. A part of a nation can be played too - a city
//! left to its mayor, divisions that follow a general of their own - and the same controller then plays it: it
//! is shown as its own what is in its charge alone, and orders for anything else are refused.
//!
//! **NB** An ID is given again once what had it is gone (see `EntityStore`): whoever hands part of a nation
//! over has to take out of the charge what was destroyed, disbanded or lost.

use std::collections::BTreeSet;

use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        state::World,
    },
    simulation::ids::{BuildingId, EntityRef, NationId, SettlementId, UnitId},
};

/// All of a kind, or some.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Share<I> {
    /// Those to come included.
    #[default]
    All,
    Only(BTreeSet<I>),
}

impl<I: Ord> Share<I> {
    pub fn has(&self, id: I) -> bool {
        match self {
            Self::All => true,
            Self::Only(ids) => ids.contains(&id),
        }
    }
}

/// The settlements and the units of its nation a controller commands: all of them by default.
///
/// The buildings of a settlement go with it. What is the whole nation's - its outposts and what stands beside
/// them, its roads, its market, its research, what happens to it - goes with all of its settlements.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Charge {
    pub settlements: Share<SettlementId>,
    pub units: Share<UnitId>,
}

/// The charge of what plays a whole nation.
pub static WHOLE_NATION: Charge = Charge {
    settlements: Share::All,
    units: Share::All,
};

impl Charge {
    /// Whether a building is part of it, by the settlement it belongs to.
    pub fn has_building_of(&self, settlement: Option<SettlementId>) -> bool {
        match settlement {
            Some(settlement) => self.settlements.has(settlement),
            None => self.runs_the_nation(),
        }
    }

    /// Whether what is the whole nation's is part of it.
    pub fn runs_the_nation(&self) -> bool {
        self.settlements == Share::All
    }

    /// Why an order is not one to give with this charge, if it is not. One that is may still be refused, by
    /// the rules everyone's orders are judged by.
    pub fn refusal(
        &self,
        world: &World,
        nation: NationId,
        order: &GameCommand,
    ) -> Option<CommandRejection> {
        let settlement = |id: SettlementId| {
            (!self.settlements.has(id)).then_some(Some(EntityRef::Settlement(id)))
        };
        let unit = |id: UnitId| (!self.units.has(id)).then_some(Some(EntityRef::Unit(id)));
        let building = |id: BuildingId| {
            let known = world.buildings().get(id)?;
            (!self.has_building_of(known.settlement())).then_some(Some(EntityRef::Building(id)))
        };
        let the_nation = || (!self.runs_the_nation()).then_some(None);
        let outside = match order {
            GameCommand::MoveUnit { unit: id, .. }
            | GameCommand::AttackUnit { unit: id, .. }
            | GameCommand::FoundSettlement { founder: id, .. }
            | GameCommand::ReplaceCompany { unit: id }
            | GameCommand::DisbandUnit { unit: id } => unit(*id),
            GameCommand::LayOutDistrict { settlement: id, .. }
            | GameCommand::UpgradeSettlement { settlement: id }
            | GameCommand::RaiseUnit { settlement: id, .. } => settlement(*id),
            GameCommand::ConstructBuilding { template, tile } => {
                let template = world.building_template(template)?;
                if template.stands_beside().is_some() {
                    the_nation()
                } else {
                    settlement(world.settlement_building_on(nation, *tile)?)
                }
            }
            GameCommand::UpgradeBuilding { building: id }
            | GameCommand::DemolishBuilding { building: id } => building(*id),
            GameCommand::SwitchBuildings { buildings, .. } => {
                buildings.iter().find_map(|&id| building(id))
            }
            GameCommand::BuildOutpost { .. }
            | GameCommand::Raid { .. }
            | GameCommand::LayRoad { .. }
            | GameCommand::Trade { .. }
            | GameCommand::Research { .. }
            | GameCommand::AnswerEvent { .. } => the_nation(),
        };
        outside.map(CommandRejection::OutOfCharge)
    }
}

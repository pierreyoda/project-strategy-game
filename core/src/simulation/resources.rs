use std::collections::BTreeMap;

use crate::hex_map::coordinates::CubeCoords;

use super::{effects::Figure, ids::SimulationID, storage::Storage};

pub type ResourceQuantity = u32;

/// So many units, or the most a quantity holds.
pub fn quantity(units: impl Into<u64>) -> ResourceQuantity {
    ResourceQuantity::try_from(units.into()).unwrap_or(ResourceQuantity::MAX)
}

/// `Ord` as well as `Hash`: resources are iterated during turn resolution, and a resolution whose
/// outcome depends on iteration order is not reproducible from a seed.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Resource {
    Credits,
    Water,
    Food,
    Electricity,
    Metals,
    Oil,
    Uranium,
    /// What factories make for units to be raised with, like `Vehicles`.
    SmallArms,
    Vehicles,
    /// Points towards what a nation researches: see `research`.
    Research,
    // TODO: CustomResource for scripts
}

impl Resource {
    pub const ALL: [Self; 10] = [
        Self::Credits,
        Self::Water,
        Self::Food,
        Self::Electricity,
        Self::Metals,
        Self::Oil,
        Self::Uranium,
        Self::SmallArms,
        Self::Vehicles,
        Self::Research,
    ];

    /// The name scripts, the wire and the client all know it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Credits => "credits",
            Self::Water => "water",
            Self::Food => "food",
            Self::Electricity => "electricity",
            Self::Metals => "metals",
            Self::Oil => "oil",
            Self::Uranium => "uranium",
            Self::SmallArms => "small_arms",
            Self::Vehicles => "vehicles",
            Self::Research => "research",
        }
    }

    /// The one of that `name`, if any is.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|resource| resource.name() == name)
    }

    /// What a sentence calls it.
    pub fn label(self) -> String {
        self.name().replace('_', " ")
    }

    /// Whether what is not used is kept for the next turn. Electricity is not: it is a balance,
    /// struck every turn (see `power`). Nor is research, which goes to a project as it comes: nothing is
    /// paid with it, and nothing runs on it.
    pub fn is_stored(self) -> bool {
        !matches!(self, Self::Electricity | Self::Research)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceData {
    quantity: ResourceQuantity,
    /// Per-turn income.
    income: Option<ResourceQuantity>,
    /// Per-turn depletion.
    depletion: Option<ResourceQuantity>,
}

impl ResourceData {
    pub fn quantity(&self) -> ResourceQuantity {
        self.quantity
    }

    pub fn income(&self) -> Option<ResourceQuantity> {
        self.income
    }

    pub fn depletion(&self) -> Option<ResourceQuantity> {
        self.depletion
    }
}

pub type ResourceDataStorage = BTreeMap<Resource, ResourceData>;

pub trait ResourceDataStore {
    fn set_income(&mut self, resource: Resource, income: ResourceQuantity) -> bool;
    fn set_depletion(&mut self, resource: Resource, depletion: ResourceQuantity) -> bool;
    fn replenish(&mut self, resource: Resource, amount: ResourceQuantity);
    fn consume(&mut self, resource: Resource, amount: ResourceQuantity) -> bool;
    /// Quantity currently held, zero if the resource was never stored.
    fn quantity_of(&self, resource: Resource) -> ResourceQuantity;
    /// Called every turn. If a resource lacks the quantity compared to its per-turn depletion, return its key.
    fn update(&mut self) -> Option<Resource> {
        self.update_with(&Storage::new(), &mut |_, _, _| {})
    }
    /// `update`, its income taking a resource no further than `limits`, and telling `applied` what each
    /// resource it settled gained and lost - which is what a forecast of the turn is read from, so that it
    /// cannot drift from the turn itself.
    fn update_with(
        &mut self,
        limits: &Storage,
        applied: &mut dyn FnMut(Resource, ResourceQuantity, ResourceQuantity),
    ) -> Option<Resource>;
}

impl ResourceDataStore for ResourceDataStorage {
    fn set_income(&mut self, resource: Resource, income: ResourceQuantity) -> bool {
        if let Some(resource_datum) = self.get_mut(&resource) {
            resource_datum.income = Some(income);
            true
        } else {
            false
        }
    }

    fn set_depletion(&mut self, resource: Resource, depletion: ResourceQuantity) -> bool {
        if let Some(resource_datum) = self.get_mut(&resource) {
            resource_datum.depletion = Some(depletion);
            true
        } else {
            false
        }
    }

    fn replenish(&mut self, resource: Resource, amount: ResourceQuantity) {
        if let Some(resource_datum) = self.get_mut(&resource) {
            // a stockpile tops out rather than wrapping round to nothing, or panicking in a debug
            // build: production adds to it every turn of a long game
            resource_datum.quantity = resource_datum.quantity.saturating_add(amount);
        } else {
            self.insert(
                resource,
                ResourceData {
                    quantity: amount,
                    income: None,
                    depletion: None,
                },
            );
        }
    }

    fn consume(&mut self, resource: Resource, amount: ResourceQuantity) -> bool {
        if let Some(resource_datum) = self.get_mut(&resource) {
            if resource_datum.quantity >= amount {
                resource_datum.quantity -= amount;
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    fn quantity_of(&self, resource: Resource) -> ResourceQuantity {
        self.get(&resource).map_or(0, ResourceData::quantity)
    }

    fn update_with(
        &mut self,
        limits: &Storage,
        applied: &mut dyn FnMut(Resource, ResourceQuantity, ResourceQuantity),
    ) -> Option<Resource> {
        for (resource, resource_datum) in self.iter_mut() {
            let mut income = resource_datum.income.unwrap_or(0);
            if let Some(limit) = limits.get(resource) {
                income = income.min(limit.saturating_sub(resource_datum.quantity));
            }
            resource_datum.quantity = resource_datum.quantity.saturating_add(income);
            if let Some(depletion) = resource_datum.depletion {
                if depletion > resource_datum.quantity {
                    applied(*resource, income, 0);
                    return Some(*resource);
                }
                resource_datum.quantity -= depletion;
            }
            applied(*resource, income, resource_datum.depletion.unwrap_or(0));
        }
        None
    }
}

/// How many levels of richness a deposit is shown at: trace, deposit, rich.
pub const DEPOSIT_LEVELS: u8 = 3;

/// A natural resource deposit on a tile, referenced by the tile through its `DepositId`.
#[derive(Debug)]
pub struct ResourceDeposit {
    /// What the deposit holds. Must be a `SimulationID::Abstract`.
    definition: SimulationID,
    position: CubeCoords,
    resources: ResourceDataStorage,
    /// The richest a deposit of its kind comes: the yardstick its level is read against, so that
    /// a rich deposit starts rich and becomes a trace as it is worked.
    scale: ResourceQuantity,
    /// What is drawn from it a turn, one with another; `None` while nothing has.
    pace: Option<Figure>,
}

impl ResourceDeposit {
    pub fn new(
        definition: SimulationID,
        position: CubeCoords,
        resources: ResourceDataStorage,
        scale: ResourceQuantity,
    ) -> Self {
        assert!(matches!(definition, SimulationID::Abstract(_)));
        assert!(scale > 0, "a deposit's scale is what its level divides by");
        assert!(
            resources.keys().all(|resource| resource.is_stored()),
            "no deposit holds electricity"
        );
        Self {
            definition,
            position,
            resources,
            scale,
            pace: None,
        }
    }

    /// The resource it holds: deposits hold one, so the first.
    pub fn resource(&self) -> Option<Resource> {
        self.resources.keys().next().copied()
    }

    /// What its level is read from: its stock, or for a deposit that springs back - an income
    /// and no stock, like water - what it recharges per turn.
    pub fn amount(&self) -> ResourceQuantity {
        self.resources.values().next().map_or(0, |data| {
            if data.quantity() == 0 {
                data.income().unwrap_or(0)
            } else {
                data.quantity()
            }
        })
    }

    /// From 1 to `DEPOSIT_LEVELS`, its amount against its scale in equal steps; 0 once exhausted.
    pub fn level(&self) -> u8 {
        let amount = u64::from(self.amount());
        if amount == 0 {
            return 0;
        }
        let steps = u64::from(DEPOSIT_LEVELS);
        (amount * steps)
            .div_ceil(u64::from(self.scale))
            .clamp(1, steps) as u8
    }

    /// How many turns its stock lasts at the rate it is drawn from, `None` while nothing draws on it.
    pub fn turns_left(&self) -> Option<u16> {
        let stock = self.resources.values().next()?.quantity();
        let turns = (100 * u64::from(stock)).checked_div(self.pace?.hundredths())?;
        Some(u16::try_from(turns).unwrap_or(u16::MAX))
    }

    /// Say what is drawn from it a turn. To the hundredth, and not what a turn happens to round it to,
    /// for how long it lasts not to jump from one turn to the next.
    pub fn set_pace(&mut self, pace: Figure) {
        self.pace = Some(pace);
    }

    pub fn definition(&self) -> &SimulationID {
        &self.definition
    }

    pub fn position(&self) -> CubeCoords {
        self.position
    }

    pub fn resources(&self) -> &ResourceDataStorage {
        &self.resources
    }

    pub fn resources_mut(&mut self) -> &mut ResourceDataStorage {
        &mut self.resources
    }
}

#[cfg(test)]
mod tests {
    use crate::simulation::resources::Resource;

    use super::{ResourceDataStorage, ResourceDataStore, ResourceQuantity, quantity};

    #[test]
    fn test_a_quantity_is_as_much_as_it_holds_at_most() {
        assert_eq!(quantity(70_000u32), 70_000);
        let most = u64::from(ResourceQuantity::MAX);
        assert_eq!(quantity(most), ResourceQuantity::MAX);
        assert_eq!(quantity(most + 1), ResourceQuantity::MAX, "no wrapping");
    }

    #[test]
    fn test_a_deposit_level_is_read_against_its_scale_and_falls_as_it_is_worked() {
        use super::{DEPOSIT_LEVELS, ResourceDeposit};
        use crate::{hex_map::coordinates::OffsetCoords, simulation::ids::SimulationID};

        let deposit = |quantity, income| {
            let mut held = ResourceDataStorage::new();
            held.replenish(Resource::Metals, quantity);
            if let Some(income) = income {
                held.set_income(Resource::Metals, income);
            }
            ResourceDeposit::new(
                SimulationID::new_abstract_id("deposit_metals"),
                OffsetCoords::new(0, 0).into(),
                held,
                800,
            )
        };
        assert_eq!(
            deposit(800, None).level(),
            DEPOSIT_LEVELS,
            "as rich as its kind comes"
        );
        assert_eq!(deposit(600, None).level(), 3);
        assert_eq!(deposit(500, None).level(), 2);
        assert_eq!(
            deposit(200, None).level(),
            1,
            "the poorest its kind is generated at"
        );
        assert_eq!(
            deposit(1, None).level(),
            1,
            "the last unit is still a trace"
        );
        assert_eq!(deposit(0, None).level(), 0, "exhausted");
        // a deposit that springs back is read from its recharge
        assert_eq!(deposit(0, Some(700)).level(), 3);
        assert_eq!(deposit(0, Some(700)).amount(), 700);
        assert_eq!(deposit(500, None).resource(), Some(Resource::Metals));
        assert_eq!(
            deposit(ResourceQuantity::MAX, None).level(),
            DEPOSIT_LEVELS,
            "beyond its scale"
        );
    }

    #[test]
    fn test_a_deposit_counts_its_turns_left_only_while_it_is_drawn_on() {
        use super::ResourceDeposit;
        use crate::{
            hex_map::coordinates::OffsetCoords,
            simulation::{effects::Modifier, ids::SimulationID},
        };

        let mut held = ResourceDataStorage::new();
        held.replenish(Resource::Oil, 340);
        let mut deposit = ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_oil"),
            OffsetCoords::new(0, 0).into(),
            held,
            600,
        );
        assert_eq!(deposit.turns_left(), None);
        deposit.set_pace(Modifier::default().apply(3));
        assert_eq!(deposit.turns_left(), Some(113));
        // 3.6 a turn, whether the last one drew 3 or 4
        deposit.set_pace(Modifier::percent(20).apply(3));
        assert_eq!(deposit.turns_left(), Some(94));
    }

    fn build_mock_data_storage() -> ResourceDataStorage {
        let mut resources = ResourceDataStorage::new();
        resources.replenish(Resource::Water, 100);
        resources.replenish(Resource::Food, 250);
        resources.replenish(Resource::Credits, 50);
        resources
    }

    #[test]
    fn test_resource_data_storage_operations() {
        let mut resources = build_mock_data_storage();

        assert_eq!(resources.get(&Resource::Water).unwrap().quantity, 100);
        assert!(resources.consume(Resource::Water, 50));
        assert_eq!(resources.get(&Resource::Water).unwrap().quantity, 50);
        assert!(!resources.consume(Resource::Food, 300));
        assert_eq!(resources.get(&Resource::Food).unwrap().quantity, 250);
        assert!(
            resources.consume(Resource::Food, 250),
            "all of it is affordable"
        );
        assert_eq!(resources.quantity_of(Resource::Food), 0);

        // and a stockpile tops out, by replenishment and by income alike
        resources.replenish(Resource::Credits, ResourceQuantity::MAX);
        assert_eq!(
            resources.quantity_of(Resource::Credits),
            ResourceQuantity::MAX
        );
        resources.set_income(Resource::Credits, 7);
        assert_eq!(resources.update(), None);
        assert_eq!(
            resources.quantity_of(Resource::Credits),
            ResourceQuantity::MAX
        );
        assert_eq!(resources.quantity_of(Resource::Water), 50);
        assert_eq!(resources.quantity_of(Resource::Uranium), 0);
    }

    #[test]
    fn test_resource_data_storage_update() {
        let mut resources = build_mock_data_storage();
        assert!(!resources.set_income(Resource::Metals, 10));
        assert!(!resources.set_depletion(Resource::Metals, 10));
        assert!(resources.set_income(Resource::Water, 10));
        assert!(resources.set_depletion(Resource::Water, 5));

        assert_eq!(resources.update(), None);
        assert_eq!(resources.get(&Resource::Water).unwrap().quantity, 105);

        assert!(resources.set_depletion(Resource::Food, 251));
        assert_eq!(resources.update(), Some(Resource::Food));
        assert_eq!(resources.get(&Resource::Food).unwrap().quantity, 250);

        assert!(resources.set_depletion(Resource::Food, 0));
        assert!(resources.set_income(Resource::Credits, 1));
        assert!(resources.set_depletion(Resource::Credits, 50));
        assert_eq!(resources.update(), None);
        assert_eq!(resources.get(&Resource::Credits).unwrap().quantity, 1);
    }

    /// `update` stops on the first resource that comes short: which one that is must not depend on
    /// the iteration order of the storage.
    #[test]
    fn test_resource_data_storage_update_is_deterministic() {
        let shortages: Vec<Option<Resource>> = (0..8)
            .map(|_| {
                let mut resources = build_mock_data_storage();
                assert!(resources.set_depletion(Resource::Water, 200));
                assert!(resources.set_depletion(Resource::Food, 300));
                resources.update()
            })
            .collect();
        // `Credits` < `Water` < `Food` in declaration order, and `Credits` is not short
        assert!(shortages.iter().all(|&s| s == Some(Resource::Water)));
    }

    #[test]
    fn test_an_income_stops_at_the_limit_and_takes_nothing_from_a_stock_above_it() {
        let mut resources = ResourceDataStorage::new();
        resources.replenish(Resource::Oil, 7);
        resources.set_income(Resource::Oil, 5);
        let limits = [(Resource::Oil, 10)].into();
        let turn = |resources: &mut ResourceDataStorage| {
            let mut gained = 0;
            resources.update_with(&limits, &mut |_, income, _| gained = income);
            (gained, resources.quantity_of(Resource::Oil))
        };
        assert_eq!(turn(&mut resources), (3, 10));
        assert_eq!(turn(&mut resources), (0, 10));
        resources.replenish(Resource::Oil, 20);
        assert_eq!(turn(&mut resources), (0, 30));
    }
}

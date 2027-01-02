use crate::simulation::resources::{ResourceDataStorage, ResourceQuantity};

use crate::game::GameTurnScalar;

use super::{
    combat::AttacksSuffered,
    conquest::{Fall, Losses},
    ids::{LeaderId, SettlementId, SimulationID},
    incidents::Incidents,
    market::Prices,
    raiders::Raiders,
    research::Research,
    roads::works::RoadWorks,
};

#[derive(Debug)]
pub struct Nation {
    /// Script-side identity of the nation (its definition), as opposed to its runtime `NationId`.
    /// Must be a `SimulationID::Abstract`.
    definition: SimulationID,
    name: String,
    /// The culture its settlements and its leaders are named out of; none, and it has no leaders. Must be
    /// a `SimulationID::Abstract`.
    culture: Option<SimulationID>,
    /// What it remembers, for a side of raiders rather than a nation that plays to win: see `raiders`.
    raiders: Option<Raiders>,
    /// The turn the last raid against it was over on.
    raided_on: Option<GameTurnScalar>,
    leader: Option<LeaderId>,
    capital: Option<SettlementId>,
    settlements: Vec<SettlementId>,
    resources: ResourceDataStorage,
    /// The electricity it has every turn without a plant. Not a stock: see `power`.
    power_supply: ResourceQuantity,
    /// The roads it is laying, in the order they were asked for.
    road_works: Vec<RoadWorks>,
    /// What it has made of the market's prices.
    prices: Prices,
    /// What it knows, and what it learns.
    research: Research,
    /// What has happened to it, and what is to.
    incidents: Incidents,
    /// What its units came under.
    attacks_suffered: AttacksSuffered,
    /// The settlements it lost.
    losses: Losses,
    /// How it lost its last settlement: it is out of the game since.
    fall: Option<Fall>,
}

impl Nation {
    pub fn new(definition: SimulationID, name: String) -> Self {
        assert!(matches!(definition, SimulationID::Abstract(_)));
        Self {
            definition,
            name,
            culture: None,
            raiders: None,
            raided_on: None,
            leader: None,
            capital: None,
            settlements: Vec::new(),
            resources: ResourceDataStorage::new(),
            power_supply: 0,
            road_works: Vec::new(),
            prices: Prices::default(),
            research: Research::default(),
            incidents: Incidents::default(),
            attacks_suffered: AttacksSuffered::default(),
            losses: Losses::default(),
            fall: None,
        }
    }

    /// The same, for a side of raiders.
    pub fn as_raiders(mut self) -> Self {
        self.raiders = Some(Raiders::default());
        self
    }

    pub fn is_raiders(&self) -> bool {
        self.raiders.is_some()
    }

    pub fn raiders(&self) -> Option<&Raiders> {
        self.raiders.as_ref()
    }

    pub fn raiders_mut(&mut self) -> Option<&mut Raiders> {
        self.raiders.as_mut()
    }

    pub fn raided_on(&self) -> Option<GameTurnScalar> {
        self.raided_on
    }

    pub(super) fn set_raided_on(&mut self, turn: GameTurnScalar) {
        self.raided_on = Some(turn);
    }

    pub fn definition(&self) -> &SimulationID {
        &self.definition
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// How it fell; `None` while it stands. One that never had a settlement did not lose its last.
    pub fn fallen(&self) -> Option<&Fall> {
        self.fall.as_ref()
    }

    pub fn has_fallen(&self) -> bool {
        self.fall.is_some()
    }

    pub(super) fn fall(&mut self, fall: Fall) {
        self.fall = Some(fall);
        self.road_works.clear();
    }

    pub fn culture(&self) -> Option<&SimulationID> {
        self.culture.as_ref()
    }

    pub fn set_culture(&mut self, culture: Option<SimulationID>) {
        self.culture = culture;
    }

    pub fn leader(&self) -> Option<LeaderId> {
        self.leader
    }

    pub fn capital(&self) -> Option<SettlementId> {
        self.capital
    }

    pub fn settlements(&self) -> &[SettlementId] {
        &self.settlements
    }

    /// Register a settlement as this nation's, making it the capital if it has none yet.
    pub fn add_settlement(&mut self, settlement: SettlementId) {
        if self.capital.is_none() {
            self.capital = Some(settlement);
        }
        self.settlements.push(settlement);
    }

    /// Take a settlement out of its hands. If it was the capital, `next` is the capital from now on.
    pub(super) fn remove_settlement(
        &mut self,
        settlement: SettlementId,
        next: Option<SettlementId>,
    ) {
        self.settlements.retain(|&own| own != settlement);
        if self.capital == Some(settlement) {
            self.capital = next;
        }
    }

    pub fn resources(&self) -> &ResourceDataStorage {
        &self.resources
    }

    pub fn resources_mut(&mut self) -> &mut ResourceDataStorage {
        &mut self.resources
    }

    pub fn power_supply(&self) -> ResourceQuantity {
        self.power_supply
    }

    pub fn set_power_supply(&mut self, supply: ResourceQuantity) {
        self.power_supply = supply;
    }

    pub fn prices(&self) -> &Prices {
        &self.prices
    }

    pub fn prices_mut(&mut self) -> &mut Prices {
        &mut self.prices
    }

    pub fn research(&self) -> &Research {
        &self.research
    }

    pub fn research_mut(&mut self) -> &mut Research {
        &mut self.research
    }

    pub fn incidents(&self) -> &Incidents {
        &self.incidents
    }

    pub fn incidents_mut(&mut self) -> &mut Incidents {
        &mut self.incidents
    }

    pub fn losses(&self) -> &Losses {
        &self.losses
    }

    pub fn losses_mut(&mut self) -> &mut Losses {
        &mut self.losses
    }

    pub fn attacks_suffered(&self) -> &AttacksSuffered {
        &self.attacks_suffered
    }

    pub fn attacks_suffered_mut(&mut self) -> &mut AttacksSuffered {
        &mut self.attacks_suffered
    }

    pub fn road_works(&self) -> &[RoadWorks] {
        &self.road_works
    }

    pub fn add_road_works(&mut self, works: RoadWorks) {
        self.road_works.push(works);
    }

    pub fn set_road_works(&mut self, works: Vec<RoadWorks>) {
        self.road_works = works;
    }
}

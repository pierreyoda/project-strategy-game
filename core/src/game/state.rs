//! The world, and the only door through which it is allowed to change.
//!
//! `World` owns every runtime entity in its stores; tiles, nations and commands only ever refer to
//! them by their dense ID. Nothing holds a reference into another entity, which is what lets the
//! whole thing be mutated turn after turn.
//!
//! Mutation goes through `WorldMut`, never through a bare `&mut World`: every write marks what it
//! touched in the journal's pending batch. A write that skips the gate is a change the client will
//! never be told about, and that class of bug is invisible until someone notices a stale hex.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    game::{
        GameTurnScalar,
        genesis::WorldGenesis,
        journal::TurnChanges,
        rng::{GameRng, GameSeed, RngPurpose},
    },
    hex_map::{
        HexMap, coordinates::CubeCoords, shape::RectangularHexMapShape, terrain::TerrainKind,
        tile::HexMapTile, vegetation::Vegetation,
    },
    simulation::{
        buildings::{Building, BuildingFigures, BuildingTemplate},
        combat::CombatRules,
        conquest::ConquestRules,
        districts::{DISTRICT_REACH, District, DistrictRules, DistrictSite, DistrictTerms},
        economy::ConstructionCosts,
        effects::{Effects, Stat},
        experience::{ExperienceRules, Tiers},
        fog::{self, FogOfWar, NationFog, TileBitSet},
        ids::{
            BuildingId, DepositId, EntityIndex, EntityRef, HqUnitId, InfrastructureId, LeaderId,
            NationId, PopulationGroupId, SettlementId, SimulationID, UnitId, WithSimulationID,
        },
        incidents::{
            Subject,
            table::{IncidentRules, IncidentTable},
        },
        infrastructure::Infrastructure,
        logistics::SupplyMap,
        market::MarketRules,
        military::{HqUnit, Unit, UnitTemplate},
        nations::Nation,
        outposts::{self, OutpostRules},
        people::{
            leaders::Leader, mayors::MayorRules, names::Culture, population::PopulationGroup,
            rules::PeopleRules, traits::Trait,
        },
        raiders::{RaiderPace, RaiderRules},
        research::{Technologies, Technology, Unlock},
        resources::{ResourceDeposit, ResourceQuantity},
        roads::planning::RoadRules,
        settlements::{Settlement, SettlementLevel, SettlementLevels, SettlementStage},
        storage::Storage,
        store::EntityStore,
        theatre::tiles_within,
    },
};

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The only nation still standing.
    pub winner: NationId,
    /// The turn the last of the others fell on.
    pub turn: GameTurnScalar,
}

/// Row-major index of a tile, in the order of `RectangularHexMapShape::coords`.
///
/// This is the index the client's buffers are laid out along, and the one the journal records.
pub type TileIndex = u32;

/// The events of a scenario: which there are, what they say and do, and the seed of the playthrough, which they are
/// drawn from.
#[derive(Debug)]
struct IncidentBook {
    table: IncidentTable,
    rules: Box<dyn IncidentRules>,
    seed: GameSeed,
    /// Those whose script failed: they never happen again.
    withdrawn: BTreeSet<SimulationID>,
}

#[derive(Debug)]
pub struct World {
    shape: RectangularHexMapShape,
    map: HexMap,
    /// Current turn (starts at 1).
    turn: GameTurnScalar,
    /// Nation whose orders are currently being taken.
    active_nation: NationId,
    nations: EntityStore<NationId, Nation>,
    settlements: EntityStore<SettlementId, Settlement>,
    units: EntityStore<UnitId, Unit>,
    hq_units: EntityStore<HqUnitId, HqUnit>,
    buildings: EntityStore<BuildingId, Building>,
    infrastructure: EntityStore<InfrastructureId, Infrastructure>,
    leaders: EntityStore<LeaderId, Leader>,
    population_groups: EntityStore<PopulationGroupId, PopulationGroup>,
    deposits: EntityStore<DepositId, ResourceDeposit>,
    /// Script-defined definitions, keyed by their `SimulationID::Abstract`.
    unit_templates: BTreeMap<SimulationID, UnitTemplate>,
    building_templates: BTreeMap<SimulationID, BuildingTemplate>,
    traits: BTreeMap<SimulationID, Trait>,
    /// What the names of nations' settlements and leaders are drawn out of, and the seed they are drawn
    /// from.
    cultures: BTreeMap<SimulationID, Culture>,
    names_seed: GameSeed,
    /// How many leaders were named so far, those gone included: each is drawn from a stream of its own.
    leaders_named: u32,
    /// What the scenario makes mayors out of, and the seed they are drawn from; none, and settlements
    /// run themselves.
    mayor_rules: Option<(MayorRules, GameSeed)>,
    /// The scenario's rule for what a district costs; none, and no district can be laid out.
    ///
    /// Behaviour rather than data, unlike the rest of the world: a save will have to set it up
    /// again from its scenario, like the templates.
    district_rules: Option<Box<dyn DistrictRules>>,
    /// The scenario's rule for how the price of outposts rises; none, and it does not. Behaviour,
    /// likewise.
    outpost_rules: Option<Box<dyn OutpostRules>>,
    /// What becomes of a settlement that is taken; none, and nothing is ever taken.
    conquest_rules: Option<Box<dyn ConquestRules>>,
    /// The scenario's events; none, and nothing ever happens by itself.
    incident_book: Option<IncidentBook>,
    /// The scenario's table of what each level of a settlement takes and gives.
    settlement_levels: SettlementLevels,
    /// The scenario's figures for what people pay, eat and house themselves in.
    people_rules: PeopleRules,
    /// The scenario's figures for laying roads; none, and none can be laid.
    road_rules: Option<RoadRules>,
    /// The most a nation holds of some resources, by the scenario, its buildings aside.
    storage: Storage,
    /// What the scenario makes of the market; none, and nothing is traded.
    market_rules: Option<MarketRules>,
    /// The scenario's technologies; none, and there is no research.
    technologies: Technologies,
    /// The scenario's figures for combat, and the seed attacks are drawn from; none, and units neither fight
    /// nor hold any ground.
    combat_rules: Option<(CombatRules, GameSeed)>,
    /// How many attacks were made so far, by anyone: each is drawn from a stream of its own.
    attacks_made: u32,
    /// The scenario's tiers of experience; none, and it counts for nothing.
    tiers: Tiers,
    /// What units learn from what they do; none, and they learn nothing. Behaviour, like `district_rules`.
    experience_rules: Option<Box<dyn ExperienceRules>>,
    /// What the scenario makes of raiders, and the seed of the playthrough, which the sites of their lairs and what
    /// they raze are drawn from; none, and there are no raiders.
    raider_rules: Option<(RaiderRules, Box<dyn RaiderPace>, GameSeed)>,
    /// How many lairs were founded and settlements sacked so far, whoever by, likewise.
    raiders_draws: u32,
    fog: FogOfWar,
    supply: SupplyMap,
    /// How the world was generated; empty when it was not.
    genesis: WorldGenesis,
}

impl World {
    /// Build a world over an already generated map.
    ///
    /// The map comes from `procgen`, which depends on `core` rather than the other way around: it is
    /// the caller - the WASM bridge, or a test - that generates it and hands it over.
    pub fn new(shape: RectangularHexMapShape, map: HexMap) -> Self {
        Self {
            shape,
            map,
            turn: 1,
            active_nation: NationId::from_index(0),
            nations: EntityStore::new(),
            settlements: EntityStore::new(),
            units: EntityStore::new(),
            hq_units: EntityStore::new(),
            buildings: EntityStore::new(),
            infrastructure: EntityStore::new(),
            leaders: EntityStore::new(),
            population_groups: EntityStore::new(),
            deposits: EntityStore::new(),
            unit_templates: BTreeMap::new(),
            building_templates: BTreeMap::new(),
            traits: BTreeMap::new(),
            cultures: BTreeMap::new(),
            names_seed: 0,
            leaders_named: 0,
            mayor_rules: None,
            district_rules: None,
            outpost_rules: None,
            conquest_rules: None,
            incident_book: None,
            settlement_levels: SettlementLevels::default(),
            people_rules: PeopleRules::default(),
            road_rules: None,
            storage: Storage::new(),
            market_rules: None,
            technologies: Technologies::default(),
            combat_rules: None,
            attacks_made: 0,
            tiers: Tiers::default(),
            experience_rules: None,
            raider_rules: None,
            raiders_draws: 0,
            fog: FogOfWar::new(shape.tiles_count()),
            supply: SupplyMap::new(shape.tiles_count()),
            genesis: WorldGenesis::default(),
        }
    }

    pub fn genesis(&self) -> &WorldGenesis {
        &self.genesis
    }

    pub fn shape(&self) -> RectangularHexMapShape {
        self.shape
    }

    pub fn map(&self) -> &HexMap {
        &self.map
    }

    pub fn turn(&self) -> GameTurnScalar {
        self.turn
    }

    pub fn active_nation(&self) -> NationId {
        self.active_nation
    }

    pub fn tiles_count(&self) -> usize {
        self.shape.tiles_count()
    }

    /// Row-major index of a tile, or `None` beyond the poles.
    ///
    /// Coordinates are wrapped around east-west first, so a path that leaves the map to the east
    /// indexes the tile it comes back in on.
    pub fn tile_index(&self, coords: CubeCoords) -> Option<TileIndex> {
        self.shape.index_of(coords)
    }

    /// Coordinates of a tile from its row-major index.
    pub fn tile_coords(&self, index: TileIndex) -> Option<CubeCoords> {
        self.shape.coords_at(index)
    }

    /// Every tile within `radius` of `center`, the center included, wrapping around east-west.
    ///
    /// Indices rather than coordinates: they deduplicate the wrap-around for free, and they are
    /// what both callers - claiming land around a settlement, and a unit's field of view - go on to
    /// use anyway.
    pub fn tiles_within(&self, center: CubeCoords, radius: u32) -> Vec<TileIndex> {
        let center = self.tile_index(center);
        center.map_or_else(Vec::new, |center| {
            tiles_within(self.shape, center, radius)
                .into_iter()
                .collect()
        })
    }

    /// The tiles a watcher on `from` sees with this sight, in ascending order: see `fog::in_sight`.
    pub fn tiles_in_sight(&self, from: CubeCoords, sight: u32) -> Vec<TileIndex> {
        let Some(origin) = self.tile_index(from) else {
            return Vec::new();
        };
        let is_forest = |index| {
            let tile = self.tile_coords(index).and_then(|coords| self.tile(coords));
            tile.is_some_and(|tile| tile.natural().vegetation().is_forest())
        };
        let mut seen = fog::in_sight(self.shape, origin, sight, is_forest);
        seen.sort_unstable();
        seen
    }

    pub fn tile(&self, coords: CubeCoords) -> Option<&HexMapTile> {
        self.map.tile(&self.shape.wrap(coords)?)
    }

    pub fn nations(&self) -> &EntityStore<NationId, Nation> {
        &self.nations
    }

    pub fn settlements(&self) -> &EntityStore<SettlementId, Settlement> {
        &self.settlements
    }

    /// The nations that play to win, in ID order, those that fell included: all but the sides of raiders.
    pub fn contenders(&self) -> impl Iterator<Item = (NationId, &Nation)> {
        let nations = self.nations.iter();
        nations.filter(|(_, nation)| !nation.is_raiders())
    }

    /// How the game ended, once every nation but one has fallen. One that was alone from the start won nothing,
    /// and raiders keep no game from ending.
    pub fn outcome(&self) -> Option<Outcome> {
        let turn = self
            .contenders()
            .filter_map(|(_, nation)| Some(nation.fallen()?.turn))
            .max()?;
        let mut standing = self.contenders().filter(|(_, nation)| !nation.has_fallen());
        let (winner, _) = standing.next()?;
        standing
            .next()
            .is_none()
            .then_some(Outcome { winner, turn })
    }

    /// A nation's settlement nearest a tile, the shortest way round the map, ties to the lowest ID.
    pub fn nearest_settlement(&self, nation: NationId, tile: CubeCoords) -> Option<SettlementId> {
        self.settlements
            .iter()
            .filter(|(_, settlement)| settlement.owner() == nation)
            .min_by_key(|(id, settlement)| (self.shape.distance(settlement.position(), tile), *id))
            .map(|(id, _)| id)
    }

    /// The settlement of a nation's a building ordered on a tile is for: that of the district it stands on, or
    /// else the nearest.
    pub fn settlement_building_on(
        &self,
        nation: NationId,
        tile: CubeCoords,
    ) -> Option<SettlementId> {
        let district = self
            .tile(tile)
            .and_then(|tile| tile.artificial().district());
        district.map_or_else(
            || self.nearest_settlement(nation, tile),
            |district| Some(district.settlement()),
        )
    }

    pub fn units(&self) -> &EntityStore<UnitId, Unit> {
        &self.units
    }

    pub fn hq_units(&self) -> &EntityStore<HqUnitId, HqUnit> {
        &self.hq_units
    }

    pub fn buildings(&self) -> &EntityStore<BuildingId, Building> {
        &self.buildings
    }

    pub fn infrastructure(&self) -> &EntityStore<InfrastructureId, Infrastructure> {
        &self.infrastructure
    }

    pub fn leaders(&self) -> &EntityStore<LeaderId, Leader> {
        &self.leaders
    }

    /// Who runs a settlement, if anyone does.
    pub fn mayor_of(&self, settlement: SettlementId) -> Option<&Leader> {
        self.leaders
            .get(self.settlements.get(settlement)?.leader()?)
    }

    pub fn trait_named(&self, id: &SimulationID) -> Option<&Trait> {
        self.traits.get(id)
    }

    /// The culture a nation is of, if the scenario gives it any.
    pub fn culture_of(&self, nation: NationId) -> Option<&Culture> {
        self.cultures.get(self.nations.get(nation)?.culture()?)
    }

    /// What a settlement of a nation's founded there is called, out of its culture and unlike any other on
    /// the map or in `reserved`, names given to some that are yet to be founded. `None` without a culture,
    /// or off the map.
    pub fn name_for_settlement(
        &self,
        nation: NationId,
        position: CubeCoords,
        reserved: &[String],
    ) -> Option<String> {
        let settlements = self.settlements.iter();
        let taken = settlements
            .map(|(_, settlement)| settlement.name())
            .chain(reserved.iter().map(String::as_str))
            .collect();
        let tile = self.tile_index(position)?;
        self.culture_of(nation)?
            .name_place(self.names_seed, tile, &taken)
    }

    /// Everything that moves the figures of a settlement, added up: what its mayor's traits do, what events left
    /// there for a while, and what does all over its nation.
    ///
    /// Effects are gathered here and in `effects_across`, and nowhere else. Whatever comes to have some - one
    /// of its buildings - is chained here, and every figure below follows.
    pub fn effects_on(&self, settlement: SettlementId) -> Effects {
        let mayor = self.mayor_of(settlement);
        let owner = self.settlements.get(settlement).map(Settlement::owner);
        let across = owner.map(|owner| self.effects_across(owner));
        let owner = owner.and_then(|owner| self.nations.get(owner));
        let lasting = owner.map(|owner| owner.incidents().lasting_on(Some(settlement)));
        mayor
            .into_iter()
            .flat_map(|mayor| mayor.traits())
            .filter_map(|id| self.trait_named(id))
            .map(|had| &had.effects)
            .chain(lasting.into_iter().flatten())
            .chain(&across)
            .sum()
    }

    /// Likewise, of everything a nation has, its outposts and what stands beside them included: what the
    /// technologies it knows do, and what events left all over it for a while.
    pub fn effects_across(&self, nation: NationId) -> Effects {
        let Some(nation) = self.nations.get(nation) else {
            return Effects::default();
        };
        let lasting = nation.incidents().lasting_on(None);
        std::iter::once(nation.research().effects())
            .chain(lasting)
            .sum()
    }

    /// What moves the figures of something of a nation's, in a settlement or in none.
    pub fn effects_over(&self, owner: NationId, settlement: Option<SettlementId>) -> Effects {
        settlement.map_or_else(
            || self.effects_across(owner),
            |settlement| self.effects_on(settlement),
        )
    }

    /// What level `level` of a building template comes to for a nation, in one of its settlements or, for an
    /// outpost and what stands beside one, in none: what an order for one is judged by, and what the turn
    /// makes of it.
    pub fn building_figures(
        &self,
        template: &BuildingTemplate,
        level: u8,
        owner: NationId,
        settlement: Option<SettlementId>,
    ) -> Option<BuildingFigures> {
        let effects = self.effects_over(owner, settlement);
        Some(template.level(level)?.under(&effects))
    }

    /// The technology a nation has to know first to have something: none, and nothing is in the way.
    pub fn locked_behind(&self, nation: NationId, unlock: &Unlock) -> Option<&Technology> {
        let research = self.nations.get(nation)?.research();
        let technology = self.technologies.unlocking(unlock)?;
        (!research.knows(&technology.id)).then_some(technology)
    }

    /// The highest level a nation can raise a building of `template` to: 0 for one it cannot build at all.
    pub fn unlocked_level(&self, nation: NationId, template: &BuildingTemplate) -> u8 {
        let unlocked = (1..=template.max_level()).take_while(|&level| {
            let template = template.id().clone();
            let unlock = Unlock::Building { template, level };
            self.locked_behind(nation, &unlock).is_none()
        });
        unlocked.last().unwrap_or(0)
    }

    /// The level a settlement was raised to, as it has it.
    pub fn settlement_level(&self, settlement: SettlementId) -> Option<SettlementLevel> {
        let stage = self.settlements.get(settlement)?.stage();
        let level = self.settlement_levels.of(stage);
        Some(level.under(&self.effects_on(settlement)))
    }

    /// The stage it is raised to next, and that level as it would have it; `None` past the last.
    pub fn next_settlement_level(
        &self,
        settlement: SettlementId,
    ) -> Option<(SettlementStage, SettlementLevel)> {
        let stage = self.settlements.get(settlement)?.stage();
        let (next, level) = self.settlement_levels.after(stage)?;
        Some((next, level.under(&self.effects_on(settlement))))
    }

    /// The people each of a settlement's districts houses once laid out.
    pub fn district_housing(&self, settlement: SettlementId) -> u32 {
        let housing = self.people_rules.district_housing;
        self.effects_on(settlement).moved(Stat::Housing, housing)
    }

    pub fn population_groups(&self) -> &EntityStore<PopulationGroupId, PopulationGroup> {
        &self.population_groups
    }

    pub fn deposits(&self) -> &EntityStore<DepositId, ResourceDeposit> {
        &self.deposits
    }

    /// How many people a settlement has, across its population groups.
    pub fn population_of(&self, settlement: &Settlement) -> u32 {
        settlement
            .population()
            .iter()
            .filter_map(|&group| self.population_groups.get(group))
            .map(|group| group.size())
            .sum()
    }

    /// A settlement's districts, with their tiles, in tile order: they are all on the two rings around it.
    pub fn districts_of(&self, settlement: SettlementId) -> Vec<(CubeCoords, &District)> {
        let Some(seat) = self.settlements.get(settlement) else {
            return Vec::new();
        };
        self.tiles_within(seat.position(), DISTRICT_REACH)
            .into_iter()
            .filter_map(|index| {
                let coords = self.tile_coords(index)?;
                let district = self.tile(coords)?.artificial().district()?;
                (district.settlement() == settlement).then_some((coords, district))
            })
            .collect()
    }

    /// A settlement, as the scenario's district rules weigh it.
    pub fn district_site(&self, settlement: SettlementId) -> Option<DistrictSite> {
        let seat = self.settlements.get(settlement)?;
        Some(DistrictSite {
            settlement,
            stage: seat.stage(),
            capital: self
                .nations
                .get(seat.owner())
                .is_some_and(|nation| nation.capital() == Some(settlement)),
            // at most the eighteen tiles of its two rings
            districts: self.districts_of(settlement).len() as u8,
            population: self.population_of(seat),
        })
    }

    /// What a settlement's next district costs and takes, by the scenario's rules - or why it
    /// cannot have one: it has all its level and its people allow, or the rules say no.
    pub fn district_terms(&self, settlement: SettlementId) -> Result<DistrictTerms, String> {
        let rules = self
            .district_rules
            .as_ref()
            .ok_or("the scenario defines no districts")?;
        let site = self.district_site(settlement).ok_or("no such settlement")?;
        let level = self.settlement_levels.of(site.stage);
        let most = level.districts_with(site.population);
        if site.districts >= most {
            let stage = site.stage.name();
            return Err(match level.people_for_more_districts(site.population) {
                Some(people) => {
                    format!("a {stage} needs {people} people for more than {most} districts")
                }
                None => format!("its level, {stage}, takes {most} districts at most"),
            });
        }
        let terms = rules.terms(&site)?;
        // checked here rather than trusted: the rules are a script's, and works take a turn at least
        if terms.turns == 0 {
            return Err("laying out a district takes at least a turn".to_string());
        }
        Ok(terms.under(&self.effects_on(settlement)))
    }

    /// What a nation's next outpost costs on top of its template's price, by the scenario's rules - or
    /// why it cannot have one more.
    pub fn outpost_surcharge(&self, nation: NationId) -> Result<ConstructionCosts, String> {
        match &self.outpost_rules {
            Some(rules) => rules.surcharge(outposts::owned_by(self, nation)),
            None => Ok(ConstructionCosts::new()),
        }
    }

    /// The scenario's table of what each level of a settlement takes and gives.
    pub fn settlement_levels(&self) -> &SettlementLevels {
        &self.settlement_levels
    }

    pub fn people_rules(&self) -> &PeopleRules {
        &self.people_rules
    }

    pub fn road_rules(&self) -> Option<&RoadRules> {
        self.road_rules.as_ref()
    }

    /// What the scenario caps, and at how much: see `simulation::storage`.
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn market_rules(&self) -> Option<&MarketRules> {
        self.market_rules.as_ref()
    }

    pub fn technologies(&self) -> &Technologies {
        &self.technologies
    }

    pub fn combat_rules(&self) -> Option<&CombatRules> {
        self.combat_rules.as_ref().map(|(rules, _)| rules)
    }

    /// What the next attack is drawn from.
    pub fn next_attack_rng(&self) -> GameRng {
        let seed = self.combat_rules.as_ref().map_or(0, |&(_, seed)| seed);
        GameRng::new(seed, RngPurpose::Attack(self.attacks_made))
    }

    pub fn tiers(&self) -> &Tiers {
        &self.tiers
    }

    pub fn experience_rules(&self) -> Option<&dyn ExperienceRules> {
        self.experience_rules.as_deref()
    }

    pub fn raider_rules(&self) -> Option<&RaiderRules> {
        self.raider_rules.as_ref().map(|(rules, ..)| rules)
    }

    /// How fast it has them grow, likewise.
    pub fn raider_pace(&self) -> Option<&dyn RaiderPace> {
        let rules = self.raider_rules.as_ref();
        rules.map(|(_, pace, _)| pace.as_ref())
    }

    /// What the next draw about raiders is made from: the site of a lair, or what is razed in a sack.
    pub fn next_raiders_rng(&self) -> GameRng {
        let seed = self.raider_rules.as_ref().map_or(0, |&(.., seed)| seed);
        GameRng::new(seed, RngPurpose::Raiders(self.raiders_draws))
    }

    /// The people a settlement houses itself and in the districts laid out around it: its buildings
    /// are not counted, which house some only while they work.
    pub fn housing_of(&self, settlement: SettlementId) -> u32 {
        let districts = self
            .districts_of(settlement)
            .iter()
            .filter(|(_, district)| district.is_laid_out())
            .count() as u32;
        self.settlement_level(settlement)
            .map_or(0, |level| level.housing)
            .saturating_add(districts.saturating_mul(self.district_housing(settlement)))
    }

    /// The electricity a settlement draws every turn, by its level.
    pub fn power_demand_of(&self, settlement: SettlementId) -> ResourceQuantity {
        self.settlement_level(settlement)
            .map_or(0, |level| level.power_demand)
    }

    pub fn unit_template(&self, id: &SimulationID) -> Option<&UnitTemplate> {
        self.unit_templates.get(id)
    }

    pub fn building_template(&self, id: &SimulationID) -> Option<&BuildingTemplate> {
        self.building_templates.get(id)
    }

    /// Every registered unit template, in a fixed order: the projection numbers them by it.
    pub fn unit_templates(&self) -> impl Iterator<Item = (&SimulationID, &UnitTemplate)> {
        self.unit_templates.iter()
    }

    /// Every registered building template, in a fixed order: the projection numbers them by it.
    pub fn building_templates(&self) -> impl Iterator<Item = (&SimulationID, &BuildingTemplate)> {
        self.building_templates.iter()
    }

    pub fn fog(&self) -> &FogOfWar {
        &self.fog
    }

    pub fn fog_of(&self, nation: NationId) -> Option<&NationFog> {
        self.fog.of(nation)
    }

    /// The tiles a nation supplies, as of the last logistics phase.
    pub fn supply_of(&self, nation: NationId) -> Option<&TileBitSet> {
        self.supply.of(nation)
    }

    /// Whether a tile is in supply of a nation, likewise.
    pub fn supplies(&self, nation: NationId, coords: CubeCoords) -> bool {
        self.tile_index(coords).is_some_and(|index| {
            self.supply_of(nation)
                .is_some_and(|area| area.contains(index as usize))
        })
    }

    /// Write the terrain of every tile, row-major like the projection's buffers, as `procgen`
    /// classified it. Done when the world is set up, before anything has a version to catch up from,
    /// so this does not go through the mutation gate. Panics on a slice of the wrong length: a map
    /// and its classification come from the same generator, and a mismatch is a bug, not an input.
    pub fn paint_terrain(&mut self, kinds: &[TerrainKind]) {
        assert_eq!(
            kinds.len(),
            self.tiles_count(),
            "one terrain kind per tile, in row-major order"
        );
        for (coords, &kind) in self.shape.coords().zip(kinds) {
            if let Some(tile) = self.map.tile_mut(&coords) {
                tile.natural_mut().set_terrain(kind);
            }
        }
    }

    /// Write the vegetation of every tile, row-major like `paint_terrain` and for the same reasons
    /// outside the mutation gate. Panics on a slice of the wrong length.
    pub fn paint_vegetation(&mut self, vegetation: &[Vegetation]) {
        assert_eq!(
            vegetation.len(),
            self.tiles_count(),
            "one vegetation per tile, in row-major order"
        );
        for (coords, &grown) in self.shape.coords().zip(vegetation) {
            if let Some(tile) = self.map.tile_mut(&coords) {
                tile.natural_mut().set_vegetation(grown);
            }
        }
    }

    /// Register a script-defined unit template. Definitions are set up before the game starts, so
    /// this does not go through the mutation gate.
    pub fn register_unit_template(&mut self, template: UnitTemplate) {
        self.unit_templates.insert(template.id().clone(), template);
    }

    /// Register a script-defined building template. See `register_unit_template`.
    pub fn register_building_template(&mut self, template: BuildingTemplate) {
        self.building_templates
            .insert(template.id().clone(), template);
    }

    /// Register a script-defined trait. See `register_unit_template`.
    pub fn register_trait(&mut self, defined: Trait) {
        self.traits.insert(defined.id.clone(), defined);
    }

    /// Set the cultures of the scenario's, which nations are of, and the seed of the playthrough, which
    /// names are drawn from. See `register_unit_template`.
    pub fn set_cultures(&mut self, cultures: impl IntoIterator<Item = Culture>, seed: GameSeed) {
        let cultures = cultures.into_iter();
        self.cultures = cultures
            .map(|culture| (culture.id.clone(), culture))
            .collect();
        self.names_seed = seed;
    }

    /// Set what the scenario makes mayors out of, for every settlement founded from then on, and the seed
    /// of the playthrough, which they are drawn from. See `register_unit_template`.
    pub fn set_mayor_rules(&mut self, rules: MayorRules, seed: GameSeed) {
        self.mayor_rules = Some((rules, seed));
    }

    /// Set the scenario's rule for what a district costs. See `register_unit_template`.
    pub fn set_district_rules(&mut self, rules: Box<dyn DistrictRules>) {
        self.district_rules = Some(rules);
    }

    /// Set the scenario's rule for how the price of outposts rises. See `register_unit_template`.
    pub fn set_outpost_rules(&mut self, rules: Box<dyn OutpostRules>) {
        self.outpost_rules = Some(rules);
    }

    /// Have settlements and outposts change hands. Setup only.
    pub fn set_conquest_rules(&mut self, rules: Box<dyn ConquestRules>) {
        self.conquest_rules = Some(rules);
    }

    pub fn conquest_rules(&self) -> Option<&dyn ConquestRules> {
        self.conquest_rules.as_deref()
    }

    /// Have events happen: those of `table`, by what `rules` says of each, drawn from the seed of the playthrough.
    /// See `register_unit_template`.
    pub fn set_incident_rules(
        &mut self,
        table: IncidentTable,
        rules: Box<dyn IncidentRules>,
        seed: GameSeed,
    ) {
        self.incident_book = Some(IncidentBook {
            table,
            rules,
            seed,
            withdrawn: BTreeSet::new(),
        });
    }

    /// The events there are, what is asked about them, and the seed they are drawn from.
    pub fn incident_rules(&self) -> Option<(&IncidentTable, &dyn IncidentRules, GameSeed)> {
        let book = self.incident_book.as_ref()?;
        Some((&book.table, book.rules.as_ref(), book.seed))
    }

    /// Whether an event happens no more, for anyone: its script failed.
    pub fn is_withdrawn(&self, incident: &SimulationID) -> bool {
        let book = self.incident_book.as_ref();
        book.is_some_and(|book| book.withdrawn.contains(incident))
    }

    /// Set the scenario's table of what each level of a settlement takes and gives. See
    /// `register_unit_template`.
    pub fn set_settlement_levels(&mut self, levels: SettlementLevels) {
        self.settlement_levels = levels;
    }

    /// Set the scenario's figures for people. See `register_unit_template`.
    pub fn set_people_rules(&mut self, rules: PeopleRules) {
        self.people_rules = rules;
    }

    /// Set the scenario's figures for laying roads. See `register_unit_template`.
    pub fn set_road_rules(&mut self, rules: RoadRules) {
        assert!(rules.tiles_per_turn >= 1, "a road gets on by a tile a turn");
        self.road_rules = Some(rules);
    }

    /// Set the most a nation holds of some resources, its buildings aside. See `register_unit_template`.
    pub fn set_storage(&mut self, storage: Storage) {
        self.storage = storage;
    }

    /// Open every nation a market, by the scenario's rules. See `register_unit_template`.
    pub fn set_market_rules(&mut self, rules: MarketRules) {
        if let Err(reason) = rules.check() {
            panic!("{reason}");
        }
        self.market_rules = Some(rules);
    }

    /// Set what there is to research, once every template is known: what a technology unlocks has to be
    /// among them. See `register_unit_template`.
    pub fn set_technologies(&mut self, technologies: Technologies) {
        for unlock in technologies.iter().flat_map(|it| &it.unlocks) {
            let known = match unlock {
                Unlock::Building { template, level } => self
                    .building_template(template)
                    .is_some_and(|template| template.level(*level).is_some()),
                Unlock::Unit { template } => self.unit_template(template).is_some(),
            };
            assert!(known, "a technology unlocks nothing there is: {unlock:?}");
        }
        self.technologies = technologies;
    }

    /// Set the scenario's figures for combat, and the seed of the playthrough, which attacks are drawn from.
    /// See `register_unit_template`.
    pub fn set_combat_rules(&mut self, rules: CombatRules, seed: GameSeed) {
        if let Err(reason) = rules.check() {
            panic!("{reason}");
        }
        self.combat_rules = Some((rules, seed));
    }

    /// Have units learn from what they do, by the scenario's rules, and its tiers make what they say of it. See
    /// `register_unit_template`.
    pub fn set_experience(&mut self, tiers: Tiers, rules: Box<dyn ExperienceRules>) {
        self.tiers = tiers;
        self.experience_rules = Some(rules);
    }

    /// Have raiders around, by the scenario's figures, and the seed of the playthrough, which the sites of their
    /// lairs are drawn from. Once every template is known. See `register_unit_template`.
    pub fn set_raider_rules(
        &mut self,
        rules: RaiderRules,
        pace: Box<dyn RaiderPace>,
        seed: GameSeed,
    ) {
        if let Err(reason) = rules.check(self) {
            panic!("{reason}");
        }
        self.raider_rules = Some((rules, pace, seed));
    }

    /// Add a nation before the game starts, with its fog record. Raiders know the whole land from the start.
    pub fn register_nation(&mut self, nation: Nation) -> NationId {
        let knows_the_land = nation.is_raiders();
        let id = self.nations.insert(nation);
        self.fog.register(id);
        if let Some(fog) = self.fog.of_mut(id).filter(|_| knows_the_land) {
            fog.explore_all();
        }
        self.supply.register(id);
        id
    }

    /// Place a unit while setting the world up, before any client is watching.
    ///
    /// Setup only, which is why it does not go through the mutation gate: nothing has a version to
    /// catch up from yet. Once the session is running, units are placed through `WorldMut`.
    pub fn place_unit(&mut self, unit: Unit) -> UnitId {
        self.units.insert(unit)
    }

    /// Lay a deposit in the ground, referenced by its tile. Setup only, like `place_unit`: deposits
    /// come from the planet's generation, before anything has a version to catch up from.
    pub fn place_deposit(&mut self, deposit: ResourceDeposit) -> DepositId {
        let position = self.shape.wrap(deposit.position());
        let id = self.deposits.insert(deposit);
        if let Some(tile) = position.and_then(|coords| self.map.tile_mut(&coords)) {
            tile.natural_mut().add_deposit(id);
        }
        id
    }

    /// Record how the world was generated. Setup only, like `register_nation`: the genesis never
    /// changes afterwards, so there is nothing for the journal to track.
    pub fn set_genesis(&mut self, genesis: WorldGenesis) {
        assert!(
            genesis.is_empty() || genesis.tiles_count() == self.tiles_count(),
            "one sphere per tile"
        );
        self.genesis = genesis;
    }
}

/// The gate every mutation of the world goes through.
///
/// Handing out `&mut World` directly would work exactly once: the first system that writes without
/// marking what it wrote leaves the client rendering a world that no longer exists.
#[derive(Debug)]
pub struct WorldMut<'a> {
    world: &'a mut World,
    changes: &'a mut TurnChanges,
}

impl<'a> WorldMut<'a> {
    pub fn new(world: &'a mut World, changes: &'a mut TurnChanges) -> Self {
        Self { world, changes }
    }

    /// Read-only view, for the validation a mutation needs before it commits to anything.
    pub fn world(&self) -> &World {
        self.world
    }

    /// Mark a tile as needing to be resent, without changing it: what a visibility change does.
    pub fn mark_tile(&mut self, coords: CubeCoords) {
        if let Some(index) = self.world.tile_index(coords) {
            self.changes.mark_tile(index);
        }
    }

    pub fn mark_tile_index(&mut self, index: TileIndex) {
        self.changes.mark_tile(index);
    }

    pub fn tile_mut(&mut self, coords: CubeCoords) -> Option<&mut HexMapTile> {
        let wrapped = self.world.shape.wrap(coords)?;
        let index = self.world.tile_index(wrapped)?;
        self.changes.mark_tile(index);
        self.world.map.tile_mut(&wrapped)
    }

    pub fn nation_mut(&mut self, id: NationId) -> Option<&mut Nation> {
        let nation = self.world.nations.get_mut(id)?;
        self.changes.mark_nation(id);
        Some(nation)
    }

    pub fn settlement_mut(&mut self, id: SettlementId) -> Option<&mut Settlement> {
        let settlement = self.world.settlements.get_mut(id)?;
        self.changes.mark_settlement(id);
        Some(settlement)
    }

    pub fn unit_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        let unit = self.world.units.get_mut(id)?;
        self.changes.mark_unit(id);
        Some(unit)
    }

    pub fn insert_unit(&mut self, unit: Unit) -> UnitId {
        let position = unit.position();
        let id = self.world.units.insert(unit);
        self.changes.mark_unit(id);
        self.mark_tile(position);
        id
    }

    /// Note that an attack was made: the next is drawn from another stream.
    pub fn count_attack(&mut self) {
        self.world.attacks_made += 1;
    }

    /// Note that a lair was founded or a settlement sacked: the next is drawn from another stream.
    pub fn count_raiders_draw(&mut self) {
        self.world.raiders_draws += 1;
    }

    pub fn remove_unit(&mut self, id: UnitId) -> Option<Unit> {
        let unit = self.world.units.remove(id)?;
        self.changes.mark_removed(EntityRef::Unit(id));
        self.mark_tile(unit.position());
        self.forget_incidents(unit.owner(), Subject::Unit(id));
        Some(unit)
    }

    /// Have an event happen no more, for anyone.
    pub fn withdraw_incident(&mut self, incident: SimulationID) {
        if let Some(book) = &mut self.world.incident_book {
            book.withdrawn.insert(incident);
        }
    }

    /// Let go of what was to happen to something a nation has no more.
    pub fn forget_incidents(&mut self, nation: NationId, subject: Subject) {
        let bereft = self.world.nations.get_mut(nation);
        if bereft.is_some_and(|nation| nation.incidents_mut().forget(subject)) {
            self.changes.mark_nation(nation);
        }
    }

    /// Add someone to a nation's leaders, with these traits and a name out of its culture. Nobody, if it
    /// is of none.
    ///
    /// Everyone who leads anything comes through here: what they are put in charge of is up to the caller.
    pub fn insert_leader(
        &mut self,
        nation: NationId,
        traits: Vec<SimulationID>,
    ) -> Option<LeaderId> {
        let world = &mut *self.world;
        let others = world.leaders.iter();
        let others: Vec<_> = others.map(|(_, other)| other.id_card().name()).collect();
        let names = &world.culture_of(nation)?.leaders;
        let id_card = names.draw(world.names_seed, world.leaders_named, &others)?;
        world.leaders_named += 1;
        Some(world.leaders.insert(Leader::new(id_card, traits)))
    }

    /// Put a settlement on the map, with a mayor to run it if the scenario has any.
    pub fn insert_settlement(&mut self, settlement: Settlement) -> SettlementId {
        let (position, owner) = (settlement.position(), settlement.owner());
        let id = self.world.settlements.insert(settlement);
        self.changes.mark_settlement(id);
        self.appoint_mayor(id, owner, RngPurpose::Mayor(id));
        if let Some(tile) = self.tile_mut(position) {
            tile.artificial_mut().set_settlement(Some(id));
            tile.artificial_mut().set_owner(Some(owner));
            // a settlement's land from now on, whatever becomes of the outpost that held it
            tile.artificial_mut().set_held_by(None);
        }
        if let Some(nation) = self.nation_mut(owner) {
            nation.add_settlement(id);
        }
        id
    }

    /// Have someone of its nation's take over a settlement: whoever ran it is gone.
    pub fn replace_mayor(&mut self, id: SettlementId) {
        let Some(settlement) = self.settlement_mut(id) else {
            return;
        };
        let (owner, former) = (settlement.owner(), settlement.leader());
        settlement.set_leader(None);
        self.appoint_mayor(id, owner, RngPurpose::Successor(self.world.leaders_named));
        if let Some(former) = former {
            self.world.leaders.remove(former);
        }
    }

    fn appoint_mayor(&mut self, id: SettlementId, owner: NationId, drawn: RngPurpose) {
        let Some((rules, seed)) = &self.world.mayor_rules else {
            return;
        };
        let traits = rules.draw_traits(*seed, drawn, self.world.traits.values());
        let mayor = self.insert_leader(owner, traits);
        if let Some(settlement) = self.world.settlements.get_mut(id) {
            settlement.set_leader(mayor);
        }
    }

    /// Say how many people a settlement has. They are one group, made the first time.
    pub fn set_population(&mut self, id: SettlementId, people: u32) {
        let Some(settlement) = self.world.settlements.get_mut(id) else {
            return;
        };
        self.changes.mark_settlement(id);
        match settlement.population().first() {
            Some(&group) => {
                if let Some(group) = self.world.population_groups.get_mut(group) {
                    group.set_size(people);
                }
            }
            None => {
                let group = PopulationGroup::new(id, people);
                settlement.add_population_group(self.world.population_groups.insert(group));
            }
        }
    }

    pub fn insert_building(&mut self, building: Building) -> BuildingId {
        let position = building.position();
        let id = self.world.buildings.insert(building);
        self.changes.mark_building(id);
        if let Some(tile) = self.tile_mut(position) {
            tile.artificial_mut().add_building(id);
        }
        id
    }

    /// Take a building off the map: its tile is free again, and so is the land it held away from any
    /// settlement.
    pub fn remove_building(&mut self, id: BuildingId) -> Option<Building> {
        let building = self.world.buildings.remove(id)?;
        self.changes.mark_removed(EntityRef::Building(id));
        if let Some(tile) = self.tile_mut(building.position()) {
            tile.artificial_mut().remove_building(id);
        }
        if building.settlement().is_none() {
            outposts::release_land(self, id, &building);
        }
        Some(building)
    }

    /// A building, to raise it, run its works or settle its turn. Marks it for the next delta.
    pub fn building_mut(&mut self, id: BuildingId) -> Option<&mut Building> {
        let building = self.world.buildings.get_mut(id)?;
        self.changes.mark_building(id);
        Some(building)
    }

    /// A deposit, to draw on it. Deposits travel with their tile, so it is the tile that is marked.
    pub fn deposit_mut(&mut self, id: DepositId) -> Option<&mut ResourceDeposit> {
        let position = self.world.deposits.get(id)?.position();
        if let Some(index) = self.world.tile_index(position) {
            self.changes.mark_tile(index);
        }
        self.world.deposits.get_mut(id)
    }

    /// The fog record of a nation, for the sighting pass.
    ///
    /// Visibility changes dirty their tiles through `mark_tile_index`, done by the caller: the fog
    /// record itself is not part of the world the client reads, the visibility buffer is.
    pub fn fog_mut(&mut self, nation: NationId) -> Option<&mut NationFog> {
        self.world.fog.of_mut(nation)
    }

    /// The nations' supply, for the logistics phase. Like the fog's, its changes are marked by the
    /// caller.
    pub fn supply_mut(&mut self) -> &mut SupplyMap {
        &mut self.world.supply
    }

    /// Advance to the next turn. Every nation is re-sent, since their per-turn figures moved.
    pub fn advance_turn(&mut self) -> GameTurnScalar {
        self.world.turn += 1;
        for id in self.world.nations.ids() {
            self.changes.mark_nation(id);
        }
        self.world.turn
    }

    pub fn set_active_nation(&mut self, nation: NationId) {
        self.world.active_nation = nation;
        self.changes.mark_nation(nation);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        game::journal::TurnChanges,
        hex_map::{
            HexMap, HexMapStorage, coordinates::OffsetCoords, shape::RectangularHexMapShape,
            tile::HexMapTile, vegetation::Vegetation,
        },
        simulation::{
            ids::{EntityIndex, NationId, SimulationID},
            military::{Unit, UnitTemplate},
            nations::Nation,
            people::names::{Culture, LeaderNames},
            resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceDeposit},
            strength::Recovery,
        },
    };

    use super::{World, WorldMut};

    #[test]
    fn test_a_placed_deposit_is_found_from_its_tile() {
        let mut world = build_test_world(6, 4);
        let at = OffsetCoords::new(2, 1).into();
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 340);
        let id = world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at,
            stock,
            800,
        ));

        assert_eq!(world.tile(at).unwrap().natural().deposits(), &[id]);
        let deposit = world.deposits().get(id).expect("in the store");
        assert_eq!(deposit.resources().quantity_of(Resource::Metals), 340);
        // and no other tile has heard of it
        let elsewhere = world
            .shape()
            .coords()
            .filter(|&coords| coords != at)
            .all(|coords| world.tile(coords).unwrap().natural().deposits().is_empty());
        assert!(elsewhere);
    }

    #[test]
    fn test_a_deposit_written_through_the_gate_marks_its_tile() {
        let mut world = build_test_world(6, 4);
        let at = OffsetCoords::new(2, 1).into();
        let mut stock = ResourceDataStorage::new();
        stock.replenish(Resource::Metals, 340);
        let id = world.place_deposit(ResourceDeposit::new(
            SimulationID::new_abstract_id("deposit_metals"),
            at,
            stock,
            800,
        ));

        let mut changes = crate::game::journal::TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let deposit = gate.deposit_mut(id).expect("in the store");
        deposit.resources_mut().consume(Resource::Metals, 40);

        let tile = world.tile_index(at).unwrap();
        assert_eq!(changes.tiles().collect::<Vec<_>>(), [tile], "only its tile");
        assert_eq!(
            world
                .deposits()
                .get(id)
                .unwrap()
                .resources()
                .quantity_of(Resource::Metals),
            300
        );
    }

    #[test]
    fn test_a_building_written_through_the_gate_is_marked() {
        use crate::simulation::{buildings::Building, ids::SettlementId};

        let mut world = build_test_world(6, 4);
        let mut changes = crate::game::journal::TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);
        let id = gate.insert_building(Building::order(
            SimulationID::new_abstract_id("mine"),
            NationId::from_index(0),
            SettlementId::from_index(0),
            OffsetCoords::new(1, 1).into(),
            1,
        ));

        let mut later = crate::game::journal::TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut later);
        assert!(gate.building_mut(id).expect("in the store").advance_works());
        assert_eq!(later.buildings().collect::<Vec<_>>(), [id]);
        assert_eq!(world.buildings().get(id).unwrap().level(), 1);
    }

    pub(crate) fn build_test_world(columns: i16, rows: i16) -> World {
        let shape = RectangularHexMapShape::new(columns, rows);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(100));
        }
        World::new(shape, HexMap::from_tiles(tiles))
    }

    /// Tiles at most `radius` hexes from the center, by the plain disc.
    fn disc(world: &World, center: OffsetCoords, radius: u32) -> Vec<u32> {
        world.tiles_within(center.into(), radius)
    }

    fn plant(world: &mut World, wooded: &[(i16, i16)]) {
        let mut vegetation = vec![Vegetation::None; world.tiles_count()];
        for &(col, row) in wooded {
            let index = world
                .tile_index(OffsetCoords::new(col, row).into())
                .unwrap();
            vegetation[index as usize] = Vegetation::Forest;
        }
        world.paint_vegetation(&vegetation);
    }

    #[test]
    fn test_sight_over_bare_ground_is_the_plain_disc() {
        let world = build_test_world(12, 9);
        let center = OffsetCoords::new(5, 4);
        for sight in 0..=3 {
            assert_eq!(
                world.tiles_in_sight(center.into(), sight),
                if sight == 0 {
                    disc(&world, center, 1)
                } else {
                    disc(&world, center, sight)
                },
                "sight {sight}: the neighbors are always in sight"
            );
        }
    }

    #[test]
    fn test_a_forest_hides_what_lies_past_it() {
        let mut world = build_test_world(12, 9);
        // a wooded tile two hexes east of the watcher, on its row
        plant(&mut world, &[(7, 4)]);
        let seen = world.tiles_in_sight(OffsetCoords::new(5, 4).into(), 3);
        let index = |col, row| {
            world
                .tile_index(OffsetCoords::new(col, row).into())
                .unwrap()
        };
        assert!(seen.contains(&index(7, 4)), "the edge of the forest");
        assert!(!seen.contains(&index(8, 4)), "right behind it");
        assert!(seen.contains(&index(2, 4)), "the open side, as far as ever");
    }

    #[test]
    fn test_a_watcher_in_a_forest_sees_a_step_less() {
        let mut world = build_test_world(12, 9);
        plant(&mut world, &[(5, 4)]);
        let center = OffsetCoords::new(5, 4);
        assert_eq!(
            world.tiles_in_sight(center.into(), 2),
            disc(&world, center, 1)
        );
        assert_eq!(
            world.tiles_in_sight(center.into(), 1),
            disc(&world, center, 1),
            "but always its neighbors"
        );
    }

    #[test]
    fn test_paint_vegetation_reads_back_per_tile() {
        let mut world = build_test_world(4, 3);
        plant(&mut world, &[(1, 1)]);
        let wooded: Vec<bool> = world
            .shape()
            .coords()
            .map(|coords| {
                world
                    .tile(coords)
                    .unwrap()
                    .natural()
                    .vegetation()
                    .is_forest()
            })
            .collect();
        assert_eq!(wooded.iter().filter(|&&w| w).count(), 1);
        assert!(wooded[5]);
    }

    #[test]
    fn test_tile_index_round_trip_and_wrapping() {
        let world = build_test_world(6, 4);
        for (index, coords) in world.shape().coords().enumerate() {
            assert_eq!(world.tile_index(coords), Some(index as u32));
            assert_eq!(world.tile_coords(index as u32), Some(coords));
        }
        assert_eq!(world.tile_coords(24), None);

        // east-west wrapping: one past the last column is the first one
        let east_of_last = OffsetCoords::new(6, 2).into();
        assert_eq!(
            world.tile_index(east_of_last),
            world.tile_index(OffsetCoords::new(0, 2).into())
        );
        // but there is nothing beyond the poles
        assert_eq!(world.tile_index(OffsetCoords::new(0, 4).into()), None);
    }

    #[test]
    fn test_a_leader_is_named_out_of_their_nations_culture_whatever_they_lead() {
        let named = SimulationID::new_abstract_id;
        let shape = RectangularHexMapShape::new(2, 2);
        let mut world = World::new(shape, HexMap::from_tiles(HexMapStorage::new()));
        let culture = |id: &str, last: [&str; 2]| Culture {
            id: named(id),
            places: vec!["Landfall".to_string()],
            leaders: LeaderNames {
                women: vec!["Ada".to_string()],
                men: vec!["Bo".to_string()],
                last: last.map(str::to_string).to_vec(),
            },
        };
        world.set_cultures(
            [
                culture("settlers", ["Reyes", "Sato"]),
                culture("islanders", ["Kealoha", "Mahoe"]),
            ],
            7,
        );
        let [settlers, islanders, nobodys] =
            [Some("settlers"), Some("islanders"), None].map(|culture| {
                let mut nation = Nation::new(named("nation"), "Nation".to_string());
                nation.set_culture(culture.map(named));
                world.register_nation(nation)
            });
        let mut changes = TurnChanges::new();
        let mut gate = WorldMut::new(&mut world, &mut changes);

        // in charge of nothing yet, as a general would be before a headquarters is found for them
        let trait_of_theirs = vec![named("bold")];
        let first = gate
            .insert_leader(settlers, trait_of_theirs.clone())
            .expect("named");
        let second = gate.insert_leader(settlers, Vec::new()).expect("named");
        let abroad = gate.insert_leader(islanders, Vec::new()).expect("named");
        assert_eq!(gate.insert_leader(nobodys, Vec::new()), None);

        let leaders = world.leaders();
        assert_eq!(leaders.get(first).unwrap().traits(), trait_of_theirs);
        let numbers = [first, second, abroad].map(|id| leaders.get(id).unwrap().id_card().number());
        assert_eq!(numbers, [0, 1, 2], "whichever nation they are of");
        let last = |id| leaders.get(id).unwrap().id_card().name().last();
        let mut own = [last(first), last(second)];
        own.sort_unstable();
        assert_eq!(own, ["Reyes", "Sato"], "one each");
        assert!(["Kealoha", "Mahoe"].contains(&last(abroad)));
    }

    #[test]
    fn test_every_mutation_marks_what_it_touched() {
        let mut world = build_test_world(6, 4);
        let nation = world.register_nation(Nation::new(
            SimulationID::new_abstract_id("test_nation"),
            "Test".to_string(),
        ));
        let mut changes = TurnChanges::new();
        let mut world_mut = WorldMut::new(&mut world, &mut changes);

        let position = OffsetCoords::new(2, 1).into();
        let infantry = UnitTemplate::new(
            SimulationID::new_abstract_id("infantry"),
            "infantry".to_string(),
            2,
            2,
            4,
            Recovery::All,
        );
        let unit = world_mut.insert_unit(Unit::recruit(&infantry, nation, position));
        world_mut
            .tile_mut(OffsetCoords::new(3, 1).into())
            .unwrap()
            .artificial_mut()
            .set_owner(Some(NationId::from_index(0)));

        assert_eq!(changes.units().collect::<Vec<_>>(), vec![unit]);
        assert_eq!(changes.tiles().collect::<Vec<_>>(), vec![8, 9]);
    }
}

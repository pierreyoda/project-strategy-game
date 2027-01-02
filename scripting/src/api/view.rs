//! What a nation knows, as its script sees it.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use rhai::{Array, Dynamic, Engine, FLOAT, INT, ImmutableString, Map};

use asterra_ai::{board::Board, sightings::Sightings, tile_map::TileMap};
use asterra_core::{
    game::{ai::NationView, state::TileIndex},
    hex_map::{
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
        vegetation::Vegetation,
    },
    simulation::{
        buildings::{BuildingFigures, BuildingTemplate},
        combat::{Attacked, Chance, Forecast, Shortage},
        conquest::{LostSettlement, PrizeOf},
        districts::DistrictTerms,
        economy::{ConstructionCosts, MaintenanceCosts},
        effects::{Effects, Figure, Flow},
        experience::{Tiers, is_dug_in},
        fog::TileVisibility,
        ids::{BuildingId, DepositId, EntityIndex, NationId, SettlementId, SimulationID, UnitId},
        incidents::Subject,
        market::{Market, Quote},
        memory::Memory,
        military::{Recruitment, Unit},
        movement::{self, Reachable},
        outposts::OutpostLevel,
        people::rules::{Need, Outlook},
        power::Grid,
        raiders::{
            LairLevel,
            lairs::{LAIR_GROUND, Lair},
            raids::{Leave, RaidAhead},
        },
        recruiting::Replacement,
        research::{Research, Technologies, Technology, Unlock},
        resources::{Resource, ResourceQuantity},
        roads::{
            self, Exits,
            planning::{RoadPlan, RoadSurvey},
        },
        settlements::{Settlement, SettlementLevel, SettlementStage},
        storage::Storage,
        strength::Strength,
    },
};

use super::{
    ScriptResult,
    board::ScriptBoard,
    common::lots_from,
    coords, entity_id,
    events::waiting::{WaitingEvent, events_of},
    experience::{tier_figures, tier_id},
    memory::remembered,
    tile_map::{ScriptTileMap, figure, tiles_from},
};

/// What one nation knows, taken at the start of its `plan`, or as its alerts are raised.
///
/// Owned rather than a borrow of `NationView`, because a value a script holds has to be `'static`;
/// and only ever built from a `NationView`, so it cannot know more than the nation does. A shared
/// handle, so that a script passing it to its own functions copies nothing.
#[derive(Clone, Debug)]
pub struct ScriptView(Rc<Knowledge>);

#[derive(Debug)]
struct Knowledge {
    turn: INT,
    /// How many times it was planned for this turn, this one included.
    step: INT,
    nation: NationId,
    shape: RectangularHexMapShape,
    /// The map as it knows it; `None` for a script that is not shown it.
    ground: Option<Ground>,
    /// Every unit of the nation: a controller plays a whole nation, for now. One playing only part
    /// of a human nation will be shown the units in its charge, and its orders for any other
    /// refused by the host.
    units: Vec<OwnUnit>,
    settlements: Vec<OwnSettlement>,
    /// What came of the attacks on its units since its last turn.
    units_attacked: Vec<AttackedUnit>,
    foreign_units: Vec<ForeignUnit>,
    /// What the nation has too, in someone else's charge.
    fellow_units: Vec<ForeignUnit>,
    fellow_settlements: Vec<ForeignSettlement>,
    /// Which script it is for, as errors call it.
    shown_to: &'static str,
    /// What it asked to remember; `None` for a script that remembers nothing.
    memory: Option<Memory>,
    /// What the nation saw of the others since the game began; `None` for a script that is not shown it.
    seen: Option<Seen>,
    /// The settlements of the others on ground it explored, whoever has them now, and their outposts.
    foreign_settlements: Vec<ForeignSettlement>,
    foreign_outposts: Vec<ForeignOutpost>,
    /// The settlements it lost since its last turn.
    settlements_lost: Vec<LostSettlement>,
    /// What happened to it that it has yet to answer.
    events: Vec<WaitingEvent>,
    /// The deposits it knows of, by tile index: the richer, on a tile that holds two.
    deposits: BTreeMap<usize, KnownDeposit>,
    /// Its own buildings that belong to a settlement, its works under way included.
    buildings: Vec<OwnBuilding>,
    /// Its outposts, likewise.
    outposts: Vec<OwnBuilding>,
    /// What stands beside its outposts, likewise.
    outbuildings: Vec<OwnBuilding>,
    /// The roads it is laying, in the order it asked for them.
    road_works: Vec<OwnRoadWorks>,
    /// What its next outpost costs on top of its template's price; `None` when it cannot have one.
    outpost_surcharge: Option<ConstructionCosts>,
    /// The game's building templates: its rules, every nation's to know. Those of outposts apart, and those
    /// of what stands beside one.
    templates: Vec<TemplateData>,
    outpost_templates: Vec<TemplateData>,
    outbuilding_templates: Vec<TemplateData>,
    unit_templates: Vec<UnitTemplateData>,
    /// The tiers units go through.
    tiers: Tiers,
    /// What becomes of its units out of supply; `None` in a game without combat.
    shortage: Option<Shortage>,
    /// The raids there are against it.
    /// With what the raiders of each are called, and defined as.
    raids: Vec<(RaidAhead, [String; 2])>,
    /// The raiders that leave it alone, with what they are defined as, and for how many turns still.
    truces: Vec<(NationId, String, INT)>,
    /// What it has and knows as a side of raiders; `None` for any other nation.
    raiders: Option<Raiders>,
    /// What it holds, by resource.
    stockpile: BTreeMap<Resource, ResourceQuantity>,
    /// The most it can hold, of those there is only so much room for.
    storage: Storage,
    /// The market as it has it, if there is one.
    market: Option<Market>,
    /// What there is to research, what it knows of it, and the points its next turn gives.
    technologies: Technologies,
    research: Research,
    research_points: Figure,
    /// What each stockpile changes by next turn, buildings' production and upkeep included: the
    /// figure its player is shown. Only those that change.
    income: BTreeMap<Resource, i64>,
    /// What its electricity comes to next turn, which is no stockpile and no part of `income`.
    power: Grid,
}

/// What a side of raiders has, and knows of what there is to raid.
#[derive(Debug)]
struct Raiders {
    /// The definition of its nation.
    side: ImmutableString,
    lairs: Vec<OwnLair>,
    marks: Vec<KnownMark>,
    /// The nations it was paid to leave alone.
    paid_by: Vec<NationId>,
}

#[derive(Debug)]
struct OwnLair {
    id: BuildingId,
    tile: CubeCoords,
    level: u8,
    lair: Lair,
    /// What its level is for its raiders.
    figures: LairLevel,
    /// What it raises at its level, by the strength each takes.
    raises: Vec<(ImmutableString, u32)>,
}

#[derive(Debug)]
struct KnownMark {
    tile: CubeCoords,
    of: PrizeOf,
    owner: NationId,
    open: bool,
    people: u32,
    industry: u32,
    riches: u32,
    guards: Vec<ForeignUnit>,
}

/// What a nation saw of the others, from one `plan` to the next.
#[derive(Debug)]
struct Seen {
    /// The units of others the nation saw, as each was the last time.
    sightings: Vec<SeenUnit>,
    /// How many turns ago it last had each tile in sight.
    turns_unseen: TileMap,
}

#[derive(Debug)]
struct SeenUnit {
    unit: ForeignUnit,
    /// How long ago that was: none for those in sight.
    turns_ago: INT,
    in_sight: bool,
    has_left: bool,
}

/// What a nation knows tile by tile, which takes walking the whole map to gather.
#[derive(Debug)]
struct Ground {
    /// Per tile, row-major.
    visibility: Vec<TileVisibility>,
    /// Per tile, row-major; `None` where the nation has never looked.
    terrain: Vec<Option<TerrainKind>>,
    /// Per tile, row-major; `None` where the nation has never looked.
    vegetation: Vec<Option<Vegetation>>,
    /// Per tile, row-major: whose land it is, as far as the nation knows.
    owners: Vec<Option<NationId>>,
    /// Per tile, row-major: whether the nation's supply reaches it.
    supplied: Vec<bool>,
    /// Per tile, row-major: the roads out of it, none where the nation has never looked.
    exits: Vec<Exits>,
    /// Where it can lay roads, by the rules its order will be judged by; `None` when the scenario has none.
    roads: Option<RoadSurvey>,
    /// Where each unit that can still move can get to, by the rules its order will be judged by.
    ///
    /// Computed up front, since nothing is left to compute it from once the view is handed over;
    /// and only for the units that have somewhere to go.
    reachable: BTreeMap<UnitId, Reachable>,
    /// What each unit attacking each enemy it could comes to, likewise.
    forecasts: BTreeMap<(UnitId, UnitId), Forecast>,
    /// The field its units are on, to play orders out on.
    board: ScriptBoard,
    /// The tiles the nation owns.
    territory: Vec<CubeCoords>,
    /// The tiles it can place an outpost on, by the rules its order will be judged by.
    outpost_sites: Vec<CubeCoords>,
    /// Those it can place each building that goes with an outpost on, likewise, by its template's ID.
    outbuilding_sites: BTreeMap<ImmutableString, Vec<CubeCoords>>,
}

impl Ground {
    fn new(view: &NationView<'_>) -> Self {
        let shape = view.shape();
        let (visibility, terrain) = shape
            .coords()
            .map(|coords| (view.visibility(coords), view.terrain(coords)))
            .unzip();
        Self {
            visibility,
            terrain,
            vegetation: shape
                .coords()
                .map(|coords| view.vegetation(coords))
                .collect(),
            owners: shape.coords().map(|coords| view.owner(coords)).collect(),
            supplied: shape.coords().map(|coords| view.supplied(coords)).collect(),
            exits: shape.coords().map(|coords| view.exits(coords)).collect(),
            roads: view.road_survey(),
            reachable: view
                .own_units()
                .filter(|(_, unit)| unit.movement_left() > 0)
                .filter_map(|(id, _)| Some((id, view.reachable(id)?)))
                .collect(),
            forecasts: view
                .own_units()
                .flat_map(|(unit, _)| {
                    let told = view.targets_of(unit).into_iter();
                    told.filter_map(move |(target, told)| Some(((unit, target), told.ok()?)))
                })
                .collect(),
            board: ScriptBoard::new(Board::new(view.theatre())),
            territory: view.territory().collect(),
            // supply first: it leaves few tiles to look into
            outpost_sites: shape
                .coords()
                .filter(|&coords| view.supplied(coords) && view.takes_outpost(coords))
                .collect(),
            outbuilding_sites: view
                .building_templates()
                .filter(|(_, template)| template.stands_beside().is_some())
                .map(|(id, template)| (template_name(id), view.sites_beside(template)))
                .collect(),
        }
    }
}

#[derive(Debug)]
struct KnownDeposit {
    id: DepositId,
    tile: CubeCoords,
    resource: Resource,
    level: u8,
    stock: ResourceQuantity,
    recharge: ResourceQuantity,
}

#[derive(Debug)]
struct OwnBuilding {
    id: BuildingId,
    tile: CubeCoords,
    /// The one it belongs to; `None` for an outpost, and what stands beside one.
    settlement: Option<SettlementId>,
    /// The outpost it stands beside, if it does.
    beside: Option<BuildingId>,
    template: ImmutableString,
    level: u8,
    halted: bool,
    switched_off: bool,
    /// Out of supply, or on land that is: it does nothing, and its works wait.
    cut_off: bool,
    /// Turns left, and in all.
    works: Option<(u16, u16)>,
}

#[derive(Debug)]
struct OwnRoadWorks {
    /// What is left to lay, from the tile it has reached.
    path: Vec<CubeCoords>,
    /// Turns left, and in all.
    turns: (u16, u16),
}

#[derive(Debug)]
struct TemplateData {
    id: ImmutableString,
    kind: ImmutableString,
    deposit: Option<Resource>,
    /// The template of the outposts it goes with, if it does.
    beside: Option<ImmutableString>,
    levels: Vec<LevelData>,
    /// The highest of them its nation can have: 0 when it cannot build one.
    unlocked: u8,
}

#[derive(Debug)]
struct LevelData {
    /// What it comes to.
    figures: BuildingFigures,
    /// What it has room for, which nothing moves.
    stores: Storage,
}

impl TemplateData {
    /// A template as a settlement under `effects` has it, or as all of its nation does.
    fn new(
        id: &SimulationID,
        template: &BuildingTemplate,
        effects: &Effects,
        unlocked: u8,
    ) -> Self {
        Self {
            id: template_name(id),
            kind: template.r#type().into(),
            deposit: template.deposit(),
            beside: template.stands_beside().map(template_name),
            levels: template
                .levels()
                .iter()
                .map(|level| LevelData {
                    figures: level.under(effects),
                    stores: level.stores.clone(),
                })
                .collect(),
            unlocked,
        }
    }
}

#[derive(Debug)]
struct UnitTemplateData {
    id: ImmutableString,
    kind: ImmutableString,
    movement: u8,
    sight: u8,
    companies: u8,
    /// What each of its companies counts for, when it attacks and when it is attacked.
    attack: u8,
    defence: u8,
    armored: bool,
    climbs: bool,
    upkeep: MaintenanceCosts,
    /// What raising one asks; `None` for one no settlement raises.
    raised: Option<Recruitment>,
    /// Whether its nation knows what it takes to raise one.
    unlocked: bool,
    /// What its nation has back of one it disbands.
    disbanded: ConstructionCosts,
}

#[derive(Debug)]
struct OwnUnit {
    id: UnitId,
    tile: CubeCoords,
    template: ImmutableString,
    /// In half points, like every cost here: see `movement::POINT`.
    movement_left: u8,
    strength: Strength,
    experience: u32,
    /// The ID of its tier.
    tier: ImmutableString,
    has_attacked: bool,
    dug_in: bool,
    /// Counting the last one that began.
    turns_unsupplied: u8,
    unpaid: bool,
    /// What replacing one of the companies it lost takes; `None` when it cannot be.
    replacement: Option<Replacement>,
    /// For a raider: the lair it is of, and what it is free to do.
    lair: Option<(BuildingId, Leave)>,
}

#[derive(Debug)]
struct AttackedUnit {
    kind: ImmutableString,
    tile: CubeCoords,
    came_to: Attacked,
}

#[derive(Debug)]
struct OwnSettlement {
    id: SettlementId,
    tile: CubeCoords,
    name: ImmutableString,
    stage: SettlementStage,
    /// What it has at its stage.
    level: SettlementLevel,
    /// The stage it is raised to next, what that takes and what it then has; `None` past the last.
    next_level: Option<(SettlementStage, SettlementLevel)>,
    /// Turns left, and in all, while it is being raised.
    works: Option<(u16, u16)>,
    /// The unit it is raising, by its template's ID, with the turns left, and in all.
    raising: Option<(ImmutableString, (u16, u16))>,
    /// The people it can raise units out of; `None` when its level raises none.
    recruits: Option<u32>,
    /// What becomes of its people next turn: the figures its player is shown.
    outlook: Option<Outlook>,
    districts: Vec<OwnDistrict>,
    /// The most it can have, with its level and its people, and the people it takes for one more:
    /// `None` when that takes its next level.
    most_districts: u8,
    more_districts_at: Option<u32>,
    /// Where its next one could go, whatever its terms.
    district_sites: Vec<CubeCoords>,
    /// What its next district costs and takes; `None` when it cannot have one.
    district_terms: Option<DistrictTerms>,
    /// The people each of its districts houses.
    district_housing: u32,
    /// Who runs it, if anyone does.
    mayor: Option<OwnMayor>,
    /// The templates it can build from, as it has them.
    templates: Vec<TemplateData>,
}

#[derive(Debug)]
struct OwnMayor {
    name: ImmutableString,
    /// By their IDs.
    traits: Vec<ImmutableString>,
}

#[derive(Debug)]
struct OwnDistrict {
    tile: CubeCoords,
    /// Turns left, and in all, while it is being laid out.
    works: Option<(u16, u16)>,
}

#[derive(Debug)]
struct ForeignSettlement {
    id: SettlementId,
    tile: CubeCoords,
    owner: NationId,
    name: ImmutableString,
    stage: SettlementStage,
}

#[derive(Debug)]
struct ForeignOutpost {
    id: BuildingId,
    tile: CubeCoords,
    owner: NationId,
    template: ImmutableString,
    /// 0 while it is being built.
    level: u8,
    /// Whether raiders live there.
    is_lair: bool,
}

#[derive(Debug)]
struct ForeignUnit {
    id: UnitId,
    tile: CubeCoords,
    owner: NationId,
    template: ImmutableString,
    /// What the nation's own units would show: a unit in sight is seen whole.
    strength: Strength,
    /// The ID of its tier: how close it is to the next is its nation's to know.
    tier: ImmutableString,
    /// Whether it is a raider.
    is_raider: bool,
}

impl ScriptView {
    /// Everything the nation knows, for a script that plays for it.
    pub fn new(view: &NationView<'_>, memory: &Memory, sightings: &Sightings) -> Self {
        let turns_unseen = sightings.turns_unseen(view.shape(), view.turn());
        let sightings = sightings.iter().map(|(id, seen)| SeenUnit {
            unit: ForeignUnit {
                id,
                tile: seen.tile,
                owner: seen.owner,
                template: template_name(&seen.template),
                strength: seen.strength,
                tier: tier_id(view.tiers(), seen.experience),
                is_raider: view.are_raiders(seen.owner),
            },
            turns_ago: INT::from(view.turn()) - INT::from(seen.turn),
            in_sight: seen.in_sight,
            has_left: seen.has_left,
        });
        let seen = Seen {
            sightings: sightings.collect(),
            turns_unseen,
        };
        let memory = Some(memory.clone());
        Self::with(
            view,
            "an AI script",
            Some(Ground::new(view)),
            memory,
            Some(seen),
        )
    }

    /// What the nation has, and what its events remember: without the map, for a scenario's events to be asked when
    /// they come.
    pub fn for_events(view: &NationView<'_>) -> Self {
        let memory = view.events_memory().cloned();
        Self::with(
            view,
            "an event",
            None,
            Some(memory.unwrap_or_default()),
            None,
        )
    }

    /// Something an event is about, as `settlements` or `units` lists it: nothing for the nation as a whole.
    pub fn subject(&self, subject: Subject) -> Option<Dynamic> {
        match subject {
            Subject::Nation => None,
            Subject::Settlement(id) => {
                let settlement = self.0.settlements.iter().find(|own| own.id == id);
                settlement.map(OwnSettlement::to_dynamic)
            }
            Subject::Unit(id) => {
                let unit = self.0.units.iter().find(|own| own.id == id);
                unit.map(OwnUnit::to_dynamic)
            }
        }
    }

    /// What the nation has, without the map: for a script that runs after every order, which gathering
    /// what is known of each tile would slow down for nothing.
    pub fn without_ground(view: &NationView<'_>) -> Self {
        Self::with(view, "an alerts script", None, None, None)
    }

    fn with(
        view: &NationView<'_>,
        shown_to: &'static str,
        ground: Option<Ground>,
        memory: Option<Memory>,
        seen: Option<Seen>,
    ) -> Self {
        let shape = view.shape();
        let theatre = view.theatre();
        let units: Vec<OwnUnit> = view
            .own_units()
            .map(|(id, unit)| OwnUnit {
                id,
                tile: unit.position(),
                template: template_name(unit.template()),
                movement_left: unit.movement_left(),
                strength: unit.strength(),
                experience: unit.experience(),
                tier: tier_id(view.tiers(), unit.experience()),
                has_attacked: unit.has_attacked(),
                dug_in: is_dug_in(&theatre, unit),
                turns_unsupplied: unit.turns_unsupplied(),
                unpaid: unit.unpaid(),
                replacement: view.replacement_for(id),
                lair: unit.home().zip(view.leave_of(id)),
            })
            .collect();
        let types: BTreeMap<&SimulationID, &str> = view
            .unit_templates()
            .map(|(id, template)| (id, template.r#type()))
            .collect();
        let units_attacked = view
            .units_attacked()
            .iter()
            .map(|attacked| AttackedUnit {
                kind: types.get(&attacked.template).copied().unwrap_or("").into(),
                tile: coords_in(shape, attacked.tile),
                came_to: attacked.clone(),
            })
            .collect();
        let mut forecast = view.forecast();
        let mut outlooks: BTreeMap<SettlementId, Outlook> = std::mem::take(&mut forecast.people)
            .into_iter()
            .map(|outlook| (outlook.settlement, outlook))
            .collect();
        let templates_under = |effects: &Effects, which: fn(&BuildingTemplate) -> bool| {
            let templates = view.building_templates();
            templates
                .filter(|(_, template)| which(template))
                .map(|(id, template)| {
                    let unlocked = view.unlocked_level(template);
                    TemplateData::new(id, template, effects, unlocked)
                })
                .collect()
        };
        // its districts' terms are worked out by the scenario's script here, before the AI's runs:
        // the engine runs one script at a time
        let settlements = view
            .own_settlements()
            .map(|(id, settlement)| {
                let level = view.settlement_level(id).unwrap_or_default();
                let outlook = outlooks.remove(&id);
                let people = outlook.as_ref().map_or(0, |outlook| outlook.people);
                OwnSettlement {
                    id,
                    tile: settlement.position(),
                    name: settlement.name().into(),
                    stage: settlement.stage(),
                    next_level: view.next_settlement_level(id),
                    mayor: view.mayor_of(id).map(|mayor| OwnMayor {
                        name: mayor.id_card().name().to_string().into(),
                        traits: mayor.traits().iter().map(template_name).collect(),
                    }),
                    templates: templates_under(&view.effects_on(id), BuildingTemplate::is_settled),
                    district_housing: view.district_housing(id),
                    works: settlement
                        .works()
                        .map(|works| (works.turns_left(), works.turns_total())),
                    raising: settlement.raising().map(|raising| {
                        let works = raising.works();
                        let turns = (works.turns_left(), works.turns_total());
                        (template_name(raising.template()), turns)
                    }),
                    recruits: view.recruits_in(id),
                    outlook,
                    districts: view
                        .districts_of(id)
                        .into_iter()
                        .map(|(tile, district)| OwnDistrict {
                            tile,
                            works: district
                                .works()
                                .map(|works| (works.turns_left(), works.turns_total())),
                        })
                        .collect(),
                    most_districts: level.districts_with(people),
                    more_districts_at: level.people_for_more_districts(people),
                    district_sites: view.district_sites(id),
                    district_terms: view.district_terms(id).and_then(Result::ok),
                    level,
                }
            })
            .collect();
        let shown = |(id, unit): (UnitId, &Unit)| ForeignUnit::new(view, id, unit);
        let foreign_units = view.visible_foreign_units().map(shown).collect();
        let fellow_units = view.fellow_units().map(shown).collect();
        let foreign_settlements = view.known_foreign_settlements();
        let foreign_settlements = foreign_settlements.map(ForeignSettlement::new).collect();
        let fellow_settlements = view.fellow_settlements();
        let fellow_settlements = fellow_settlements.map(ForeignSettlement::new).collect();
        let foreign_outposts = view
            .known_foreign_outposts()
            .map(|(id, outpost)| ForeignOutpost {
                id,
                tile: outpost.position(),
                owner: outpost.owner(),
                template: template_name(outpost.template()),
                level: outpost.level(),
                is_lair: outpost.as_lair().is_some(),
            })
            .collect();

        let mut deposits = BTreeMap::new();
        for (id, deposit) in view.known_deposits() {
            let (Some(index), Some(resource)) =
                (index_in(shape, deposit.position()), deposit.resource())
            else {
                continue;
            };
            let data = deposit.resources().get(&resource);
            let known = KnownDeposit {
                id,
                tile: deposit.position(),
                resource,
                level: deposit.level(),
                stock: data.map_or(0, |data| data.quantity()),
                recharge: data.and_then(|data| data.income()).unwrap_or(0),
            };
            let richer = deposits
                .get(&index)
                .is_none_or(|kept: &KnownDeposit| known.level > kept.level);
            if richer {
                deposits.insert(index, known);
            }
        }
        let cut_off: BTreeSet<BuildingId> = forecast.cut_off.into_iter().collect();
        let (buildings, apart): (Vec<_>, Vec<_>) = view
            .own_buildings()
            .map(|(id, building)| OwnBuilding {
                id,
                tile: building.position(),
                settlement: building.settlement(),
                beside: building.host(),
                template: template_name(building.template()),
                level: building.level(),
                halted: building.halted(),
                switched_off: building.switched_off(),
                cut_off: cut_off.contains(&id),
                works: building
                    .works()
                    .map(|works| (works.turns_left(), works.turns_total())),
            })
            .partition(|building| building.settlement.is_some());
        let (outbuildings, outposts) = apart
            .into_iter()
            .partition(|building| building.beside.is_some());
        let effects = view.effects_across();
        let templates_of = |which| templates_under(&effects, which);
        let stockpile = view
            .stockpile()
            .map(|held| {
                held.iter()
                    .map(|(&resource, data)| (resource, data.quantity()))
                    .collect()
            })
            .unwrap_or_default();
        let income = forecast
            .stocks
            .into_iter()
            .map(|(resource, forecast)| {
                let change = i64::from(forecast.gained) - i64::from(forecast.spent);
                (resource, change)
            })
            .filter(|&(_, change)| change != 0)
            .collect();

        Self(Rc::new(Knowledge {
            turn: INT::from(view.turn()),
            step: INT::from(view.step()),
            nation: view.nation(),
            shape,
            ground,
            units,
            settlements,
            units_attacked,
            foreign_units,
            fellow_units,
            fellow_settlements,
            events: events_of(view),
            shown_to,
            memory,
            seen,
            foreign_settlements,
            foreign_outposts,
            settlements_lost: view.settlements_lost().cloned().collect(),
            deposits,
            buildings,
            outposts,
            outbuildings,
            road_works: view
                .road_works()
                .into_iter()
                .map(|(works, turns_left)| OwnRoadWorks {
                    path: works.path().to_vec(),
                    turns: (turns_left, works.turns_total()),
                })
                .collect(),
            outpost_surcharge: view.outpost_surcharge().ok(),
            templates: templates_of(BuildingTemplate::is_settled),
            outpost_templates: templates_of(BuildingTemplate::is_outpost),
            outbuilding_templates: templates_of(|template| template.stands_beside().is_some()),
            shortage: view.shortage(),
            raids: view
                .raids_on_us()
                .map(|raid| {
                    let name = view.name_of(raid.from);
                    let kind = view.definition_of(raid.from).unwrap_or_default();
                    (raid, [name, kind].map(str::to_string))
                })
                .collect(),
            truces: view
                .truces()
                .filter_map(|(raiders, turns)| {
                    let kind = view.definition_of(raiders)?.to_string();
                    Some((raiders, kind, turns.into()))
                })
                .collect(),
            raiders: Raiders::new(view),
            tiers: view.tiers().clone(),
            unit_templates: view
                .unit_templates()
                .map(|(id, template)| UnitTemplateData {
                    id: template_name(id),
                    kind: template.r#type().into(),
                    movement: template.movement(),
                    sight: template.sight(),
                    companies: template.companies(),
                    attack: template.attack(),
                    defence: template.defence(),
                    armored: template.is_armored(),
                    climbs: template.climbs(),
                    upkeep: template.upkeep().clone(),
                    raised: template.recruitment().cloned(),
                    unlocked: view.unlocks_unit(id),
                    disbanded: template.returned().clone(),
                })
                .collect(),
            stockpile,
            storage: view.storage(),
            market: view.market(),
            technologies: view.technologies().clone(),
            research: view.research().cloned().unwrap_or_default(),
            research_points: forecast.research,
            income,
            power: forecast.grid,
        }))
    }
}

impl Raiders {
    fn new(view: &NationView<'_>) -> Option<Self> {
        let side = view.raider_side()?;
        let shape = view.shape();
        let lairs = view.own_lairs().filter_map(|(id, building, figures)| {
            let raises = side.units.iter();
            let raises = raises.filter(|(_, price)| price.level <= building.level());
            Some(OwnLair {
                id,
                tile: building.position(),
                level: building.level(),
                lair: building.as_lair()?.clone(),
                figures: figures.clone(),
                raises: raises
                    .map(|(raider, price)| (template_name(raider), price.strength))
                    .collect(),
            })
        });
        let marks = view.marks().into_iter().map(|mark| KnownMark {
            tile: coords_in(shape, mark.tile),
            of: mark.of,
            owner: mark.owner,
            open: mark.open,
            people: mark.people,
            industry: mark.industry,
            riches: mark.riches,
            guards: mark
                .guards
                .iter()
                .map(|&(id, unit)| ForeignUnit::new(view, id, unit))
                .collect(),
        });
        Some(Self {
            side: view.own_definition()?.into(),
            lairs: lairs.collect(),
            marks: marks.collect(),
            paid_by: view.paid_by(),
        })
    }
}

/// Row-major index of a tile, like `World::tile_index`: wrapped east-west, `None` past a pole.
fn index_in(shape: RectangularHexMapShape, coords: CubeCoords) -> Option<usize> {
    let offset = OffsetCoords::from(shape.wrap(coords)?);
    Some(offset.row() as usize * shape.columns() as usize + offset.col() as usize)
}

/// Coordinates of a tile from its row-major index, like `World::tile_coords`.
fn coords_in(shape: RectangularHexMapShape, index: TileIndex) -> CubeCoords {
    let columns = shape.columns() as u32;
    OffsetCoords::new((index % columns) as i16, (index / columns) as i16).into()
}

impl Knowledge {
    fn index(&self, coords: CubeCoords) -> Option<usize> {
        index_in(self.shape, coords)
    }

    fn coords(&self, index: TileIndex) -> CubeCoords {
        coords_in(self.shape, index)
    }

    /// The map, or why there is none to ask about.
    fn ground(&self) -> ScriptResult<&Ground> {
        self.ground.as_ref().ok_or_else(|| {
            format!(
                "{} is not shown the map: what is on a tile, supply, land and where units can go are for an AI \
                 script to ask",
                self.shown_to
            )
            .into()
        })
    }

    /// What the script asked to remember, or why nothing is.
    fn memory(&self) -> ScriptResult<&Memory> {
        self.memory.as_ref().ok_or_else(|| {
            let shown_to = self.shown_to;
            format!("{shown_to} remembers nothing: what it says is worked out anew each time")
                .into()
        })
    }

    /// What the nation saw of the others, or why it is not told.
    fn seen(&self) -> ScriptResult<&Seen> {
        self.seen.as_ref().ok_or_else(|| {
            let shown_to = self.shown_to;
            format!(
                "{shown_to} is not shown what was seen of others: it is for an AI script to ask"
            )
            .into()
        })
    }

    fn visibility(&self, coords: CubeCoords) -> ScriptResult<TileVisibility> {
        let ground = self.ground()?;
        Ok(self
            .index(coords)
            .map_or(TileVisibility::Unexplored, |index| ground.visibility[index]))
    }

    fn terrain(&self, coords: CubeCoords) -> ScriptResult<Option<TerrainKind>> {
        let ground = self.ground()?;
        Ok(self.index(coords).and_then(|index| ground.terrain[index]))
    }

    fn vegetation(&self, coords: CubeCoords) -> ScriptResult<Option<Vegetation>> {
        let ground = self.ground()?;
        Ok(self
            .index(coords)
            .and_then(|index| ground.vegetation[index]))
    }

    /// Half points from a tile onto one next to it, along the road between them if there is one: `None`
    /// for tiles apart, for water, and for a tile the nation has not explored.
    fn step_cost(&self, from: CubeCoords, to: CubeCoords) -> ScriptResult<Option<u8>> {
        let ground = self.ground()?;
        let known = self.terrain(to)?.zip(self.vegetation(to)?);
        let edge = roads::edge_between(self.shape, from, to);
        let exits = self.index(from).map_or(0, |index| ground.exits[index]);
        Ok(known
            .zip(edge)
            .map(|((terrain, vegetation), edge)| {
                movement::cost_across(exits, edge, terrain, vegetation)
            })
            .filter(|&cost| cost != movement::IMPASSABLE))
    }

    /// How far every tile is from the nearest of some, or how far it is from there to them, in half points: along
    /// the roads there are, over ground the nation knows, and mountains only if asked to.
    fn ways(&self, ends: &Array, most: INT, climbs: bool, to: bool) -> ScriptResult<ScriptTileMap> {
        let (ends, most) = (tiles_from(ends)?, figure(most)?);
        let ground = self.ground()?;
        let step = |tile: TileIndex, edge, next: TileIndex| {
            // on the way to them, it is the tile itself that is entered, from the next
            let (from, edge, onto) = match to {
                true => (next, roads::opposite(edge), tile),
                false => (tile, edge, next),
            };
            let terrain = ground.terrain[onto as usize]?;
            let vegetation = ground.vegetation[onto as usize]?;
            if !climbs && terrain == TerrainKind::Mountains {
                return None;
            }
            let exits = ground.exits[from as usize];
            let cost = movement::cost_across(exits, edge, terrain, vegetation);
            (cost != movement::IMPASSABLE).then_some(i32::from(cost))
        };
        let ways = TileMap::ways_from(self.shape, ends, most, step);
        Ok(ScriptTileMap::new(ways))
    }

    fn road_to(&self, from: CubeCoords, to: CubeCoords) -> ScriptResult<Option<RoadPlan>> {
        let survey = self.ground()?.roads.as_ref();
        let stops = [from, to].map(|tile| self.index(tile).map(|index| index as TileIndex));
        Ok(match (survey, stops) {
            (Some(survey), [Some(from), Some(to)]) => survey.route(&[from, to]).ok(),
            _ => None,
        })
    }
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<ScriptView>("View")
        .register_get("turn", |view: &mut ScriptView| view.0.turn)
        // 1 for the first `plan` of the turn, one more for each `orders.look_again()`
        .register_get("step", |view: &mut ScriptView| view.0.step)
        .register_get("nation", |view: &mut ScriptView| id(view.0.nation))
        .register_get("columns", |view: &mut ScriptView| {
            INT::from(view.0.shape.columns())
        })
        .register_get("rows", |view: &mut ScriptView| {
            INT::from(view.0.shape.rows())
        })
        .register_get("units", |view: &mut ScriptView| -> Array {
            view.0.units.iter().map(OwnUnit::to_dynamic).collect()
        })
        .register_get("settlements", |view: &mut ScriptView| -> Array {
            view.0
                .settlements
                .iter()
                .map(OwnSettlement::to_dynamic)
                .collect()
        })
        .register_get("foreign_units", |view: &mut ScriptView| -> Array {
            view.0
                .foreign_units
                .iter()
                .map(ForeignUnit::to_dynamic)
                .collect()
        })
        .register_get("fellow_units", |view: &mut ScriptView| -> Array {
            // the nation's too, for a script that commands part of it: those in someone else's charge, to
            // count with and not to order around
            view.0
                .fellow_units
                .iter()
                .map(ForeignUnit::to_dynamic)
                .collect()
        })
        .register_get("fellow_settlements", |view: &mut ScriptView| -> Array {
            let settlements = view.0.fellow_settlements.iter();
            settlements.map(ForeignSettlement::to_dynamic).collect()
        })
        .register_get("memory", |view: &mut ScriptView| -> ScriptResult<Map> {
            // what the last `plan` left with `orders.remember`, or events with `it.remember`: `()` under any
            // other name
            Ok(remembered(view.0.memory()?))
        })
        .register_get(
            "sightings",
            |view: &mut ScriptView| -> ScriptResult<Array> {
                // every unit of the others it ever saw, as each was the last time: how long to believe it is the
                // script's to say. Those whose tile was seen since without them have `has_left`
                let sightings = view.0.seen()?.sightings.iter();
                Ok(sightings.map(SeenUnit::to_dynamic).collect())
            },
        )
        .register_get("foreign_settlements", |view: &mut ScriptView| -> Array {
            // on ground it explored, whether it is watching or not
            let settlements = view.0.foreign_settlements.iter();
            settlements.map(ForeignSettlement::to_dynamic).collect()
        })
        .register_get("foreign_outposts", |view: &mut ScriptView| -> Array {
            let outposts = view.0.foreign_outposts.iter();
            outposts.map(ForeignOutpost::to_dynamic).collect()
        })
        .register_get("raids", |view: &mut ScriptView| -> Array {
            // those raiders have under way against the nation: what for, which side of it they come from, and the
            // turns left before they set out, none once they have; then the lair they come from, () for one on
            // ground it never explored, and how many they are, () but while it watches them gather there
            let raids = view.0.raids.iter();
            raids
                .map(|(raid, raiders)| raid_ahead(raid, raiders))
                .collect()
        })
        .register_get("truces", |view: &mut ScriptView| -> Array {
            // the raiders that leave the nation alone, `#{ from: 2, kind: "bandits", turns: 12 }`, this turn included:
            // unless it attacks them
            let truces = view.0.truces.iter();
            truces
                .map(|(raiders, kind, turns)| {
                    let mut truce = Map::new();
                    truce.insert("from".into(), id(*raiders).into());
                    truce.insert("kind".into(), kind.into());
                    truce.insert("turns".into(), (*turns).into());
                    Dynamic::from_map(truce)
                })
                .collect()
        })
        .register_get("paid_by", |view: &mut ScriptView| -> Array {
            // the nations it was paid to leave alone: none, but for raiders
            let raiders = view.0.raiders.iter();
            raiders
                .flat_map(|raiders| raiders.paid_by.iter())
                .map(|&nation| id(nation).into())
                .collect()
        })
        .register_get("side", |view: &mut ScriptView| -> ImmutableString {
            // which side of raiders it is, "bandits" for instance: "" for anyone else
            let raiders = view.0.raiders.as_ref();
            raiders.map_or_else(ImmutableString::new, |raiders| raiders.side.clone())
        })
        .register_get("lairs", |view: &mut ScriptView| -> Array {
            // where it lives, with the strength it has there to send on raids: nothing, but for raiders
            let lairs = view.0.raiders.iter().flat_map(|raiders| &raiders.lairs);
            lairs.map(|lair| lair.to_dynamic(&view.0)).collect()
        })
        .register_get("marks", |view: &mut ScriptView| -> Array {
            // all there is to raid, wherever it looks, for raiders have spies
            let marks = view.0.raiders.iter().flat_map(|raiders| &raiders.marks);
            marks.map(KnownMark::to_dynamic).collect()
        })
        .register_get("settlements_lost", |view: &mut ScriptView| -> Array {
            // those a rival took since the nation's last turn, but for those it has back
            let shape = view.0.shape;
            let lost = view.0.settlements_lost.iter();
            lost.map(|lost| {
                let mut settlement = Map::new();
                settlement.insert("id".into(), id(lost.settlement).into());
                settlement.insert("name".into(), lost.name.as_str().into());
                settlement.insert("tile".into(), tile(coords_in(shape, lost.tile)));
                settlement.insert("to".into(), id(lost.to).into());
                Dynamic::from_map(settlement)
            })
            .collect()
        })
        .register_get("units_attacked", |view: &mut ScriptView| -> Array {
            // those that came under attack since the nation's last turn, with what it came to
            view.0
                .units_attacked
                .iter()
                .map(AttackedUnit::to_dynamic)
                .collect()
        })
        .register_fn(
            "forecast",
            // what comes of a unit attacking an enemy, as things stood when the view was taken: `()` when it
            // cannot
            |view: &mut ScriptView, unit: INT, target: INT| -> ScriptResult<Dynamic> {
                let attack = (
                    entity_id::<UnitId>(unit, "unit")?,
                    entity_id::<UnitId>(target, "unit")?,
                );
                let forecast = view.0.ground()?.forecasts.get(&attack);
                Ok(forecast.map_or(Dynamic::UNIT, forecast_figures))
            },
        )
        .register_fn(
            "visibility",
            |view: &mut ScriptView, at: Map| -> ScriptResult<ImmutableString> {
                let name = match view.0.visibility(coords::from_map(&at)?)? {
                    TileVisibility::Unexplored => "unexplored",
                    TileVisibility::Fogged => "fogged",
                    TileVisibility::Visible => "visible",
                };
                Ok(name.into())
            },
        )
        .register_fn(
            "terrain",
            |view: &mut ScriptView, at: Map| -> ScriptResult<ImmutableString> {
                Ok(terrain_name(view.0.terrain(coords::from_map(&at)?)?).into())
            },
        )
        .register_fn(
            "vegetation",
            |view: &mut ScriptView, at: Map| -> ScriptResult<ImmutableString> {
                Ok(vegetation_name(view.0.vegetation(coords::from_map(&at)?)?).into())
            },
        )
        .register_fn(
            "owner",
            // whose land it is: `()` for nobody's, and for a tile it has not explored
            |view: &mut ScriptView, at: Map| -> ScriptResult<Dynamic> {
                let ground = view.0.ground()?;
                let index = view.0.index(coords::from_map(&at)?);
                let owner = index.and_then(|index| ground.owners[index]);
                Ok(owner.map_or(Dynamic::UNIT, |owner| id(owner).into()))
            },
        )
        .register_fn(
            "supplied",
            // whether the nation's supply reaches it
            |view: &mut ScriptView, at: Map| -> ScriptResult<bool> {
                let ground = view.0.ground()?;
                let index = view.0.index(coords::from_map(&at)?);
                Ok(index.is_some_and(|index| ground.supplied[index]))
            },
        )
        .register_get("supply", |view: &mut ScriptView| -> ScriptResult<Array> {
            let supplied = view.0.ground()?.supplied.iter().enumerate();
            Ok(supplied
                .filter(|&(_, &supplied)| supplied)
                .map(|(index, _)| tile(view.0.coords(index as TileIndex)))
                .collect())
        })
        .register_fn(
            "entry_cost",
            // the movement points it takes to enter it off a road, for supply and for a unit that can: `()`
            // for water, and for a tile it has not explored. Only a unit whose template `climbs` enters mountains
            |view: &mut ScriptView, at: Map| -> ScriptResult<Dynamic> {
                let at = coords::from_map(&at)?;
                let ground = view.0.terrain(at)?.zip(view.0.vegetation(at)?);
                Ok(entry_points(ground))
            },
        )
        .register_fn(
            "step_cost",
            // the movement points from a tile to one next to it: half a one along a road or a street, or
            // else what it takes to enter it, and `()` likewise
            |view: &mut ScriptView, from: Map, to: Map| -> ScriptResult<Dynamic> {
                let (from, to) = (coords::from_map(&from)?, coords::from_map(&to)?);
                let cost = view.0.step_cost(from, to)?;
                Ok(cost.map_or(Dynamic::UNIT, |cost| points(cost).into()))
            },
        )
        .register_fn(
            "ways_from",
            // how far every tile is from the nearest of some, in half points, up to so many: a unit that climbs
            // goes over mountains, and so does supply. Nothing where there is no way, or a longer one
            |view: &mut ScriptView, from: Array, most: INT, climbs: bool| {
                view.0.ways(&from, most, climbs, false)
            },
        )
        .register_fn(
            "ways_to",
            // likewise, how far it is from every tile to the nearest of some
            |view: &mut ScriptView, to: Array, most: INT, climbs: bool| {
                view.0.ways(&to, most, climbs, true)
            },
        )
        .register_fn(
            "tile_map",
            // the same figure everywhere, to go on from
            |view: &mut ScriptView, value: INT| -> ScriptResult<ScriptTileMap> {
                Ok(ScriptTileMap::new(TileMap::new(
                    view.0.shape,
                    figure(value)?,
                )))
            },
        )
        .register_fn(
            "tile_map",
            // a figure for each kind of ground, by its name, "unknown" for what it has not explored: nothing to tell
            // of those left out
            |view: &mut ScriptView, by_terrain: Map| -> ScriptResult<ScriptTileMap> {
                let kinds: Vec<_> = terrain_kinds().map(terrain_name).collect();
                let asked = by_terrain.iter().map(|(name, value)| {
                    if !kinds.contains(&name.as_str()) {
                        let kinds = kinds.join(", ");
                        return Err(format!("there is no {name} on a map: only {kinds}").into());
                    }
                    let value = value.as_int();
                    let value = value.map_err(|_| format!("{name} is given a whole number"))?;
                    Ok((name.as_str(), figure(value)?))
                });
                let asked: BTreeMap<&str, i32> = asked.collect::<ScriptResult<_>>()?;
                view.0.ground()?;
                let figure = |tile| {
                    let terrain = view.0.terrain(tile).ok()?;
                    asked.get(terrain_name(terrain)).copied()
                };
                Ok(ScriptTileMap::new(TileMap::telling(view.0.shape, figure)))
            },
        )
        .register_fn(
            "in_sight_from",
            // what the figures of a map come to over the tiles a unit would see from each of those `from` tells of,
            // as far as it knows: a forest shortens the view
            |view: &mut ScriptView,
             figures: ScriptTileMap,
             from: ScriptTileMap,
             sight: INT|
             -> ScriptResult<ScriptTileMap> {
                let sight = u8::try_from(sight)
                    .map_err(|_| format!("{sight} is no number of tiles to see"))?;
                let ground = view.0.ground()?;
                let is_forest = |tile: TileIndex| {
                    ground.vegetation[tile as usize].is_some_and(|grown| grown.is_forest())
                };
                let seen = figures
                    .read()
                    .in_sight_from(&from.read(), sight.into(), is_forest);
                Ok(ScriptTileMap::new(seen))
            },
        )
        .register_get(
            "turns_unseen",
            // how many turns ago each tile was last in sight: nothing to tell of one never explored
            |view: &mut ScriptView| -> ScriptResult<ScriptTileMap> {
                Ok(ScriptTileMap::new(view.0.seen()?.turns_unseen.clone()))
            },
        )
        .register_get(
            "board",
            |view: &mut ScriptView| -> ScriptResult<ScriptBoard> {
                // the field as the nation knows it, to play orders out on
                Ok(view.0.ground()?.board.clone())
            },
        )
        .register_fn(
            "road_to",
            // the best road to lay from a settlement, a building or a road of its own to a tile, going
            // along those there are: `()` when there is no way, or nothing left to lay
            |view: &mut ScriptView, from: Map, to: Map| -> ScriptResult<Dynamic> {
                let (from, to) = (coords::from_map(&from)?, coords::from_map(&to)?);
                let Some(plan) = view.0.road_to(from, to)? else {
                    return Ok(Dynamic::UNIT);
                };
                let mut road = Map::new();
                let path = plan.path.iter();
                road.insert(
                    "path".into(),
                    Dynamic::from_array(path.map(|&index| tile(view.0.coords(index))).collect()),
                );
                // those without a road yet: they are what it costs
                road.insert("tiles".into(), INT::from(plan.tiles).into());
                road.insert("cost".into(), amounts(&plan.cost));
                road.insert("turns".into(), INT::from(plan.turns).into());
                Ok(Dynamic::from_map(road))
            },
        )
        .register_get("road_works", |view: &mut ScriptView| -> Array {
            view.0
                .road_works
                .iter()
                .map(OwnRoadWorks::to_dynamic)
                .collect()
        })
        .register_fn(
            "neighbors",
            |view: &mut ScriptView, at: Map| -> ScriptResult<Array> {
                let at = coords::from_map(&at)?;
                Ok(view.0.shape.neighbors(at).map(tile).collect())
            },
        )
        .register_fn(
            "distance",
            |view: &mut ScriptView, from: Map, to: Map| -> ScriptResult<INT> {
                let (from, to) = (coords::from_map(&from)?, coords::from_map(&to)?);
                Ok(INT::from(view.0.shape.distance(from, to)))
            },
        )
        .register_fn(
            "reachable",
            |view: &mut ScriptView, unit: INT| -> ScriptResult<Array> {
                let unit = entity_id::<UnitId>(unit, "unit")?;
                let Some(reachable) = view.0.ground()?.reachable.get(&unit) else {
                    // not this nation's unit, or one that cannot move this turn
                    return Ok(Array::new());
                };
                Ok(reachable
                    .tiles
                    .iter()
                    .zip(&reachable.costs)
                    .map(|(&index, &cost)| {
                        let mut spot = Map::new();
                        spot.insert("tile".into(), tile(view.0.coords(index)));
                        spot.insert("cost".into(), points(cost).into());
                        Dynamic::from_map(spot)
                    })
                    .collect())
            },
        )
        .register_fn(
            "path_to",
            // the path a move order takes, the unit's own tile left out; `()` when out of reach
            |view: &mut ScriptView, unit: INT, to: Map| -> ScriptResult<Dynamic> {
                let unit = entity_id::<UnitId>(unit, "unit")?;
                let to = coords::from_map(&to)?;
                let path = view
                    .0
                    .ground()?
                    .reachable
                    .get(&unit)
                    .and_then(|reachable| reachable.path_to(view.0.index(to)? as TileIndex));
                Ok(path.map_or(Dynamic::UNIT, |path| {
                    Dynamic::from_array(
                        path.into_iter()
                            .map(|index| tile(view.0.coords(index)))
                            .collect(),
                    )
                }))
            },
        )
        // the economy: what the nation owns, holds and may build
        .register_get(
            "territory",
            |view: &mut ScriptView| -> ScriptResult<Array> {
                let territory = &view.0.ground()?.territory;
                Ok(territory.iter().copied().map(tile).collect())
            },
        )
        .register_fn(
            "deposit",
            // the deposit on a tile it has explored, `()` on any other
            |view: &mut ScriptView, at: Map| -> ScriptResult<Dynamic> {
                let at = coords::from_map(&at)?;
                Ok(view
                    .0
                    .index(at)
                    .and_then(|index| view.0.deposits.get(&index))
                    .map_or(Dynamic::UNIT, KnownDeposit::to_dynamic))
            },
        )
        .register_get("deposits", |view: &mut ScriptView| -> Array {
            let deposits = view.0.deposits.values();
            deposits.map(KnownDeposit::to_dynamic).collect()
        })
        .register_get("buildings", |view: &mut ScriptView| -> Array {
            view.0
                .buildings
                .iter()
                .map(OwnBuilding::to_dynamic)
                .collect()
        })
        .register_get("templates", |view: &mut ScriptView| -> Array {
            view.0
                .templates
                .iter()
                .map(TemplateData::to_dynamic)
                .collect()
        })
        // as a building's settlement has them, for what it costs and does there; for `()`, which the
        // settlement of an outpost and of what stands beside it is, theirs
        .register_fn(
            "templates_of",
            |view: &mut ScriptView, settlement: INT| -> ScriptResult<Array> {
                let id: SettlementId = entity_id(settlement, "settlement")?;
                let own = view.0.settlements.iter().find(|own| own.id == id);
                own.map(|own| own.templates.iter().map(TemplateData::to_dynamic).collect())
                    .ok_or_else(|| {
                        format!("settlement {settlement} is none of the nation's").into()
                    })
            },
        )
        .register_fn("templates_of", |view: &mut ScriptView, _: ()| -> Array {
            let outposts = view.0.outpost_templates.iter();
            let beside = view.0.outbuilding_templates.iter();
            outposts
                .chain(beside)
                .map(TemplateData::to_dynamic)
                .collect()
        })
        // its outposts, which are buildings of no settlement; and what it takes to have one more
        .register_get("outposts", |view: &mut ScriptView| -> Array {
            view.0
                .outposts
                .iter()
                .map(OwnBuilding::to_dynamic)
                .collect()
        })
        .register_get("outpost_templates", |view: &mut ScriptView| -> Array {
            view.0
                .outpost_templates
                .iter()
                .map(TemplateData::to_dynamic)
                .collect()
        })
        .register_get(
            "outpost_sites",
            |view: &mut ScriptView| -> ScriptResult<Array> {
                let sites = &view.0.ground()?.outpost_sites;
                Ok(sites.iter().copied().map(tile).collect())
            },
        )
        // what stands beside its outposts, each with the ID of its own; and where one more could go, by the
        // ID of its template: it counts for no outpost, and the surcharge is not for it
        .register_get("outbuildings", |view: &mut ScriptView| -> Array {
            let outbuildings = view.0.outbuildings.iter();
            outbuildings.map(OwnBuilding::to_dynamic).collect()
        })
        .register_get("outbuilding_templates", |view: &mut ScriptView| -> Array {
            let templates = view.0.outbuilding_templates.iter();
            templates.map(TemplateData::to_dynamic).collect()
        })
        .register_fn(
            "outbuilding_sites",
            |view: &mut ScriptView, template: ImmutableString| -> ScriptResult<Array> {
                let sites = view.0.ground()?.outbuilding_sites.get(&template);
                sites
                    .map(|sites| sites.iter().copied().map(tile).collect())
                    .ok_or_else(|| format!("`{template}` goes with no outpost").into())
            },
        )
        .register_get("unit_templates", |view: &mut ScriptView| -> Array {
            let templates = view.0.unit_templates.iter();
            templates.map(UnitTemplateData::to_dynamic).collect()
        })
        // as the scenario defines them, from the one units start in, with all that each gives; a unit tells its `tier` by
        // its ID
        .register_get("tiers", |view: &mut ScriptView| -> Array {
            let tiers = view.0.tiers.iter().map(tier_figures);
            tiers.map(Dynamic::from_map).collect()
        })
        // for how many turns in a row a unit has to be out of supply for it to attack no longer, to be all suppressed,
        // and to be `losing` so many companies a turn next to an enemy; `()` without combat
        .register_get("shortage", |view: &mut ScriptView| -> Dynamic {
            let Some(shortage) = view.0.shortage else {
                return Dynamic::UNIT;
            };
            let mut figures = Map::new();
            let mut tell = |name: &str, figure: u8| {
                figures.insert(name.into(), INT::from(figure).into());
            };
            tell("no_attack", shortage.no_attack);
            tell("suppressed", shortage.suppressed);
            tell("losing", shortage.losing);
            tell("loses", shortage.loses);
            Dynamic::from_map(figures)
        })
        .register_get("outpost_surcharge", |view: &mut ScriptView| -> Dynamic {
            let surcharge = view.0.outpost_surcharge.as_ref();
            surcharge.map_or(Dynamic::UNIT, amounts)
        })
        .register_get("stockpile", |view: &mut ScriptView| -> Map {
            view.0
                .stockpile
                .iter()
                .map(|(&resource, &quantity)| (resource.name().into(), INT::from(quantity).into()))
                .collect()
        })
        // the most it can hold of each resource there is only so much room for, and nothing of the others
        .register_get("storage", |view: &mut ScriptView| -> Dynamic {
            amounts(&view.0.storage)
        })
        // what happened to it and waits for its answer, the oldest first: see `WaitingEvent` for what each says
        .register_get("events", |view: &mut ScriptView| -> Array {
            let events = view.0.events.iter();
            events.map(WaitingEvent::to_dynamic).collect()
        })
        // what it learns, or `()` in a game without research: the `points` its next turn gives, the IDs of
        // those in its `queue`, and the points of its last turn that were `lost` with nothing to research
        .register_get("research", |view: &mut ScriptView| -> Dynamic {
            view.0.research_figures()
        })
        // what there is to research, in the order the scenario defines it
        .register_get("technologies", |view: &mut ScriptView| -> Array {
            let technologies = view.0.technologies.iter();
            technologies
                .map(|technology| technology_figures(technology, &view.0.research))
                .collect()
        })
        // the IDs of what is still to learn for one, itself last, each after what it needs: what
        // `orders.research` takes. None once it is known
        .register_fn(
            "research_route",
            |view: &mut ScriptView, technology: &str| -> ScriptResult<Array> {
                let id = SimulationID::new_abstract_id(technology);
                let technologies = &view.0.technologies;
                if technologies.get(&id).is_none() {
                    return Err(format!("there is no technology `{technology}`").into());
                }
                Ok(names(&technologies.route_to(&view.0.research, &id)))
            },
        )
        // each good its market trades, or `()` without one: what a `lot` holds, what the next one costs to
        // `buy` and brings in to `sell`, and how much more of it there is `room` for
        .register_get("market", |view: &mut ScriptView| -> Dynamic {
            view.0.market.as_ref().map_or(Dynamic::UNIT, goods)
        })
        // what a trade of so many lots of each good, as `orders.trade` takes them, would take from its
        // stockpile, and below zero what it would bring: `#{ credits: 385, metals: -70 }`. `()` for one it
        // cannot have
        .register_fn(
            "quote",
            |view: &mut ScriptView, lots: Map| -> ScriptResult<Dynamic> {
                let lots = lots_from(&lots)?;
                let market = view.0.market.as_ref();
                let quote = market.and_then(|market| market.offer(&lots).ok());
                Ok(quote.as_ref().map_or(Dynamic::UNIT, taken))
            },
        )
        // the same whether or not it can have it, for what it saves up for: `()` only for what nobody trades
        .register_fn(
            "price",
            |view: &mut ScriptView, lots: Map| -> ScriptResult<Dynamic> {
                let lots = lots_from(&lots)?;
                let market = view.0.market.as_ref();
                let quote = market.and_then(|market| market.price(&lots).ok());
                Ok(quote.as_ref().map_or(Dynamic::UNIT, taken))
            },
        )
        .register_get("income", |view: &mut ScriptView| -> Map {
            view.0
                .income
                .iter()
                .map(|(&resource, &change)| (resource.name().into(), change.into()))
                .collect()
        })
        // its electricity next turn: `coming` is what its works under way add to the balance once done,
        // `short` the buildings and `dark` the settlements there is not enough for, by ID
        .register_get("power", |view: &mut ScriptView| -> Map {
            let grid = &view.0.power;
            let mut power = Map::new();
            power.insert("supply".into(), (grid.supply as INT).into());
            power.insert("demand".into(), (grid.demand as INT).into());
            power.insert("balance".into(), grid.balance().into());
            power.insert("coming".into(), grid.coming.into());
            power.insert("short".into(), ids(&grid.short));
            power.insert("dark".into(), ids(&grid.dark));
            power
        });
}

impl KnownDeposit {
    fn to_dynamic(&self) -> Dynamic {
        let mut deposit = Map::new();
        deposit.insert("id".into(), id(self.id).into());
        deposit.insert("tile".into(), tile(self.tile));
        deposit.insert("resource".into(), self.resource.name().into());
        deposit.insert("level".into(), INT::from(self.level).into());
        deposit.insert("stock".into(), INT::from(self.stock).into());
        deposit.insert("recharge".into(), INT::from(self.recharge).into());
        Dynamic::from_map(deposit)
    }
}

impl OwnBuilding {
    fn to_dynamic(&self) -> Dynamic {
        let mut building = Map::new();
        building.insert("id".into(), id(self.id).into());
        building.insert("tile".into(), tile(self.tile));
        let settlement = self.settlement;
        building.insert(
            "settlement".into(),
            settlement.map_or(Dynamic::UNIT, |settlement| id(settlement).into()),
        );
        building.insert(
            "beside".into(),
            self.beside
                .map_or(Dynamic::UNIT, |outpost| id(outpost).into()),
        );
        building.insert("template".into(), self.template.clone().into());
        building.insert("level".into(), INT::from(self.level).into());
        building.insert("halted".into(), self.halted.into());
        building.insert("switched_off".into(), self.switched_off.into());
        building.insert("cut_off".into(), self.cut_off.into());
        building.insert("works".into(), works(self.works));
        Dynamic::from_map(building)
    }
}

impl OwnRoadWorks {
    fn to_dynamic(&self) -> Dynamic {
        let mut road = Map::new();
        let path = self.path.iter();
        road.insert(
            "path".into(),
            Dynamic::from_array(path.map(|&coords| tile(coords)).collect()),
        );
        road.insert("works".into(), works(Some(self.turns)));
        Dynamic::from_map(road)
    }
}

/// Works under way, as scripts read them: `#{turns_left: 2, turns_total: 3}`, or `()` for none.
fn works(works: Option<(u16, u16)>) -> Dynamic {
    works.map_or(Dynamic::UNIT, |(turns_left, turns_total)| {
        let mut works = Map::new();
        works.insert("turns_left".into(), INT::from(turns_left).into());
        works.insert("turns_total".into(), INT::from(turns_total).into());
        Dynamic::from_map(works)
    })
}

impl TemplateData {
    fn to_dynamic(&self) -> Dynamic {
        let mut template = Map::new();
        template.insert("id".into(), self.id.clone().into());
        template.insert("type".into(), self.kind.clone().into());
        template.insert(
            "deposit".into(),
            self.deposit
                .map_or(Dynamic::UNIT, |resource| resource.name().into()),
        );
        template.insert(
            "beside".into(),
            self.beside.clone().map_or(Dynamic::UNIT, Dynamic::from),
        );
        let levels: Array = self
            .levels
            .iter()
            .map(|data| {
                let level = &data.figures;
                let mut figures = Map::new();
                figures.insert("cost".into(), amounts(&level.cost));
                figures.insert("turns".into(), INT::from(level.turns).into());
                figures.insert("maintenance".into(), per_turn(&level.maintenance));
                figures.insert("production".into(), per_turn(&level.production));
                figures.insert("housing".into(), INT::from(level.housing).into());
                figures.insert("stores".into(), amounts(&data.stores));
                figures.insert(
                    "outpost".into(),
                    level
                        .outpost
                        .as_ref()
                        .map_or(Dynamic::UNIT, outpost_figures),
                );
                Dynamic::from_map(figures)
            })
            .collect();
        template.insert("levels".into(), Dynamic::from_array(levels));
        // the highest its nation can build it at or raise it to, 0 for one it cannot build
        template.insert("unlocked".into(), INT::from(self.unlocked).into());
        Dynamic::from_map(template)
    }
}

impl UnitTemplateData {
    fn to_dynamic(&self) -> Dynamic {
        let mut template = Map::new();
        template.insert("id".into(), self.id.clone().into());
        template.insert("type".into(), self.kind.clone().into());
        template.insert("movement".into(), INT::from(self.movement).into());
        template.insert("sight".into(), INT::from(self.sight).into());
        template.insert("companies".into(), INT::from(self.companies).into());
        template.insert("attack".into(), INT::from(self.attack).into());
        template.insert("defence".into(), INT::from(self.defence).into());
        template.insert("armored".into(), self.armored.into());
        template.insert("climbs".into(), self.climbs.into());
        template.insert("upkeep".into(), amounts(&self.upkeep));
        let raised = self.raised.as_ref().map_or(Dynamic::UNIT, |terms| {
            let mut raised = Map::new();
            raised.insert("cost".into(), amounts(&terms.cost));
            raised.insert("people".into(), INT::from(terms.people).into());
            raised.insert("turns".into(), INT::from(terms.turns).into());
            Dynamic::from_map(raised)
        });
        template.insert("raised".into(), raised);
        template.insert("unlocked".into(), self.unlocked.into());
        template.insert("disbanded".into(), amounts(&self.disbanded));
        Dynamic::from_map(template)
    }
}

/// What an outpost does at a level, by the names a scenario defines it with: `supply` is `()` for one
/// that carries none on.
fn outpost_figures(level: &OutpostLevel) -> Dynamic {
    let mut figures = Map::new();
    let supply = level.supply;
    figures.insert(
        "supply".into(),
        supply.map_or(Dynamic::UNIT, |supply| INT::from(supply).into()),
    );
    figures.insert("sight".into(), INT::from(level.sight).into());
    figures.insert("opens_land".into(), level.opens.into());
    figures.insert("stops_rivals".into(), level.stops_rivals.into());
    figures.insert("shelters".into(), INT::from(level.shelters).into());
    Dynamic::from_map(figures)
}

impl Knowledge {
    fn research_figures(&self) -> Dynamic {
        if self.technologies.is_empty() {
            return Dynamic::UNIT;
        }
        let mut figures = Map::new();
        figures.insert("points".into(), hundredths(self.research_points).into());
        figures.insert("queue".into(), names(self.research.queue()).into());
        figures.insert("lost".into(), hundredths(self.research.lost()).into());
        Dynamic::from_map(figures)
    }
}

/// A technology, as a nation with this `research` has it: `left` is the points it still takes, 0 once it is
/// `known`.
fn technology_figures(technology: &Technology, research: &Research) -> Dynamic {
    let known = research.knows(&technology.id);
    let left = match known {
        true => Figure::default(),
        false => Figure::whole(technology.cost) - research.progress_on(&technology.id),
    };
    let mut figures = Map::new();
    figures.insert("id".into(), template_name(&technology.id).into());
    figures.insert("name".into(), technology.name.as_str().into());
    figures.insert("tier".into(), INT::from(technology.tier).into());
    figures.insert("needs".into(), names(&technology.needs).into());
    figures.insert("cost".into(), INT::from(technology.cost).into());
    figures.insert("left".into(), hundredths(left).into());
    figures.insert("known".into(), known.into());
    let mut buildings = Array::new();
    let mut units = Array::new();
    for unlock in &technology.unlocks {
        match unlock {
            Unlock::Building { template, level } => {
                let mut building = Map::new();
                building.insert("template".into(), template_name(template).into());
                building.insert("level".into(), INT::from(*level).into());
                buildings.push(Dynamic::from_map(building));
            }
            Unlock::Unit { template } => units.push(template_name(template).into()),
        }
    }
    figures.insert("buildings".into(), buildings.into());
    figures.insert("units".into(), units.into());
    figures.insert(
        "effects".into(),
        effects_figures(&technology.effects).into(),
    );
    Dynamic::from_map(figures)
}

/// Each figure some effects move, and by how much.
pub(super) fn effects_figures(effects: &Effects) -> Array {
    // `#{ figure: "production", of: "metals", percent: 10, units: 0 }`, `of` being `()` for a figure there is
    // one of
    let effects = effects.iter().map(|(stat, modifier)| {
        let mut effect = Map::new();
        effect.insert("figure".into(), stat.figure().into());
        effect.insert("of".into(), stat.of().map_or(Dynamic::UNIT, Dynamic::from));
        effect.insert("percent".into(), INT::from(modifier.percent).into());
        effect.insert("units".into(), INT::from(modifier.units).into());
        Dynamic::from_map(effect)
    });
    effects.collect()
}

/// The IDs of definitions, as scripts know them.
fn names(ids: &[SimulationID]) -> Array {
    ids.iter().map(|id| template_name(id).into()).collect()
}

/// A figure with what it has over a whole.
fn hundredths(figure: Figure) -> FLOAT {
    figure.hundredths() as FLOAT / 100.0
}

/// What a market trades each of its goods at, by name.
fn goods(market: &Market) -> Dynamic {
    let goods = market.rules().goods.iter().map(|(&resource, good)| {
        let rate = market.prices().rate_of(resource);
        let mut figures = Map::new();
        figures.insert("lot".into(), INT::from(good.lot).into());
        figures.insert("buy".into(), INT::from(rate.of(good.buy)).into());
        figures.insert("sell".into(), INT::from(rate.of(good.sell)).into());
        let room = market.room_for(resource);
        figures.insert("room".into(), INT::from(room).into());
        (resource.name().into(), Dynamic::from_map(figures))
    });
    Dynamic::from_map(goods.collect())
}

/// What a trade takes from a stockpile, and below zero what it brings, by resource.
fn taken(quote: &Quote) -> Dynamic {
    let sold = quote
        .sold
        .iter()
        .map(|(&good, &amount)| (good, INT::from(amount)));
    let bought = quote
        .bought
        .iter()
        .map(|(&good, &amount)| (good, -INT::from(amount)));
    let paid = [(Resource::Credits, quote.cost)];
    Dynamic::from_map(
        sold.chain(bought)
            .chain(paid)
            .map(|(resource, amount)| (resource.name().into(), amount.into()))
            .collect(),
    )
}

/// Quantities by resource, as scripts read them: `#{credits: 200, metals: 100}`.
pub(super) fn amounts(figures: &BTreeMap<Resource, ResourceQuantity>) -> Dynamic {
    Dynamic::from_map(
        figures
            .iter()
            .map(|(&resource, &amount)| (resource.name().into(), INT::from(amount).into()))
            .collect(),
    )
}

/// `amounts` of what comes or goes every turn, one with another: to the nearest whole, for a script to
/// count in whole units.
fn per_turn(flow: &Flow) -> Dynamic {
    Dynamic::from_map(
        flow.iter()
            .map(|(resource, figure)| {
                let amount = INT::from(figure.rounded());
                (resource.name().into(), amount.into())
            })
            .collect(),
    )
}

impl OwnUnit {
    fn to_dynamic(&self) -> Dynamic {
        let mut unit = Map::new();
        unit.insert("id".into(), id(self.id).into());
        unit.insert("tile".into(), tile(self.tile));
        unit.insert("template".into(), self.template.clone().into());
        unit.insert("movement_left".into(), points(self.movement_left).into());
        unit.insert("strength".into(), strength(self.strength));
        unit.insert("experience".into(), INT::from(self.experience).into());
        unit.insert("tier".into(), self.tier.clone().into());
        unit.insert("has_attacked".into(), self.has_attacked.into());
        unit.insert("dug_in".into(), self.dug_in.into());
        unit.insert(
            "turns_unsupplied".into(),
            INT::from(self.turns_unsupplied).into(),
        );
        unit.insert("unpaid".into(), self.unpaid.into());
        let replacement = self.replacement.as_ref().map_or(Dynamic::UNIT, |terms| {
            let mut replacement = Map::new();
            replacement.insert("cost".into(), amounts(&terms.cost));
            replacement.insert("people".into(), INT::from(terms.people).into());
            replacement.insert("settlement".into(), id(terms.from).into());
            // what the unit is left with
            replacement.insert("experience".into(), INT::from(terms.experience).into());
            Dynamic::from_map(replacement)
        });
        unit.insert("replacement".into(), replacement);
        if let Some((lair, leave)) = self.lair {
            unit.insert("lair".into(), id(lair).into());
            unit.insert("leave".into(), leave.name().into());
        }
        Dynamic::from_map(unit)
    }
}

impl AttackedUnit {
    fn to_dynamic(&self) -> Dynamic {
        let Attacked {
            unit: attacked,
            attacks,
            lost,
            suppressed,
            fell_back,
            destroyed,
            ..
        } = self.came_to;
        let mut unit = Map::new();
        unit.insert("id".into(), id(attacked).into());
        unit.insert("type".into(), self.kind.clone().into());
        unit.insert("tile".into(), tile(self.tile));
        unit.insert("attacks".into(), INT::from(attacks).into());
        unit.insert("lost".into(), INT::from(lost).into());
        unit.insert("suppressed".into(), INT::from(suppressed).into());
        unit.insert("fell_back".into(), fell_back.into());
        unit.insert("destroyed".into(), destroyed.into());
        Dynamic::from_map(unit)
    }
}

/// What would come of an attack: `#{odds: 1, attacker_loses: [#{companies: 1, percent: 88}, ...],
/// defender_loses: [...], destroyed: 0, falls_back: 66, overruns: 0, cornered: false}`, its chances in percent.
pub(super) fn forecast_figures(forecast: &Forecast) -> Dynamic {
    let chances = |chances: &[Chance]| -> Dynamic {
        let listed = chances.iter().map(|chance| {
            let mut entry = Map::new();
            entry.insert("companies".into(), INT::from(chance.companies).into());
            entry.insert("percent".into(), INT::from(chance.percent).into());
            Dynamic::from_map(entry)
        });
        Dynamic::from_array(listed.collect())
    };
    let mut figures = Map::new();
    figures.insert("odds".into(), INT::from(forecast.odds).into());
    figures.insert("attacker_loses".into(), chances(&forecast.attacker_loses));
    figures.insert("defender_loses".into(), chances(&forecast.defender_loses));
    figures.insert("destroyed".into(), INT::from(forecast.destroyed).into());
    figures.insert("falls_back".into(), INT::from(forecast.falls_back).into());
    figures.insert("overruns".into(), INT::from(forecast.overruns).into());
    figures.insert("cornered".into(), forecast.cornered.into());
    Dynamic::from_map(figures)
}

impl OwnSettlement {
    fn to_dynamic(&self) -> Dynamic {
        let mut settlement = Map::new();
        settlement.insert("id".into(), id(self.id).into());
        settlement.insert("tile".into(), tile(self.tile));
        settlement.insert("name".into(), self.name.clone().into());
        settlement.insert("stage".into(), self.stage.name().into());
        settlement.insert("works".into(), works(self.works));
        let raising = self.raising.as_ref();
        settlement.insert(
            "raising".into(),
            raising.map_or(Dynamic::UNIT, |(template, turns)| {
                let mut raising = Map::new();
                raising.insert("template".into(), template.clone().into());
                raising.insert("works".into(), works(Some(*turns)));
                Dynamic::from_map(raising)
            }),
        );
        settlement.insert(
            "recruits".into(),
            self.recruits
                .map_or(Dynamic::UNIT, |people| INT::from(people).into()),
        );
        settlement.insert(
            "level".into(),
            Dynamic::from_map(level_figures(&self.level)),
        );
        let next = self.next_level.as_ref();
        settlement.insert(
            "next_level".into(),
            next.map_or(Dynamic::UNIT, |(stage, level)| {
                let mut next = level_figures(level);
                next.insert("stage".into(), stage.name().into());
                next.insert("people".into(), INT::from(level.people).into());
                next.insert("cost".into(), amounts(&level.cost));
                next.insert("turns".into(), INT::from(level.turns).into());
                Dynamic::from_map(next)
            }),
        );
        let outlook = self.outlook.as_ref();
        let count = |figure: fn(&Outlook) -> INT| Dynamic::from(outlook.map_or(0, figure));
        settlement.insert("people".into(), count(|outlook| outlook.people.into()));
        settlement.insert("housing".into(), count(|outlook| outlook.housing.into()));
        settlement.insert("change".into(), count(|outlook| outlook.change.into()));
        let wants: Array = outlook
            .map(|outlook| outlook.wants.iter().map(|&need| need_name(need).into()))
            .into_iter()
            .flatten()
            .collect();
        settlement.insert("wants".into(), Dynamic::from_array(wants));
        let districts: Array = self
            .districts
            .iter()
            .map(|district| {
                let mut entry = Map::new();
                entry.insert("tile".into(), tile(district.tile));
                entry.insert("works".into(), works(district.works));
                Dynamic::from_map(entry)
            })
            .collect();
        settlement.insert("districts".into(), Dynamic::from_array(districts));
        settlement.insert(
            "most_districts".into(),
            INT::from(self.most_districts).into(),
        );
        settlement.insert(
            "more_districts_at".into(),
            self.more_districts_at
                .map_or(Dynamic::UNIT, |people| INT::from(people).into()),
        );
        let sites: Array = self.district_sites.iter().copied().map(tile).collect();
        settlement.insert("district_sites".into(), Dynamic::from_array(sites));
        let terms = self.district_terms.as_ref().map_or(Dynamic::UNIT, |terms| {
            let mut figures = Map::new();
            figures.insert("cost".into(), amounts(&terms.cost));
            figures.insert("turns".into(), INT::from(terms.turns).into());
            Dynamic::from_map(figures)
        });
        settlement.insert("district_terms".into(), terms);
        settlement.insert(
            "district_housing".into(),
            INT::from(self.district_housing).into(),
        );
        let mayor = self.mayor.as_ref().map_or(Dynamic::UNIT, |mayor| {
            let mut entry = Map::new();
            entry.insert("name".into(), mayor.name.clone().into());
            let traits = mayor.traits.iter().cloned().map(Dynamic::from);
            entry.insert("traits".into(), Dynamic::from_array(traits.collect()));
            Dynamic::from_map(entry)
        });
        settlement.insert("mayor".into(), mayor);
        Dynamic::from_map(settlement)
    }
}

/// What a settlement has at a level: `#{housing: 3000, districts: #{from: 4, to: 6, per: 1500},
/// electricity: 2}`, its districts as a scenario writes them.
fn level_figures(level: &SettlementLevel) -> Map {
    let mut figures = Map::new();
    figures.insert("housing".into(), INT::from(level.housing).into());
    let mut districts = Map::new();
    districts.insert("from".into(), INT::from(level.districts.from).into());
    districts.insert("to".into(), INT::from(level.districts.to).into());
    districts.insert("per".into(), INT::from(level.districts.per).into());
    figures.insert("districts".into(), Dynamic::from_map(districts));
    figures.insert("electricity".into(), INT::from(level.power_demand).into());
    figures
}

impl ForeignSettlement {
    fn new((id, seat): (SettlementId, &Settlement)) -> Self {
        Self {
            id,
            tile: seat.position(),
            owner: seat.owner(),
            name: seat.name().into(),
            stage: seat.stage(),
        }
    }

    fn to_dynamic(&self) -> Dynamic {
        let mut settlement = Map::new();
        settlement.insert("id".into(), id(self.id).into());
        settlement.insert("tile".into(), tile(self.tile));
        settlement.insert("owner".into(), id(self.owner).into());
        settlement.insert("name".into(), self.name.clone().into());
        settlement.insert("stage".into(), self.stage.name().into());
        Dynamic::from_map(settlement)
    }
}

impl ForeignOutpost {
    fn to_dynamic(&self) -> Dynamic {
        let mut outpost = Map::new();
        outpost.insert("id".into(), id(self.id).into());
        outpost.insert("tile".into(), tile(self.tile));
        outpost.insert("owner".into(), id(self.owner).into());
        outpost.insert("template".into(), self.template.clone().into());
        outpost.insert("level".into(), INT::from(self.level).into());
        outpost.insert("lair".into(), self.is_lair.into());
        Dynamic::from_map(outpost)
    }
}

/// A raid on a nation: `#{ from: 2, kind: "bandits", target: #{ q, r }, side: "north", sets_out_in: 2 }`.
fn raid_ahead(raid: &RaidAhead, [raiders, kind]: &[String; 2]) -> Dynamic {
    let mut told = Map::new();
    told.insert("from".into(), id(raid.from).into());
    told.insert("target".into(), tile(raid.target));
    told.insert("side".into(), raid.side.name().into());
    told.insert("sets_out_in".into(), INT::from(raid.sets_out_in).into());
    told.insert("lair".into(), raid.lair.map_or(Dynamic::UNIT, tile));
    told.insert("raiders".into(), raiders.into());
    told.insert("kind".into(), kind.into());
    let count = raid.count.map(INT::from);
    told.insert("count".into(), count.map_or(Dynamic::UNIT, Into::into));
    Dynamic::from_map(told)
}

impl OwnLair {
    fn to_dynamic(&self, known: &Knowledge) -> Dynamic {
        let figures = &self.figures;
        let mut lair = Map::new();
        lair.insert("id".into(), id(self.id).into());
        lair.insert("tile".into(), tile(self.tile));
        lair.insert("level".into(), INT::from(self.level).into());
        lair.insert("strength".into(), INT::from(self.lair.strength()).into());
        lair.insert("keeps".into(), INT::from(figures.keeps).into());
        lair.insert("sends".into(), INT::from(figures.sends).into());
        let raises = self.raises.iter();
        let raises =
            raises.map(|(raider, strength)| (raider.as_str().into(), INT::from(*strength).into()));
        lair.insert("raises".into(), Dynamic::from_map(raises.collect()));
        let guards = figures.guards.iter().map(template_name);
        let guards: Array = guards.map(Dynamic::from).collect();
        lair.insert("guards".into(), guards.into());
        // how far around it those on no raid can go, in tiles
        lair.insert("ground".into(), INT::from(LAIR_GROUND).into());
        let raid = self.lair.raid().map_or(Dynamic::UNIT, |raid| {
            let mut told = Map::new();
            let sets_out_in = INT::from(raid.sets_out) - known.turn;
            told.insert("on".into(), id(raid.on).into());
            told.insert("target".into(), tile(known.coords(raid.target)));
            told.insert("sets_out_in".into(), sets_out_in.max(0).into());
            Dynamic::from_map(told)
        });
        lair.insert("raid".into(), raid);
        Dynamic::from_map(lair)
    }
}

impl KnownMark {
    /// `#{ kind, id, tile, owner, open, people, industry, riches, guards }`: `kind` is "settlement", "outpost" or
    /// "lair", and `open` whether a raid can be ordered on it now.
    fn to_dynamic(&self) -> Dynamic {
        let (kind, of) = match self.of {
            PrizeOf::Settlement(seat) => ("settlement", id(seat)),
            PrizeOf::Outpost(outpost) => ("outpost", id(outpost)),
            PrizeOf::Lair(lair) => ("lair", id(lair)),
        };
        let mut mark = Map::new();
        mark.insert("kind".into(), kind.into());
        mark.insert("id".into(), of.into());
        mark.insert("tile".into(), tile(self.tile));
        mark.insert("owner".into(), id(self.owner).into());
        mark.insert("open".into(), self.open.into());
        mark.insert("people".into(), INT::from(self.people).into());
        mark.insert("industry".into(), INT::from(self.industry).into());
        mark.insert("riches".into(), INT::from(self.riches).into());
        let guards: Array = self.guards.iter().map(ForeignUnit::to_dynamic).collect();
        mark.insert("guards".into(), guards.into());
        Dynamic::from_map(mark)
    }
}

impl SeenUnit {
    fn to_dynamic(&self) -> Dynamic {
        let mut unit = self.unit.figures();
        unit.insert("turns_ago".into(), self.turns_ago.into());
        unit.insert("in_sight".into(), self.in_sight.into());
        unit.insert("has_left".into(), self.has_left.into());
        Dynamic::from_map(unit)
    }
}

impl ForeignUnit {
    fn new(view: &NationView<'_>, id: UnitId, unit: &Unit) -> Self {
        Self {
            id,
            tile: unit.position(),
            owner: unit.owner(),
            template: template_name(unit.template()),
            strength: unit.strength(),
            tier: tier_id(view.tiers(), unit.experience()),
            is_raider: view.are_raiders(unit.owner()),
        }
    }

    fn to_dynamic(&self) -> Dynamic {
        Dynamic::from_map(self.figures())
    }

    fn figures(&self) -> Map {
        let mut unit = Map::new();
        unit.insert("id".into(), id(self.id).into());
        unit.insert("tile".into(), tile(self.tile));
        unit.insert("owner".into(), id(self.owner).into());
        unit.insert("template".into(), self.template.clone().into());
        unit.insert("strength".into(), strength(self.strength));
        unit.insert("tier".into(), self.tier.clone().into());
        unit.insert("raider".into(), self.is_raider.into());
        unit
    }
}

/// A unit's strength, as scripts read it: `#{companies: 4, active: 2, suppressed: 1, lost: 1}`.
pub(super) fn strength(strength: Strength) -> Dynamic {
    let mut figures = Map::new();
    figures.insert("companies".into(), INT::from(strength.companies()).into());
    figures.insert("active".into(), INT::from(strength.active()).into());
    figures.insert("suppressed".into(), INT::from(strength.suppressed()).into());
    figures.insert("lost".into(), INT::from(strength.lost()).into());
    Dynamic::from_map(figures)
}

pub(super) fn id(id: impl EntityIndex) -> INT {
    id.index() as INT
}

/// Movement points, as a script counts them: with a half, on or off a road.
pub(super) fn points(half_points: u8) -> FLOAT {
    FLOAT::from(half_points) / FLOAT::from(movement::POINT)
}

fn ids(of: &[impl EntityIndex]) -> Dynamic {
    Dynamic::from_array(of.iter().map(|&of| id(of).into()).collect())
}

pub fn tile(coords: CubeCoords) -> Dynamic {
    Dynamic::from_map(coords::to_map(coords))
}

pub(super) fn template_name(template: &SimulationID) -> ImmutableString {
    template.name().into()
}

/// By the names the resources have, for a script to look for what makes them.
fn need_name(need: Need) -> &'static str {
    match need {
        Need::Electricity => "electricity",
        Need::Food => "food",
        Need::Water => "water",
        Need::Housing => "housing",
    }
}

fn vegetation_name(vegetation: Option<Vegetation>) -> &'static str {
    match vegetation {
        None => "unknown",
        Some(Vegetation::None) => "none",
        Some(Vegetation::Forest) => "forest",
    }
}

/// The movement points it takes to enter a tile of this ground: `()` when nobody does, or it is not known.
pub fn entry_points(ground: Option<(TerrainKind, Vegetation)>) -> Dynamic {
    ground
        .map(|(terrain, vegetation)| movement::entry_cost(terrain, vegetation))
        .filter(|&cost| cost != movement::IMPASSABLE)
        // the ground's own costs are whole points, all of them
        .map_or(Dynamic::UNIT, |cost| {
            INT::from(cost / movement::POINT).into()
        })
}

/// Every kind of ground there is, with that of a tile never explored.
fn terrain_kinds() -> impl Iterator<Item = Option<TerrainKind>> {
    [
        None,
        Some(TerrainKind::DeepWater),
        Some(TerrainKind::ShallowWater),
        Some(TerrainKind::Flat),
        Some(TerrainKind::Hills),
        Some(TerrainKind::Mountains),
        Some(TerrainKind::Ice),
        Some(TerrainKind::RoughIce),
    ]
    .into_iter()
}

pub fn terrain_name(terrain: Option<TerrainKind>) -> &'static str {
    match terrain {
        None => "unknown",
        Some(TerrainKind::DeepWater) => "deep_water",
        Some(TerrainKind::ShallowWater) => "shallow_water",
        Some(TerrainKind::Flat) => "flat",
        Some(TerrainKind::Hills) => "hills",
        Some(TerrainKind::Mountains) => "mountains",
        Some(TerrainKind::Ice) => "ice",
        Some(TerrainKind::RoughIce) => "rough_ice",
    }
}

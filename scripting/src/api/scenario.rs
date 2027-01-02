//! What a scenario defines: the templates every nation builds from, the levels of its
//! settlements, what their people live by, who runs them and what they are called, what there is to research,
//! what laying roads asks, what fighting comes to, and what happens to them.
//!
//! A scenario defines them at its top level, through the `scenario` handle it is run with. That is
//! the one place the handle exists: an AI script is never given one, so it cannot define anything,
//! and nor can a scenario's own functions, which run later, once the definitions are in.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use rhai::{Array, Engine, INT, Map};

use asterra_core::simulation::{
    buildings::{BuildingLevel, BuildingProduction, BuildingTemplate, MAX_BUILDING_LEVELS},
    combat::{Armor, BEST_ODDS, ByOdds, CombatRules, Cover, Shortage, WORST_ODDS},
    economy::{ConstructionCosts, MaintenanceCosts},
    effects::Effects,
    experience::Tiers,
    ids::SimulationID,
    incidents::table::{IncidentPace, IncidentTable, SharedClock},
    market::{Good, MarketRules, Rate},
    military::{Recruitment, UnitTemplate},
    outposts::OutpostLevel,
    people::{
        mayors::MayorRules,
        names::{Culture, LeaderNames},
        rules::PeopleRules,
        traits::{Trait, TraitKind},
    },
    raiders::RaiderRules,
    research::{Technologies, Technology, Unlock},
    resources::Resource,
    roads::planning::RoadRules,
    settlements::{DistrictCap, SettlementLevel, SettlementLevels, SettlementStage},
    storage::Storage,
    strength::{MAX_UNIT_COMPANIES, Recovery},
};

use crate::api::{common::Fields, effects::read_effects};

use super::{
    ScriptResult,
    events::{EventDefinition, read_clock, read_pace},
    experience::read_tiers,
    raiders::{LairDefinition, known_in_level, read_raiders, rules_of},
};

/// A unit template, as a scenario defines it: checked, so that `core`'s asserts never fire.
#[derive(Clone, Debug)]
pub struct UnitDefinition {
    pub id: String,
    kind: String,
    movement: u8,
    sight: u8,
    companies: u8,
    attack: u8,
    defence: u8,
    armored: bool,
    climbs: bool,
    recovery: Recovery,
    upkeep: MaintenanceCosts,
    raised: Option<Recruitment>,
    disbanded: ConstructionCosts,
    /// It attacks the better for the others of its side next to its target.
    in_packs: bool,
    /// For one that never goes short: how many companies it brings back a turn where its side does not supply it.
    off_the_land: Option<u8>,
}

impl UnitDefinition {
    pub fn template(&self) -> UnitTemplate {
        let template = UnitTemplate::new(
            SimulationID::new_abstract_id(&self.id),
            self.kind.clone(),
            self.movement,
            self.sight,
            self.companies,
            self.recovery,
        )
        .fighting(self.attack, self.defence)
        .kept_for(self.upkeep.clone())
        .giving_back(self.disbanded.clone());
        let template = if self.armored {
            template.with_armor()
        } else {
            template
        };
        let template = if self.climbs {
            template.climbing()
        } else {
            template
        };
        let template = if self.in_packs {
            template.hunting_in_packs()
        } else {
            template
        };
        let template = match self.off_the_land {
            Some(recovered) => template.living_off_the_land(recovered),
            None => template,
        };
        match &self.raised {
            Some(terms) => template.raised_for(terms.clone()),
            None => template,
        }
    }

    fn read(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::new(
            "a unit template",
            definition,
            &[
                "id",
                "type",
                "movement",
                "sight",
                "companies",
                "attack",
                "defence",
                "armored",
                "climbs",
                "recovery",
                "upkeep",
                "raised",
                "disbanded",
                "in_packs",
                "off_the_land",
            ],
        )?;
        let id = fields.text("id")?;
        let companies: u8 = fields.number("companies")?;
        if !(1..=MAX_UNIT_COMPANIES).contains(&companies) {
            return Err(format!(
                "unit template `{id}` has {companies} companies; it takes from 1 to \
                 {MAX_UNIT_COMPANIES}"
            )
            .into());
        }
        // every suppressed company, unless the template holds them back
        let recovery = match fields.value("recovery") {
            None => Recovery::All,
            Some(value) if value.clone().into_string().is_ok_and(|text| text == "all") => {
                Recovery::All
            }
            Some(value) => value
                .as_int()
                .ok()
                .filter(|&count| (1..=INT::from(companies)).contains(&count))
                .map(|count| Recovery::UpTo(count as u8))
                .ok_or_else(|| {
                    format!(
                        "unit template `{id}` recovers \"all\" its suppressed companies or a \
                         number of them from 1 to {companies} a turn, not {value}"
                    )
                })?,
        };
        let off_the_land = fields.optional_number("off_the_land")?;
        if let Some(recovered) = off_the_land.filter(|&recovered| recovered > companies) {
            return Err(format!(
                "unit template `{id}` recovers {recovered} companies a turn `off_the_land`; it has {companies}"
            )
            .into());
        }
        Ok(Self {
            kind: fields.optional_text("type")?.unwrap_or_else(|| id.clone()),
            movement: fields.number("movement")?,
            sight: fields.number("sight")?,
            companies,
            attack: fields.optional_number("attack")?.unwrap_or(0),
            defence: fields.optional_number("defence")?.unwrap_or(0),
            armored: fields.optional_flag("armored")?.unwrap_or(false),
            climbs: fields.optional_flag("climbs")?.unwrap_or(false),
            recovery,
            upkeep: fields.stocks("upkeep")?,
            raised: fields
                .optional_map("raised")?
                .map(|raised| read_recruitment(&id, &raised))
                .transpose()?,
            disbanded: fields.stocks("disbanded")?,
            in_packs: fields.optional_flag("in_packs")?.unwrap_or(false),
            off_the_land,
            id,
        })
    }
}

/// What raising a unit of the template `id` asks: `#{ cost: #{ credits: 150 }, people: 1000, turns: 5 }`.
fn read_recruitment(id: &str, definition: &Map) -> ScriptResult<Recruitment> {
    let what = format!("raising `{id}`");
    let fields = Fields::new(&what, definition, &["cost", "people", "turns"])?;
    Ok(Recruitment {
        cost: fields.stocks("cost")?,
        people: fields.optional_number("people")?.unwrap_or(0),
        turns: read_turns(&what, &fields)?,
    })
}

/// A building template, as a scenario defines it: checked, so that `core`'s asserts never fire.
#[derive(Clone, Debug)]
pub struct BuildingDefinition {
    id: String,
    kind: String,
    deposit: Option<Resource>,
    /// The outpost it goes with, by its ID.
    beside: Option<String>,
    levels: Vec<BuildingLevel>,
}

impl BuildingDefinition {
    pub fn template(&self) -> BuildingTemplate {
        let template = BuildingTemplate::new(
            SimulationID::new_abstract_id(&self.id),
            self.kind.clone(),
            self.deposit,
            self.levels.clone(),
        );
        match &self.beside {
            Some(outpost) => template.beside(SimulationID::new_abstract_id(outpost)),
            None => template,
        }
    }

    fn is_outpost(&self) -> bool {
        self.levels.iter().any(|level| level.outpost.is_some())
    }

    fn read(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::new(
            "a building template",
            definition,
            &["id", "type", "deposit", "beside", "levels"],
        )?;
        let id = fields.text("id")?;
        let kind = fields.optional_text("type")?.unwrap_or_else(|| id.clone());
        let deposit = fields.optional_resource("deposit")?;
        if let Some(resource) = deposit
            && !resource.is_stored()
        {
            return Err(format!(
                "building template `{id}` extracts {}, which no deposit holds",
                resource.name()
            )
            .into());
        }
        let beside = fields.optional_text("beside")?;
        if beside.is_some() && deposit.is_some() {
            return Err(format!(
                "building template `{id}` stands on a `deposit` or `beside` an outpost, not both"
            )
            .into());
        }
        let levels = read_levels("building", &id, &fields, |number, level| {
            read_level(&id, &kind, deposit, beside.is_none(), number, level)
        })?;
        Ok(Self {
            id,
            kind,
            deposit,
            beside,
            levels,
        })
    }

    /// An outpost, which belongs to no settlement: it extracts and makes nothing, and houses nobody.
    fn read_outpost(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::new("an outpost template", definition, &["id", "type", "levels"])?;
        let id = fields.text("id")?;
        let kind = fields.optional_text("type")?.unwrap_or_else(|| id.clone());
        let levels = read_levels("outpost", &id, &fields, |number, level| {
            read_outpost_level(&id, &kind, number, level)
        })?;
        Ok(Self {
            id,
            kind,
            deposit: None,
            beside: None,
            levels,
        })
    }
}

impl BuildingDefinition {
    /// The lair of raiders, out of what defines it: an outpost at each of its levels, which is there at once and for
    /// nothing. The rest of it is for `raiders` to read.
    pub fn read_lair(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::unchecked("a lair", definition);
        let id = fields.text("id")?;
        let kind = fields.optional_text("type")?.unwrap_or_else(|| id.clone());
        let levels = read_levels("lair", &id, &fields, |number, level| {
            let what = format!("level {number} of `{id}`");
            let fields = Fields::new(&what, level, &known_in_level())?;
            Ok(BuildingLevel {
                cost: ConstructionCosts::new(),
                turns: 1,
                maintenance: MaintenanceCosts::new(),
                production: BuildingProduction::new(),
                housing: 0,
                stores: Storage::new(),
                outpost: Some(read_outpost_figures(&fields)?),
                sprite: read_sprite(&kind, number, &fields)?,
            })
        })?;
        Ok(Self {
            id,
            kind,
            deposit: None,
            beside: None,
            levels,
        })
    }
}

/// What an outpost is to the land around it, at a level.
fn read_outpost_figures(fields: &Fields<'_>) -> ScriptResult<OutpostLevel> {
    Ok(OutpostLevel {
        supply: fields.optional_number("supply")?,
        sight: fields
            .optional_number("sight")?
            .unwrap_or(OutpostLevel::default().sight),
        opens: false,
        stops_rivals: fields.optional_flag("stops_rivals")?.unwrap_or(false),
        shelters: fields.optional_number("shelters")?.unwrap_or(0),
    })
}

/// The levels of the `what` template `id`, each read by `read` with its number, from 1.
fn read_levels(
    what: &str,
    id: &str,
    fields: &Fields<'_>,
    read: impl Fn(usize, &Map) -> ScriptResult<BuildingLevel>,
) -> ScriptResult<Vec<BuildingLevel>> {
    let levels = fields.maps("levels")?;
    if !(1..=MAX_BUILDING_LEVELS).contains(&levels.len()) {
        return Err(format!(
            "{what} template `{id}` has {} levels; it takes from 1 to {MAX_BUILDING_LEVELS}",
            levels.len()
        )
        .into());
    }
    levels
        .iter()
        .enumerate()
        .map(|(index, level)| read(index + 1, level))
        .collect()
}

/// The turns reaching a level takes, `what` it is.
fn read_turns(what: &str, fields: &Fields<'_>) -> ScriptResult<u16> {
    match fields.number("turns")? {
        0 => Err(format!("{what} takes no turns; it takes at least one").into()),
        turns => Ok(turns),
    }
}

/// What the client draws a level with: the naming its art follows, unless the level points at other
/// art.
fn read_sprite(kind: &str, number: usize, fields: &Fields<'_>) -> ScriptResult<String> {
    Ok(fields
        .optional_text("sprite")?
        .unwrap_or_else(|| format!("{kind}_{number}")))
}

/// Level `number` of the outpost `id`, of type `kind`.
fn read_outpost_level(
    id: &str,
    kind: &str,
    number: usize,
    definition: &Map,
) -> ScriptResult<BuildingLevel> {
    let what = format!("level {number} of `{id}`");
    let fields = Fields::new(
        &what,
        definition,
        &[
            "cost",
            "turns",
            "maintenance",
            "supply",
            "sight",
            "opens_land",
            "stops_rivals",
            "shelters",
            "sprite",
        ],
    )?;
    Ok(BuildingLevel {
        cost: fields.stocks("cost")?,
        turns: read_turns(&what, &fields)?,
        maintenance: fields.running("maintenance")?,
        production: BuildingProduction::new(),
        housing: 0,
        stores: Storage::new(),
        outpost: Some(OutpostLevel {
            opens: fields.optional_flag("opens_land")?.unwrap_or(false),
            ..read_outpost_figures(&fields)?
        }),
        sprite: read_sprite(kind, number, &fields)?,
    })
}

/// Level `number` of the template `id`, of type `kind`, extracting `deposit` if any. Only one that is
/// `settled`, in a settlement, houses people.
fn read_level(
    id: &str,
    kind: &str,
    deposit: Option<Resource>,
    settled: bool,
    number: usize,
    definition: &Map,
) -> ScriptResult<BuildingLevel> {
    let what = format!("level {number} of `{id}`");
    let mut known = vec![
        "cost",
        "turns",
        "maintenance",
        "production",
        "stores",
        "sprite",
    ];
    if settled {
        known.push("housing");
    }
    let fields = Fields::new(&what, definition, &known)?;
    let turns = read_turns(&what, &fields)?;
    let production = fields.quantities("production")?;
    // an extractor that extracts nothing is a typo, not a design
    if let Some(resource) = deposit
        && !production.get(&resource).is_some_and(|&amount| amount > 0)
    {
        return Err(format!(
            "{what} produces no {}, which `{id}` extracts",
            resource.name()
        )
        .into());
    }
    let level = BuildingLevel {
        cost: fields.stocks("cost")?,
        turns,
        maintenance: fields.running("maintenance")?,
        production,
        housing: if settled {
            fields.optional_number("housing")?.unwrap_or(0)
        } else {
            0
        },
        stores: fields.stocks("stores")?,
        outpost: None,
        sprite: read_sprite(kind, number, &fields)?,
    };
    if level.power_supply() > 0 && level.power_demand() > 0 {
        return Err(format!(
            "{what} both makes and draws electricity; write what it comes to, as one or the other"
        )
        .into());
    }
    Ok(level)
}

/// The levels of settlements, by name: every one of them, so that none is forgotten.
fn read_settlement_levels(definition: &Map) -> ScriptResult<SettlementLevels> {
    let stages = SettlementStage::LEVELS;
    let fields = Fields::new(
        "the table of settlement levels",
        definition,
        &stages.map(SettlementStage::name),
    )?;
    let levels = stages
        .iter()
        .map(|&stage| read_settlement_level(stage, &fields.map(stage.name())?))
        .collect::<ScriptResult<Vec<_>>>()?;
    // a level without a range among others with one would cut its nation off: a slip, not a rule
    let ranged = levels.iter().any(|level| level.supply.is_some());
    if let Some(at) = levels.iter().position(|level| level.supply.is_none())
        && ranged
    {
        return Err(format!(
            "settlement level `{}` has no `supply`, and others do; give one to every level, or to none",
            stages[at].name()
        )
        .into());
    }
    Ok(SettlementLevels::new(levels))
}

fn read_settlement_level(
    stage: SettlementStage,
    definition: &Map,
) -> ScriptResult<SettlementLevel> {
    let what = format!("settlement level `{}`", stage.name());
    // left out, a level houses anyone, takes any number of districts and draws nothing; and without a
    // `supply` at any, the game is played without
    let given = [
        "housing",
        "districts",
        "electricity",
        "supply",
        "recruits_above",
    ];
    let reached = ["people", "cost", "turns"];
    let founded = stage == SettlementStage::Foothold;
    // a settlement is founded a foothold: there is nothing to reach, so nothing to say of it
    let known: Vec<&str> = if founded {
        given.to_vec()
    } else {
        reached.into_iter().chain(given).collect()
    };
    let fields = Fields::new(&what, definition, &known)?;
    let open = SettlementLevel::default();
    let mut level = SettlementLevel {
        housing: fields.optional_number("housing")?.unwrap_or(open.housing),
        districts: read_district_cap(&what, &fields)?.unwrap_or(open.districts),
        power_demand: fields
            .optional_number("electricity")?
            .unwrap_or(open.power_demand),
        supply: fields.optional_number("supply")?,
        recruits_above: fields.optional_number("recruits_above")?,
        ..open
    };
    if !founded {
        level.people = fields.number("people")?;
        level.cost = fields.stocks("cost")?;
        level.turns = read_turns(&what, &fields)?;
    }
    Ok(level)
}

/// The most districts a level takes: as many whoever lives there, `districts: 4`, or more of them as
/// people come, `districts: #{ from: 4, to: 6, per: 1500 }`.
fn read_district_cap(what: &str, fields: &Fields<'_>) -> ScriptResult<Option<DistrictCap>> {
    let growing = fields
        .value("districts")
        .is_some_and(|value| value.is_map());
    if !growing {
        return Ok(fields.optional_number("districts")?.map(DistrictCap::flat));
    }
    let what = format!("{what}'s `districts`");
    let cap = fields.map("districts")?;
    let fields = Fields::new(&what, &cap, &["from", "to", "per"])?;
    let cap = DistrictCap {
        from: fields.number("from")?,
        to: fields.number("to")?,
        per: fields.number("per")?,
    };
    if cap.to < cap.from {
        return Err(format!("{what} go from {} down to {}", cap.from, cap.to).into());
    }
    if cap.per == 0 {
        return Err(format!("{what} take no people each; write how many `per` district").into());
    }
    Ok(Some(cap))
}

/// The figures people live by. One left out is zero: people who eat nothing, pay nothing, and
/// neither come nor leave.
fn read_people_rules(definition: &Map) -> ScriptResult<PeopleRules> {
    let what = "the population";
    let fields = Fields::new(
        what,
        definition,
        &[
            "per_food",
            "per_water",
            "per_credit",
            "per_research",
            "growth",
            "leaving",
            "fewest",
            "district_housing",
            "founders",
        ],
    )?;
    let percent = |key: &str| -> ScriptResult<u8> {
        match fields.optional_number::<u8>(key)?.unwrap_or(0) {
            percent @ 0..=100 => Ok(percent),
            percent => Err(format!("{what}'s `{key}` is in percent, not {percent}").into()),
        }
    };
    let figure = |key: &str| -> ScriptResult<u32> { Ok(fields.optional_number(key)?.unwrap_or(0)) };
    Ok(PeopleRules {
        per_food: figure("per_food")?,
        per_water: figure("per_water")?,
        per_credit: figure("per_credit")?,
        per_research: figure("per_research")?,
        growth: percent("growth")?,
        leaving: percent("leaving")?,
        fewest: figure("fewest")?,
        district_housing: figure("district_housing")?,
        founders: figure("founders")?,
    })
}

/// What laying roads asks: `cost`, a tile's on open plains; `rough`, how many times that elsewhere, and
/// `tiles_per_turn`, both 1 unless it says.
fn read_road_rules(definition: &Map) -> ScriptResult<RoadRules> {
    let what = "a road";
    let fields = Fields::new(what, definition, &["cost", "rough", "tiles_per_turn"])?;
    let count = |key: &str| -> ScriptResult<u8> {
        match fields.optional_number(key)? {
            Some(0) => Err(format!("{what}'s `{key}` is 0; it takes at least 1").into()),
            count => Ok(count.unwrap_or(1)),
        }
    };
    Ok(RoadRules {
        cost: fields.stocks("cost")?,
        rough: count("rough")?.into(),
        tiles_per_turn: count("tiles_per_turn")?,
    })
}

/// What fighting comes to: every figure of it is the scenario's to say, so none can be left out.
fn read_combat_rules(definition: &Map) -> ScriptResult<CombatRules> {
    let what = "combat";
    let fields = Fields::new(
        what,
        definition,
        &[
            "swing",
            "attacker_loses",
            "defender_loses",
            "defender_suppressed",
            "falls_back",
            "overruns",
            "cover",
            "armor",
            "pack",
            "zone_companies",
            "shortage",
        ],
    )?;
    let by_odds = |key: &str| -> ScriptResult<ByOdds> {
        let odds = format!("one for each of the odds from {WORST_ODDS} to {BEST_ODDS}");
        read_figures(&fields, what, key, &odds).map(ByOdds)
    };

    let cover = fields.map("cover")?;
    let cover = Fields::new(
        "combat's `cover`",
        &cover,
        &[
            "forest",
            "hills",
            "mountains",
            "rough_ice",
            "settlement",
            "dug_in",
        ],
    )?;
    let armor = fields.map("armor")?;
    let armor = Fields::new("combat's `armor`", &armor, &["open", "rough"])?;
    let shortage = fields.map("shortage")?;
    let shortage = Fields::new(
        "combat's `shortage`",
        &shortage,
        &["no_attack", "suppressed", "losing", "loses"],
    )?;
    let rules = CombatRules {
        swing: read_figures(&fields, what, "swing", "one for each swing from -2 to 2")?,
        attacker_loses: by_odds("attacker_loses")?,
        defender_loses: by_odds("defender_loses")?,
        defender_suppressed: by_odds("defender_suppressed")?,
        falls_back: by_odds("falls_back")?,
        overruns: by_odds("overruns")?,
        cover: Cover {
            forest: cover.number("forest")?,
            hills: cover.number("hills")?,
            mountains: cover.number("mountains")?,
            rough_ice: cover.number("rough_ice")?,
            settlement: cover.number("settlement")?,
            dug_in: cover.number("dug_in")?,
        },
        armor: Armor {
            open: armor.number("open")?,
            rough: armor.number("rough")?,
        },
        // none to those who hunt in packs, in a scenario that has none of them
        pack: fields.optional_number("pack")?.unwrap_or(0),
        zone_companies: fields.number("zone_companies")?,
        shortage: Shortage {
            no_attack: shortage.number("no_attack")?,
            suppressed: shortage.number("suppressed")?,
            losing: shortage.number("losing")?,
            loses: shortage.number("loses")?,
        },
    };
    rules.check()?;
    Ok(rules)
}

/// A list of exactly `N` small figures, `expected` saying which.
fn read_figures<const N: usize>(
    fields: &Fields<'_>,
    what: &str,
    key: &str,
    expected: &str,
) -> ScriptResult<[u8; N]> {
    let listed: Vec<INT> = fields.list(key, "numbers", "number")?;
    let figures = listed
        .iter()
        .map(|&figure| {
            u8::try_from(figure)
                .map_err(|_| format!("{what}'s `{key}` holds {figure}, which is out of range"))
        })
        .collect::<Result<Vec<u8>, _>>()?;
    let count = figures.len();
    figures.try_into().map_err(|_| {
        format!("{what}'s `{key}` holds {count} figures; it takes {N}, {expected}").into()
    })
}

/// The most a nation holds of the resources it names, `#{ oil: 100 }`.
fn read_storage(definition: &Map) -> ScriptResult<Storage> {
    let mut known = Resource::ALL.to_vec();
    known.retain(|resource| resource.is_stored());
    let names: Vec<&str> = known.iter().map(|resource| resource.name()).collect();
    let what = "the storage";
    let fields = Fields::new(what, definition, &names)?;
    let mut storage = Storage::new();
    for resource in known {
        if let Some(limit) = fields.optional_number(resource.name())? {
            storage.insert(resource, limit);
        }
    }
    // taxes come in wherever they fit: credits are no goods to find room for
    if storage.contains_key(&Resource::Credits) {
        return Err(format!("{what} limits credits, which take no room").into());
    }
    Ok(storage)
}

/// What the market trades, `#{ goods: #{ oil: #{ lot: 5, buy: 40, sell: 10 } } }`, and how its prices move, in
/// percent of the usual one: by a `step` for each lot, back by its `recovery` every turn, from the `lowest` to
/// the `highest`.
fn read_market(definition: &Map) -> ScriptResult<MarketRules> {
    let what = "the market";
    let fields = Fields::new(
        what,
        definition,
        &["goods", "step", "recovery", "lowest", "highest"],
    )?;
    let traded = fields.map("goods")?;
    let mut known = Resource::ALL.to_vec();
    // what they are paid with is no good, nor is what is never stored
    known.retain(|&resource| resource.is_stored() && resource != Resource::Credits);
    let names: Vec<&str> = known.iter().map(|resource| resource.name()).collect();
    let listed = Fields::new("the market's `goods`", &traded, &names)?;
    let mut goods = BTreeMap::new();
    for resource in known {
        let Some(good) = listed.optional_map(resource.name())? else {
            continue;
        };
        let what = format!("the market's {}", resource.label());
        let good = Fields::new(&what, &good, &["lot", "buy", "sell"])?;
        goods.insert(
            resource,
            Good {
                lot: good.number("lot")?,
                buy: good.number("buy")?,
                sell: good.number("sell")?,
            },
        );
    }
    let rules = MarketRules {
        goods,
        step: Rate::percent(fields.number("step")?),
        recovery: fields.number("recovery")?,
        lowest: Rate::percent(fields.number("lowest")?),
        highest: Rate::percent(fields.number("highest")?),
    };
    rules.check()?;
    Ok(rules)
}

/// What a technology costs unless it says: `#{ costs: [15, 50] }`, one figure a tier from the first.
fn read_research(definition: &Map) -> ScriptResult<Vec<u32>> {
    let what = "the research";
    let fields = Fields::new(what, definition, &["costs"])?;
    let costs: Vec<INT> = fields.list("costs", "numbers", "number")?;
    costs
        .into_iter()
        .map(|cost| {
            u32::try_from(cost)
                .map_err(|_| format!("{what}'s `costs` holds {cost}, which is out of range").into())
        })
        .collect()
}

/// A technology, as a scenario defines it.
#[derive(Clone, Debug)]
pub struct TechnologyDefinition {
    /// Its cost is still to be found when it gives none.
    technology: Technology,
    cost: Option<u32>,
}

/// `#{ id: "irrigation", name: "Irrigation", tier: 1, needs: [], unlocks: #{ buildings: #{ farm: 2 } } }`: a
/// technology of a `tier` costs what the tier does, unless it has a `cost` of its own.
fn read_technology(definition: &Map) -> ScriptResult<TechnologyDefinition> {
    let keys = ["id", "name", "tier", "needs", "cost", "unlocks", "effects"];
    let fields = Fields::new("a technology", definition, &keys)?;
    let id = fields.text("id")?;
    let what = format!("technology `{id}`");
    let fields = Fields::new(&what, definition, &keys)?;
    let tier = fields.number("tier")?;
    if tier == 0 {
        return Err(format!("{what} is of tier 0; the first is 1").into());
    }
    let named = |id: &String| SimulationID::new_abstract_id(id);
    let effects = fields.optional_map("effects")?.unwrap_or_default();
    let technology = Technology {
        id: named(&id),
        name: fields.text("name")?,
        tier,
        needs: fields.optional_texts("needs")?.iter().map(named).collect(),
        cost: 0,
        unlocks: match fields.optional_map("unlocks")? {
            Some(unlocks) => read_unlocks(&what, &unlocks)?,
            None => Vec::new(),
        },
        effects: read_effects(&what, &effects)?,
    };
    if technology.unlocks.is_empty() && technology.effects == Effects::default() {
        return Err(format!("{what} does nothing; give it `unlocks` or `effects`").into());
    }
    Ok(TechnologyDefinition {
        technology,
        cost: fields.optional_number("cost")?,
    })
}

/// What a technology lets a nation have: `#{ buildings: #{ mine: 2, farm: [2, 3] }, units: ["scout"] }`, the
/// levels of its buildings, those of outposts included, and the units it can raise.
fn read_unlocks(what: &str, unlocks: &Map) -> ScriptResult<Vec<Unlock>> {
    let what = format!("{what}'s `unlocks`");
    let fields = Fields::new(&what, unlocks, &["buildings", "units"])?;
    let mut read = Vec::new();
    for (id, levels) in fields.optional_map("buildings")?.unwrap_or_default() {
        let levels = levels
            .clone()
            .try_cast::<Array>()
            .unwrap_or_else(|| vec![levels]);
        for level in levels {
            let number = level.as_int().ok();
            let number = number.and_then(|level| u8::try_from(level).ok());
            read.push(Unlock::Building {
                template: SimulationID::new_abstract_id(&id),
                level: number
                    .ok_or_else(|| format!("{what} gives `{id}` level {level}, which is none"))?,
            });
        }
    }
    let units = fields.optional_texts("units")?;
    read.extend(units.iter().map(|id| Unlock::Unit {
        template: SimulationID::new_abstract_id(id),
    }));
    Ok(read)
}

/// How often a trait comes up unless it says, against the others it is drawn among.
const TRAIT_WEIGHT: u16 = 10;

fn read_trait(definition: &Map) -> ScriptResult<Trait> {
    let keys = ["id", "name", "kind", "effects", "excludes", "weight"];
    let fields = Fields::new("a trait", definition, &keys)?;
    let id = fields.text("id")?;
    let what = format!("trait `{id}`");
    let excluded = fields.optional_texts("excludes")?;
    Ok(Trait {
        name: fields.text("name")?,
        kind: read_trait_kind(&what, &fields.text("kind")?)?,
        effects: read_effects(&what, &fields.map("effects")?)?,
        excludes: excluded
            .iter()
            .map(|id| SimulationID::new_abstract_id(id))
            .collect(),
        weight: fields.optional_number("weight")?.unwrap_or(TRAIT_WEIGHT),
        id: SimulationID::new_abstract_id(&id),
    })
}

fn read_trait_kind(what: &str, name: &str) -> ScriptResult<TraitKind> {
    TraitKind::ALL
        .into_iter()
        .find(|kind| kind.name() == name)
        .ok_or_else(|| {
            let known = TraitKind::ALL.map(TraitKind::name).join(", ");
            format!("{what} is of kind `{name}`, which is none; it takes {known}").into()
        })
}

/// A culture: `places` and `leaders`, what the nations it is given to call their settlements and those who
/// lead them.
fn read_culture(definition: &Map) -> ScriptResult<Culture> {
    let fields = Fields::new("a culture", definition, &["id", "places", "leaders"])?;
    let id = fields.text("id")?;
    let what = format!("culture `{id}`");
    let places = read_names(&what, &fields, "places")?;
    let leaders = fields.map("leaders")?;
    let leaders = Fields::new(&what, &leaders, &["women", "men", "last"])?;
    Ok(Culture {
        places,
        leaders: LeaderNames {
            women: read_names(&what, &leaders, "women")?,
            men: read_names(&what, &leaders, "men")?,
            last: read_names(&what, &leaders, "last")?,
        },
        id: SimulationID::new_abstract_id(&id),
    })
}

/// Names to draw from: at least one, and none that would show as nothing.
fn read_names(what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<Vec<String>> {
    let names = fields.texts(key)?;
    if names.is_empty() {
        return Err(format!("{what}'s `{key}` is empty; it takes at least 1 name").into());
    }
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(format!("{what}'s `{key}` has a blank name").into());
    }
    Ok(names)
}

/// What mayors are made out of: `traits`, the kinds each of theirs is drawn among.
fn read_mayor_rules(definition: &Map) -> ScriptResult<MayorRules> {
    let fields = Fields::new("a mayor", definition, &["traits"])?;
    let traits: Vec<Array> = fields.list("traits", "lists of trait kinds", "list")?;
    Ok(MayorRules {
        traits: traits
            .into_iter()
            .map(|kinds| {
                let kinds = kinds.into_iter();
                kinds
                    .map(|kind| read_trait_kind("a mayor's trait", &kind.to_string()))
                    .collect()
            })
            .collect::<ScriptResult<_>>()?,
    })
}

/// Everything a scenario defined, in the order it did.
#[derive(Debug, Default)]
pub struct Definitions {
    pub units: Vec<UnitDefinition>,
    /// The outposts among them, which are buildings of their own kind.
    pub buildings: Vec<BuildingDefinition>,
    /// The levels of its settlements; none, and they stay the footholds they are founded as.
    pub settlement_levels: Option<SettlementLevels>,
    /// The figures its people live by; none, and nothing becomes of them.
    pub people_rules: Option<PeopleRules>,
    /// What laying roads asks; none, and none can be laid.
    pub road_rules: Option<RoadRules>,
    /// The most a nation holds of some resources; none, and there is no limit.
    pub storage: Option<Storage>,
    /// What it makes of the market; none, and nothing is traded.
    pub market_rules: Option<MarketRules>,
    /// What a technology of each tier costs, from the first.
    pub research: Option<Vec<u32>>,
    pub technologies: Vec<TechnologyDefinition>,
    /// What fighting comes to; none, and nobody does.
    pub combat_rules: Option<CombatRules>,
    /// The tiers its divisions go through; none, and they learn nothing.
    pub tiers: Option<Tiers>,
    /// What its nations' settlements and leaders are named out of.
    pub cultures: Vec<Culture>,
    pub traits: Vec<Trait>,
    /// What its mayors are made out of; none, and settlements run themselves.
    pub mayor_rules: Option<MayorRules>,
    pub events: Vec<EventDefinition>,
    pub event_clocks: Vec<SharedClock>,
    /// How many events come, and how often.
    pub event_pace: Option<IncidentPace>,
    /// What every side of raiders goes by, and the lairs of each; none, and there are no raiders.
    pub raiders: Option<RaiderRules>,
    pub lairs: Vec<LairDefinition>,
}

impl Definitions {
    fn add_building(&mut self, building: BuildingDefinition) -> ScriptResult<()> {
        if self.buildings.iter().any(|known| known.id == building.id) {
            return Err(format!("building template `{}` is defined twice", building.id).into());
        }
        self.buildings.push(building);
        Ok(())
    }

    /// Whether what it defined holds together, once all of it is: a trait may exclude one defined
    /// further down, and a building go with an outpost that is.
    pub fn check(&self) -> ScriptResult<()> {
        for building in &self.buildings {
            let limited = |resource: &Resource| {
                let storage = self.storage.as_ref();
                storage.is_some_and(|limits| limits.contains_key(resource))
            };
            let mut stored = building.levels.iter().flat_map(|level| level.stores.keys());
            if let Some(resource) = stored.find(|resource| !limited(resource)) {
                return Err(format!(
                    "building template `{}` stores {}, which the scenario sets no limit to",
                    building.id,
                    resource.name()
                )
                .into());
            }
            let Some(beside) = &building.beside else {
                continue;
            };
            let known = |other: &&BuildingDefinition| other.id == *beside && other.is_outpost();
            if !self.buildings.iter().any(|other| known(&other)) {
                return Err(format!(
                    "building template `{}` stands beside `{beside}`, which is no outpost the \
                     scenario defines",
                    building.id
                )
                .into());
            }
        }
        for had in &self.traits {
            let known = |id: &SimulationID| self.traits.iter().any(|other| other.id == *id);
            if let Some(unknown) = had.excludes.iter().find(|&id| !known(id)) {
                return Err(format!(
                    "trait `{}` excludes `{}`, which is no trait the scenario defines",
                    had.id.name(),
                    unknown.name()
                )
                .into());
            }
        }
        if self.mayor_rules.is_some() && self.cultures.is_empty() {
            return Err("the scenario defines mayors, and no culture to name them out of".into());
        }
        for kinds in self.mayor_rules.iter().flat_map(|rules| &rules.traits) {
            if !self.traits.iter().any(|had| kinds.contains(&had.kind)) {
                let kinds: Vec<&str> = kinds.iter().map(|kind| kind.name()).collect();
                return Err(format!(
                    "a mayor's trait is drawn among [{}], which no trait the scenario defines is",
                    kinds.join(", ")
                )
                .into());
            }
        }
        self.incident_table()?;
        self.raider_rules()?;
        self.technologies().map(|_| ())
    }

    /// What it makes of raiders, if it holds together: they live and fight with what it defines.
    pub fn raider_rules(&self) -> ScriptResult<Option<RaiderRules>> {
        let levels_of = |id: &SimulationID| {
            let mut outposts = self.buildings.iter().filter(|known| known.is_outpost());
            let outpost = outposts.find(|known| known.id == id.name());
            outpost.map(|known| known.levels.len())
        };
        let is_unit = |id: &SimulationID| self.units.iter().any(|known| known.id == id.name());
        rules_of(self.raiders.as_ref(), &self.lairs, levels_of, is_unit)
    }

    /// Its events and how they come, if they hold together.
    pub fn incident_table(&self) -> ScriptResult<IncidentTable> {
        let all = self.events.iter().map(|event| event.incident.clone());
        let pace = self.event_pace.unwrap_or_default();
        let table = IncidentTable::new(all.collect(), self.event_clocks.clone(), pace);
        Ok(table?)
    }

    /// What there is to research, each technology at its cost, if it holds together: it unlocks what the
    /// scenario defines, and can be reached.
    pub fn technologies(&self) -> ScriptResult<Technologies> {
        let costs = self.research.as_deref().unwrap_or_default();
        let technologies = self.technologies.iter().map(|defined| {
            let mut technology = defined.technology.clone();
            let (id, tier) = (technology.id.name(), technology.tier);
            for unlock in &technology.unlocks {
                self.check_unlock(id, unlock)?;
            }
            let usual = costs.get(usize::from(tier) - 1).copied();
            technology.cost = defined.cost.or(usual).ok_or_else(|| {
                format!(
                    "technology `{id}` has no `cost`, and `define_research` gives tier {tier} none"
                )
            })?;
            Ok(technology)
        });
        let technologies = technologies.collect::<ScriptResult<_>>()?;
        Ok(Technologies::new(technologies)?)
    }

    fn check_unlock(&self, technology: &str, unlock: &Unlock) -> ScriptResult<()> {
        let missing = match unlock {
            Unlock::Building { template, level } => {
                let mut known = self.buildings.iter();
                let known = known.find(|known| known.id == template.name());
                match known.map(|known| known.levels.len()) {
                    Some(levels) if (1..=levels).contains(&usize::from(*level)) => return Ok(()),
                    Some(levels) => format!(
                        "level {level} of `{}`, which goes from 1 to {levels}",
                        template.name()
                    ),
                    None => format!(
                        "`{}`, which is no building or outpost template the scenario defines",
                        template.name()
                    ),
                }
            }
            Unlock::Unit { template } => {
                if self.units.iter().any(|known| known.id == template.name()) {
                    return Ok(());
                }
                let template = template.name();
                format!("`{template}`, which is no unit template the scenario defines")
            }
        };
        Err(format!("technology `{technology}` unlocks {missing}").into())
    }
}

/// The handle a scenario's top level defines through. Shared, like `Orders`.
#[derive(Clone, Debug, Default)]
pub struct ScenarioHandle(Rc<RefCell<Definitions>>);

impl ScenarioHandle {
    /// Everything defined so far. Empties the handle.
    pub fn take(&self) -> Definitions {
        self.0.take()
    }
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<ScenarioHandle>("Scenario")
        .register_fn(
            "define_unit_template",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let unit = UnitDefinition::read(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.units.iter().any(|known| known.id == unit.id) {
                    return Err(format!("unit template `{}` is defined twice", unit.id).into());
                }
                definitions.units.push(unit);
                Ok(())
            },
        )
        .register_fn(
            "define_building_template",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let building = BuildingDefinition::read(&definition)?;
                scenario.0.borrow_mut().add_building(building)
            },
        )
        .register_fn(
            "define_outpost_template",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let outpost = BuildingDefinition::read_outpost(&definition)?;
                scenario.0.borrow_mut().add_building(outpost)
            },
        )
        .register_fn(
            "define_settlement_levels",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let levels = read_settlement_levels(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.settlement_levels.is_some() {
                    return Err("the settlement levels are defined twice".into());
                }
                definitions.settlement_levels = Some(levels);
                Ok(())
            },
        )
        .register_fn(
            "define_population",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_people_rules(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.people_rules.is_some() {
                    return Err("the population is defined twice".into());
                }
                definitions.people_rules = Some(rules);
                Ok(())
            },
        )
        .register_fn(
            "define_roads",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_road_rules(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.road_rules.is_some() {
                    return Err("the roads are defined twice".into());
                }
                definitions.road_rules = Some(rules);
                Ok(())
            },
        )
        .register_fn(
            "define_storage",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let storage = read_storage(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.storage.is_some() {
                    return Err("the storage is defined twice".into());
                }
                definitions.storage = Some(storage);
                Ok(())
            },
        )
        .register_fn(
            "define_market",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_market(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.market_rules.is_some() {
                    return Err("the market is defined twice".into());
                }
                definitions.market_rules = Some(rules);
                Ok(())
            },
        )
        .register_fn(
            "define_experience",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let tiers = read_tiers(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.tiers.is_some() {
                    return Err("experience is defined twice".into());
                }
                definitions.tiers = Some(tiers);
                Ok(())
            },
        )
        .register_fn(
            "define_research",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let costs = read_research(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.research.is_some() {
                    return Err("the research is defined twice".into());
                }
                definitions.research = Some(costs);
                Ok(())
            },
        )
        .register_fn(
            "define_technology",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let defined = read_technology(&definition)?;
                scenario.0.borrow_mut().technologies.push(defined);
                Ok(())
            },
        )
        .register_fn(
            "define_combat",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_combat_rules(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.combat_rules.is_some() {
                    return Err("combat is defined twice".into());
                }
                definitions.combat_rules = Some(rules);
                Ok(())
            },
        )
        .register_fn(
            "define_trait",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let defined = read_trait(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions
                    .traits
                    .iter()
                    .any(|known| known.id == defined.id)
                {
                    return Err(format!("trait `{}` is defined twice", defined.id.name()).into());
                }
                definitions.traits.push(defined);
                Ok(())
            },
        )
        .register_fn(
            "define_culture",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let culture = read_culture(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                let known = |known: &Culture| known.id == culture.id;
                if definitions.cultures.iter().any(known) {
                    return Err(format!("culture `{}` is defined twice", culture.id.name()).into());
                }
                definitions.cultures.push(culture);
                Ok(())
            },
        )
        .register_fn(
            "define_mayors",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_mayor_rules(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.mayor_rules.is_some() {
                    return Err("the mayors are defined twice".into());
                }
                definitions.mayor_rules = Some(rules);
                Ok(())
            },
        )
        // what every side of raiders goes by: see `raiders`
        .register_fn(
            "define_raiders",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let rules = read_raiders(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.raiders.is_some() {
                    return Err("the raiders are defined twice".into());
                }
                definitions.raiders = Some(rules);
                Ok(())
            },
        )
        // a side of them, by where it lives
        .register_fn(
            "define_lair",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let lair = LairDefinition::read(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                definitions.add_building(lair.building.clone())?;
                definitions.lairs.push(lair);
                Ok(())
            },
        )
        // something that happens to a nation, for it to answer: see `events`
        .register_fn(
            "define_event",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let event = EventDefinition::read(&definition)?;
                scenario.0.borrow_mut().events.push(event);
                Ok(())
            },
        )
        .register_fn(
            "define_event_clock",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let clock = read_clock(&definition)?;
                scenario.0.borrow_mut().event_clocks.push(clock);
                Ok(())
            },
        )
        .register_fn(
            "define_event_pace",
            |scenario: &mut ScenarioHandle, definition: Map| -> ScriptResult<()> {
                let pace = read_pace(&definition)?;
                let mut definitions = scenario.0.borrow_mut();
                if definitions.event_pace.is_some() {
                    return Err("the pace of events is defined twice".into());
                }
                definitions.event_pace = Some(pace);
                Ok(())
            },
        );
}

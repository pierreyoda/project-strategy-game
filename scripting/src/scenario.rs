//! A scenario: what a new game starts with.
//!
//! Not *where*: the nations generator sites the capitals and the borders, and the scenario answers,
//! for each slot it placed, who lives there and what they start with - and where their units stand, counted
//! from the capital, wherever that is. The world is written by the caller, never by the script - through
//! `WorldMut`, like everything else.

use std::{collections::BTreeSet, fmt, rc::Rc};

use rhai::{Array, Dynamic, EvalAltResult, FuncArgs, INT, Map, Scope};

use asterra_core::{
    game::{rng::GameRng, state::World},
    hex_map::coordinates::CubeCoords,
    simulation::{
        buildings::BuildingTemplate,
        combat::CombatRules,
        conquest::{Aftermath, BuildingsFate, ConquestRules, TakenSettlement},
        districts::{DistrictRules, DistrictSite, DistrictTerms},
        economy::ConstructionCosts,
        experience::Tiers,
        ids::SimulationID,
        incidents::table::IncidentTable,
        market::MarketRules,
        military::UnitTemplate,
        nations::Nation,
        outposts::OutpostRules,
        people::{mayors::MayorRules, names::Culture, rules::PeopleRules, traits::Trait},
        raiders::{
            Gathering, RaiderPace, RaiderRules,
            raids::{Sack, SackedSettlement},
        },
        research::Technologies,
        resources::{Resource, ResourceDataStore},
        roads::planning::RoadRules,
        settlements::{SettlementLevels, checked_name},
        storage::Storage,
    },
};

use crate::{
    api::{
        Definitions, Fields, LairDefinition, ScenarioHandle, ScriptRng, Surroundings,
        UnitDefinition,
    },
    engine::{
        CAPTURED, DISTRICT, EARNED, Hook, NATION, OUTPOST, REINFORCED, Runtime, SACKED,
        STARTING_UNITS, ScriptError, THREAT,
    },
    experience::ScriptedExperienceRules,
    incidents::ScriptedIncidentRules,
    script::Script,
};

/// What one nation starts as, as the scenario decided it for its slot.
#[derive(Debug)]
pub struct NationSetup {
    /// Identity, name, culture, stockpile, income and the electricity it has without a plant.
    pub nation: Nation,
    /// What its capital is called, when the scenario says; else it is named like any other settlement.
    pub capital: Option<String>,
    /// The people its capital starts with.
    pub population: u32,
}

/// A unit a nation starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartingUnit {
    pub template: SimulationID,
    /// Where it is to stand, counted from the capital: the scenario does not know where that is.
    pub from_capital: CubeCoords,
}

/// A scenario script, its top level run and its definitions collected.
pub struct Scenario {
    runtime: Rc<Runtime>,
    /// Shared with the rules it hands the game, which call its hooks long after the setup.
    script: Rc<Script>,
    definitions: Definitions,
}

impl Scenario {
    /// Run the scenario's top level, which defines the templates.
    pub(crate) fn load(runtime: Rc<Runtime>, script: Script) -> Result<Self, ScriptError> {
        let handle = ScenarioHandle::default();
        let mut scope = Scope::new();
        // a variable rather than a constant: Rhai refuses a method that takes `&mut` on a constant
        scope.push("scenario", handle.clone());
        let result = runtime.engine.run_ast_with_scope(&mut scope, &script.ast);
        // printed before a game exists, with no turn log to put it in
        runtime.take_printed();
        let definitions = handle.take();
        result
            .and_then(|()| definitions.check())
            .map_err(|error| runtime.describe(&script, *error))?;
        if definitions.raiders.is_some() {
            script.require(&THREAT)?;
            script.require(&SACKED)?;
        }
        if definitions.tiers.is_some() {
            script.require(&EARNED)?;
            script.require(&REINFORCED)?;
        }
        Ok(Self {
            definitions,
            runtime,
            script: Rc::new(script),
        })
    }

    pub fn unit_templates(&self) -> impl Iterator<Item = UnitTemplate> + '_ {
        self.definitions.units.iter().map(UnitDefinition::template)
    }

    pub fn building_templates(&self) -> impl Iterator<Item = BuildingTemplate> + '_ {
        self.definitions
            .buildings
            .iter()
            .map(|building| building.template())
    }

    /// What each level of its settlements takes and gives: footholds without limits, unless it
    /// says.
    pub fn settlement_levels(&self) -> SettlementLevels {
        self.definitions
            .settlement_levels
            .clone()
            .unwrap_or_default()
    }

    /// What its people pay, eat and house themselves in: nothing becomes of them, unless it says.
    pub fn people_rules(&self) -> PeopleRules {
        self.definitions.people_rules.unwrap_or_default()
    }

    /// What laying roads asks: none can be laid, unless it says.
    pub fn road_rules(&self) -> Option<RoadRules> {
        self.definitions.road_rules.clone()
    }

    /// The most a nation holds of some resources: there is no limit, unless it says.
    pub fn storage(&self) -> Storage {
        self.definitions.storage.clone().unwrap_or_default()
    }

    /// What it makes of the market: nothing is traded, unless it says.
    pub fn market_rules(&self) -> Option<MarketRules> {
        self.definitions.market_rules.clone()
    }

    /// What there is to research: nothing, unless it says.
    pub fn technologies(&self) -> Technologies {
        self.definitions
            .technologies()
            .expect("checked as it was loaded")
    }

    /// What fighting comes to: nobody does, unless it says.
    pub fn combat_rules(&self) -> Option<CombatRules> {
        self.definitions.combat_rules.clone()
    }

    /// The tiers its divisions go through, with what they learn and what they keep of it, through its
    /// `fn earned(division, deed)` and its `fn reinforced(division)`: nobody learns anything, unless it defines them.
    pub fn experience(&self) -> Option<(Tiers, ScriptedExperienceRules)> {
        let tiers = self.definitions.tiers.clone()?;
        let (earned, reinforced) = self.rule(&EARNED).zip(self.rule(&REINFORCED))?;
        Some((tiers, ScriptedExperienceRules { earned, reinforced }))
    }

    /// What its nations' settlements and leaders are named out of.
    pub fn cultures(&self) -> impl Iterator<Item = &Culture> {
        self.definitions.cultures.iter()
    }

    /// The traits its leaders may have.
    pub fn traits(&self) -> impl Iterator<Item = &Trait> {
        self.definitions.traits.iter()
    }

    /// What its mayors are made out of: settlements run themselves, unless it says.
    pub fn mayor_rules(&self) -> Option<MayorRules> {
        self.definitions.mayor_rules.clone()
    }

    /// What its districts cost, through its `fn district(settlement)`: none if it declares none,
    /// and then the game has no districts.
    pub fn district_rules(&self) -> Option<ScriptedDistrictRules> {
        self.rule(&DISTRICT).map(ScriptedDistrictRules)
    }

    /// How the price of its outposts rises, through its `fn outpost(nation)`: it does not, if it
    /// declares none.
    pub fn outpost_rules(&self) -> Option<ScriptedOutpostRules> {
        self.rule(&OUTPOST).map(ScriptedOutpostRules)
    }

    /// What becomes of a settlement that is taken, through its `fn captured(settlement)`: nothing ever is, if
    /// it declares none.
    pub fn conquest_rules(&self) -> Option<ScriptedConquestRules> {
        self.rule(&CAPTURED).map(ScriptedConquestRules)
    }

    /// What it makes of raiders, with how fast they grow and what they do, through its `fn threat(lair)` and its
    /// `fn sacked(settlement)`: there are none, unless it defines them.
    pub fn raiders(&self) -> Option<(RaiderRules, ScriptedRaiderPace)> {
        let rules = self.definitions.raider_rules();
        let rules = rules.expect("checked as it was loaded")?;
        let (threat, sacked) = self.rule(&THREAT).zip(self.rule(&SACKED))?;
        Some((rules, ScriptedRaiderPace { threat, sacked }))
    }

    /// The nations its sides of raiders are, in the order it defines them.
    pub fn raider_nations(&self) -> Vec<Nation> {
        let lairs = self.definitions.lairs.iter();
        lairs.map(LairDefinition::nation).collect()
    }

    /// What happens to its nations, and what it says of it: nothing ever does, if it defines no event.
    pub fn incidents(&self) -> Option<(IncidentTable, ScriptedIncidentRules)> {
        let events = &self.definitions.events;
        let table = self.definitions.incident_table();
        let table = table.expect("checked as it was loaded");
        (!table.is_empty()).then(|| {
            let (runtime, script) = (Rc::clone(&self.runtime), Rc::clone(&self.script));
            let rules = ScriptedIncidentRules::new(runtime, script, events.iter().cloned());
            (table, rules)
        })
    }

    /// A hook of the scenario's for the game to ask, if it declares it.
    fn rule(&self, hook: &'static Hook) -> Option<Rule> {
        self.script.declares(hook).then(|| Rule {
            runtime: Rc::clone(&self.runtime),
            script: Rc::clone(&self.script),
            hook,
        })
    }

    /// Who lives in `slot` - counted from 0, the local player's first - and what they start with.
    pub fn nation(&self, slot: usize) -> Result<NationSetup, ScriptError> {
        let nation = self.call(&NATION, (slot as INT,), "a map")?;
        self.setup(slot, &nation)
            .map_err(|error| self.runtime.describe(&self.script, *error))
    }

    /// The units a slot starts with, in the order they are to be placed: asked once its capital is on the
    /// planet, for the scenario to see what lies around it. What it leaves to chance is drawn from `rng`.
    pub fn starting_units(
        &self,
        slot: usize,
        world: &World,
        capital: CubeCoords,
        rng: GameRng,
    ) -> Result<Vec<StartingUnit>, ScriptError> {
        let args = (
            slot as INT,
            Surroundings::new(world, capital),
            ScriptRng::new(rng),
        );
        let roster: Array = self.call(&STARTING_UNITS, args, "an array of starting units")?;
        let units = roster.into_iter();
        units
            .map(|unit| self.starting_unit(slot, unit))
            .collect::<Result<_, _>>()
            .map_err(|error| self.runtime.describe(&self.script, *error))
    }

    fn setup(&self, slot: usize, nation: &Map) -> Result<NationSetup, Box<EvalAltResult>> {
        let what = format!("slot {slot}'s nation");
        let fields = Fields::new(
            &what,
            nation,
            &[
                "definition",
                "name",
                "culture",
                "capital",
                "population",
                "stockpile",
                "income",
            ],
        )?;
        let name = fields.text("name")?;
        let mut setup = Nation::new(
            SimulationID::new_abstract_id(&fields.text("definition")?),
            name,
        );
        setup.set_culture(self.culture(&what, fields.optional_text("culture")?)?);
        let stockpile = fields.stocks("stockpile")?;
        let mut income = fields.running("income")?;
        // the one income that does not flow into a stockpile: it is there every turn, and gone
        setup.set_power_supply(income.remove(&Resource::Electricity).unwrap_or(0));
        let resources = setup.resources_mut();
        // an income needs a stockpile to flow into, if only an empty one
        for resource in stockpile
            .keys()
            .chain(income.keys())
            .collect::<BTreeSet<_>>()
        {
            resources.replenish(*resource, stockpile.get(resource).copied().unwrap_or(0));
            if let Some(&income) = income.get(resource) {
                resources.set_income(*resource, income);
            }
        }

        let capital = fields.optional_text("capital")?;
        let capital = capital.as_deref().map(checked_name).transpose();
        let capital = capital.map_err(|refusal| {
            format!("{what}'s `capital` is no name for a settlement: {refusal}")
        })?;

        Ok(NationSetup {
            nation: setup,
            capital: capital.map(str::to_string),
            population: fields.optional_number("population")?.unwrap_or(0),
        })
    }

    /// A unit a slot starts with, `#{ unit: "guard", at: axial(1, 0) }`.
    fn starting_unit(
        &self,
        slot: usize,
        unit: Dynamic,
    ) -> Result<StartingUnit, Box<EvalAltResult>> {
        let unit = unit.try_cast_result::<Map>().map_err(|unit| {
            format!(
                "slot {slot}'s starting units must be maps like `#{{ unit: \"guard\", at: axial(1, 0) }}`, \
                 got {unit}"
            )
        })?;
        let what = format!("slot {slot}'s starting unit");
        let fields = Fields::new(&what, &unit, &["unit", "at"])?;
        let id = fields.text("unit")?;
        if !self.definitions.units.iter().any(|known| known.id == id) {
            return Err(format!(
                "slot {slot} starts with `{id}`, which is no unit template the scenario defines"
            )
            .into());
        }
        Ok(StartingUnit {
            template: SimulationID::new_abstract_id(&id),
            from_capital: fields.coords("at")?,
        })
    }

    /// The culture a nation is of: the one it names, or the only one there is. None, in a scenario that
    /// defines none.
    fn culture(
        &self,
        what: &str,
        named: Option<String>,
    ) -> Result<Option<SimulationID>, Box<EvalAltResult>> {
        let cultures = &self.definitions.cultures;
        let Some(named) = named else {
            return match cultures.as_slice() {
                [] => Ok(None),
                [only] => Ok(Some(only.id.clone())),
                _ => Err(format!("{what} needs `culture`: the scenario defines several").into()),
            };
        };
        let named = SimulationID::new_abstract_id(&named);
        if !cultures.iter().any(|culture| culture.id == named) {
            let named = named.name();
            return Err(format!(
                "{what} is of culture `{named}`, which is none the scenario defines"
            )
            .into());
        }
        Ok(Some(named))
    }

    /// Call a hook, and check it returned a `T`, described as `expected`.
    ///
    /// The top level is not run again: the definitions are in.
    fn call<T: Clone + 'static>(
        &self,
        hook: &Hook,
        args: impl FuncArgs,
        expected: &str,
    ) -> Result<T, ScriptError> {
        let result = self.runtime.engine.call_fn::<Dynamic>(
            &mut Scope::new(),
            &self.script.functions,
            hook.name,
            args,
        );
        // like at load: there is no turn log yet
        self.runtime.take_printed();
        let returned = result.map_err(|error| self.runtime.describe(&self.script, *error))?;
        let type_name = returned.type_name();
        returned
            .try_cast::<T>()
            .ok_or_else(|| ScriptError::Runtime {
                script: self.script.name.clone(),
                message: format!(
                    "`fn {}` must return {expected}, not {type_name}",
                    hook.signature
                ),
            })
    }
}

/// A hook of a scenario's that a game asks a rule of, long after it was set up.
pub(crate) struct Rule {
    runtime: Rc<Runtime>,
    script: Rc<Script>,
    hook: &'static Hook,
}

impl fmt::Debug for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the engine and the script's AST have nothing worth printing
        f.debug_struct("Rule")
            .field("script", &self.script.name)
            .field("hook", &self.hook.name)
            .finish_non_exhaustive()
    }
}

impl Rule {
    /// Hand the hook what it weighs, and read the map it returns. Refused with the reason it threw,
    /// or with what went wrong.
    fn ask<T>(
        &self,
        site: Map,
        read: impl FnOnce(&Map) -> Result<T, Box<EvalAltResult>>,
    ) -> Result<T, String> {
        let terms: Map = self.call((site,), "a map")?;
        // checked, so that `core`'s asserts never fire
        read(&terms)
            .map_err(|error| self.failure(thrown(&error).unwrap_or_else(|| error.to_string())))
    }

    /// Likewise with any number of things to weigh, for whatever `expected` says it returns.
    pub(crate) fn call<T: Clone + 'static>(
        &self,
        args: impl FuncArgs,
        expected: &str,
    ) -> Result<T, String> {
        let result = self.runtime.engine.call_fn::<Dynamic>(
            &mut Scope::new(),
            &self.script.functions,
            self.hook.name,
            args,
        );
        // a rule has no turn log of its own to print to
        self.runtime.take_printed();
        let returned = result.map_err(|error| self.refusal(error))?;
        let type_name = returned.type_name();
        returned.try_cast::<T>().ok_or_else(|| {
            self.failure(format!(
                "`fn {}` must return {expected}, not {type_name}",
                self.hook.signature
            ))
        })
    }

    /// Why the hook stopped: the reason it threw, when it refused on purpose; what went wrong, when
    /// it failed.
    fn refusal(&self, error: Box<EvalAltResult>) -> String {
        thrown(&error).unwrap_or_else(|| self.runtime.describe(&self.script, *error).to_string())
    }

    pub(crate) fn failure(&self, message: String) -> String {
        ScriptError::Runtime {
            script: self.script.name.clone(),
            message,
        }
        .to_string()
    }
}

/// What a district costs, as a scenario's `fn district(settlement)` says: the `DistrictRules` a
/// game is set up with.
///
/// The hook is handed `#{ districts, stage, capital, population }` - `stage` is the level the
/// settlement was raised to, "foothold" to "city"; `capital` whether its nation rules from it - and
/// returns `#{ cost, turns }`, or `throw`s why the settlement cannot have one, which is the
/// reason the order is refused with.
#[derive(Debug)]
pub struct ScriptedDistrictRules(Rule);

impl DistrictRules for ScriptedDistrictRules {
    fn terms(&self, site: &DistrictSite) -> Result<DistrictTerms, String> {
        let mut settlement = Map::new();
        settlement.insert("districts".into(), INT::from(site.districts).into());
        settlement.insert("stage".into(), site.stage.name().into());
        settlement.insert("capital".into(), site.capital.into());
        settlement.insert("population".into(), INT::from(site.population).into());
        self.0.ask(settlement, |terms| {
            let fields = Fields::new("a district's terms", terms, &["cost", "turns"])?;
            Ok(DistrictTerms {
                cost: fields.stocks("cost")?,
                turns: fields.number("turns")?,
            })
        })
    }
}

/// How the price of outposts rises, as a scenario's `fn outpost(nation)` says: the `OutpostRules` a
/// game is set up with.
///
/// The hook is handed `#{ outposts }`, how many the nation has already, and returns `#{ cost }`,
/// what the next one costs on top of its template's price - or `throw`s why it cannot have one
/// more.
#[derive(Debug)]
pub struct ScriptedOutpostRules(Rule);

impl OutpostRules for ScriptedOutpostRules {
    fn surcharge(&self, owned: u32) -> Result<ConstructionCosts, String> {
        let mut nation = Map::new();
        nation.insert("outposts".into(), INT::from(owned).into());
        self.0.ask(nation, |terms| {
            Fields::new("an outpost's surcharge", terms, &["cost"])?.stocks("cost")
        })
    }
}

/// What becomes of a settlement a rival takes, as a scenario's `fn captured(settlement)` says: the
/// `ConquestRules` a game is set up with.
///
/// The hook is handed `#{ stage, capital, population }`, as `fn district(settlement)` is, and returns
/// `#{ leaving, buildings }`: how many of its people leave, out of 100, none unless it says; and whether its
/// buildings are `"kept"`, as they are unless it says, or `"razed"`. It `throw`s why the settlement cannot be
/// taken.
#[derive(Debug)]
pub struct ScriptedConquestRules(Rule);

impl ConquestRules for ScriptedConquestRules {
    fn aftermath(&self, taken: &TakenSettlement) -> Result<Aftermath, String> {
        let mut settlement = Map::new();
        settlement.insert("stage".into(), taken.stage.name().into());
        settlement.insert("capital".into(), taken.capital.into());
        settlement.insert("population".into(), INT::from(taken.population).into());
        self.0.ask(settlement, |terms| {
            let what = "what becomes of a captured settlement";
            let fields = Fields::new(what, terms, &["leaving", "buildings"])?;
            let leaving = fields.optional_number("leaving")?.unwrap_or(0);
            if leaving > 100 {
                return Err(format!("{what}'s `leaving` is out of 100, not {leaving}").into());
            }
            let buildings = match fields.optional_text("buildings")? {
                Some(name) => BuildingsFate::ALL
                    .into_iter()
                    .find(|fate| fate.name() == name)
                    .ok_or_else(|| {
                        let known = BuildingsFate::ALL.map(BuildingsFate::name).join(" or ");
                        format!("{what}'s `buildings` are {known}, not `{name}`")
                    })?,
                None => BuildingsFate::Kept,
            };
            Ok(Aftermath { leaving, buildings })
        })
    }
}

/// How raiders grow and what they do, as a scenario's `fn threat(lair)` and `fn sacked(settlement)` say: the
/// `RaiderPace` a game is set up with.
///
/// The first is handed `#{ raiders, level, turn, settlements, people, industry, riches }` - whose lair it is and at
/// which level, and what the nation nearest to it has - and returns the strength it gathers in a turn. The second
/// is handed `#{ stage, capital, population }`, as `fn captured(settlement)` is, and returns `#{ stolen, leaving,
/// razed, strength }`: how much of each of its nation's stocks is carried off and how many of its people leave, out
/// of 100; how many of its buildings are razed; and the strength the raiders' lair gets from it.
#[derive(Debug)]
pub struct ScriptedRaiderPace {
    threat: Rule,
    sacked: Rule,
}

impl RaiderPace for ScriptedRaiderPace {
    fn gathered(&self, lair: &Gathering) -> Result<u32, String> {
        let mut site = Map::new();
        site.insert("raiders".into(), lair.side.name().into());
        site.insert("level".into(), INT::from(lair.level).into());
        site.insert("turn".into(), INT::from(lair.turn).into());
        let prey = lair.prey;
        for (key, figure) in [
            ("settlements", prey.settlements),
            ("people", prey.people),
            ("industry", prey.industry),
            ("riches", prey.riches),
        ] {
            site.insert(key.into(), INT::from(figure).into());
        }
        let strength: INT = self.threat.call((site,), "a whole number")?;
        u32::try_from(strength).map_err(|_| {
            let refused = format!("a lair gathers no strength like {strength}");
            self.threat.failure(refused)
        })
    }

    fn sacked(&self, sacked: &SackedSettlement) -> Result<Sack, String> {
        let mut settlement = Map::new();
        settlement.insert("stage".into(), sacked.stage.name().into());
        settlement.insert("capital".into(), sacked.capital.into());
        settlement.insert("population".into(), INT::from(sacked.population).into());
        self.sacked.ask(settlement, |terms| {
            let what = "what becomes of a sacked settlement";
            let fields = Fields::new(what, terms, &["stolen", "leaving", "razed", "strength"])?;
            let share = |name: &str, share: u32| {
                let is_share = u8::try_from(share).ok().filter(|&share| share <= 100);
                is_share.ok_or_else(|| format!("{what}'s `{name}` is out of 100, not {share}"))
            };
            let stolen = fields.stocks("stolen")?.into_iter();
            Ok(Sack {
                stolen: stolen
                    .map(|(resource, part)| Ok((resource, share("stolen", part)?)))
                    .collect::<Result<_, String>>()?,
                leaving: share("leaving", fields.optional_number("leaving")?.unwrap_or(0))?,
                razed: fields.optional_number("razed")?.unwrap_or(0),
                strength: fields.optional_number("strength")?.unwrap_or(0),
            })
        })
    }
}

/// What an error was thrown with - by the script's `throw`, or by a check of ours - through
/// however many of its functions it went up; `None` for an error the engine raised.
fn thrown(error: &EvalAltResult) -> Option<String> {
    let mut cause = error;
    while let EvalAltResult::ErrorInFunctionCall(_, _, inner, _) = cause {
        cause = inner;
    }
    match cause {
        EvalAltResult::ErrorRuntime(reason, _) => Some(reason.to_string()),
        _ => None,
    }
}

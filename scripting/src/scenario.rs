//! A scenario: what a new game starts with.
//!
//! Not *where*: the nations generator sites the capitals and the borders, and the scenario answers,
//! for each slot it placed, who lives there and what they start with. The world is written by the
//! caller, never by the script - through `WorldMut`, like everything else.

use std::{collections::BTreeSet, fmt, rc::Rc};

use rhai::{Array, CallFnOptions, Dynamic, EvalAltResult, INT, Map, Scope};

use asterra_core::simulation::{
    buildings::BuildingTemplate,
    combat::CombatRules,
    districts::{DistrictRules, DistrictSite, DistrictTerms},
    economy::ConstructionCosts,
    ids::SimulationID,
    market::MarketRules,
    military::UnitTemplate,
    nations::Nation,
    outposts::OutpostRules,
    people::{mayors::MayorRules, names::Culture, rules::PeopleRules, traits::Trait},
    resources::{Resource, ResourceDataStore},
    roads::planning::RoadRules,
    settlements::{SettlementLevels, checked_name},
    storage::Storage,
};

use crate::{
    api::{Definitions, Fields, ScenarioHandle, UnitDefinition},
    engine::{DISTRICT, Hook, NATION, OUTPOST, Runtime, STARTING_UNITS, ScriptError},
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
    /// The templates of the units it starts with, in the order they are to be placed.
    pub starting_units: Vec<SimulationID>,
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

    /// What fighting comes to: nobody does, unless it says.
    pub fn combat_rules(&self) -> Option<CombatRules> {
        self.definitions.combat_rules.clone()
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
        let nation = self.call(&NATION, slot, "a map")?;
        let roster = self.call(&STARTING_UNITS, slot, "an array of template IDs")?;
        self.setup(slot, &nation, roster)
            .map_err(|error| self.runtime.describe(&self.script, *error))
    }

    fn setup(
        &self,
        slot: usize,
        nation: &Map,
        roster: Array,
    ) -> Result<NationSetup, Box<EvalAltResult>> {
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
        let mut income = fields.quantities("income")?;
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

        let starting_units = roster
            .into_iter()
            .map(|unit| {
                let id = unit.clone().into_string().map_err(|_| {
                    format!("slot {slot}'s starting units must be template IDs, got {unit}")
                })?;
                if !self.definitions.units.iter().any(|known| known.id == id) {
                    return Err(format!(
                        "slot {slot} starts with `{id}`, which is no unit template the scenario defines"
                    ));
                }
                Ok(SimulationID::new_abstract_id(&id))
            })
            .collect::<Result<_, String>>()?;

        Ok(NationSetup {
            nation: setup,
            capital: capital.map(str::to_string),
            population: fields.optional_number("population")?.unwrap_or(0),
            starting_units,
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

    /// Call a hook with a slot, and check it returned a `T`, described as `expected`.
    ///
    /// The top level is not run again: the definitions are in.
    fn call<T: Clone + 'static>(
        &self,
        hook: &Hook,
        slot: usize,
        expected: &str,
    ) -> Result<T, ScriptError> {
        let result = self.runtime.engine.call_fn_with_options::<Dynamic>(
            CallFnOptions::new().eval_ast(false),
            &mut Scope::new(),
            &self.script.ast,
            hook.name,
            (slot as INT,),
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
struct Rule {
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
        let result = self.runtime.engine.call_fn_with_options::<Dynamic>(
            CallFnOptions::new().eval_ast(false),
            &mut Scope::new(),
            &self.script.ast,
            self.hook.name,
            (site,),
        );
        // a rule has no turn log of its own to print to
        self.runtime.take_printed();
        let returned = result.map_err(|error| self.refusal(error))?;
        let type_name = returned.type_name();
        let terms = returned.try_cast::<Map>().ok_or_else(|| {
            self.failure(format!(
                "`fn {}` must return a map, not {type_name}",
                self.hook.signature
            ))
        })?;
        // checked, so that `core`'s asserts never fire
        read(&terms)
            .map_err(|error| self.failure(thrown(&error).unwrap_or_else(|| error.to_string())))
    }

    /// Why the hook stopped: the reason it threw, when it refused on purpose; what went wrong, when
    /// it failed.
    fn refusal(&self, error: Box<EvalAltResult>) -> String {
        thrown(&error).unwrap_or_else(|| self.runtime.describe(&self.script, *error).to_string())
    }

    fn failure(&self, message: String) -> String {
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

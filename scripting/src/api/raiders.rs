//! What a scenario defines of raiders: the figures they all go by, and the lairs each side of them lives in.

use rhai::Map;

use asterra_core::simulation::{
    ids::SimulationID,
    nations::Nation,
    raiders::{Founding, LairLevel, Price, RaiderRules, Reach, Reward, Side},
};

use super::{ScriptResult, common::Fields, scenario::BuildingDefinition};

/// A side of raiders, with the building its lairs are.
#[derive(Clone, Debug)]
pub struct LairDefinition {
    /// The definition of its nation.
    pub raiders: SimulationID,
    name: String,
    /// What a lair is on the map: an outpost, which nobody can order.
    pub building: BuildingDefinition,
    side: Side,
}

/// What every side goes by: `#{ clear_of: 6, apart: 5, most: 4, gathers: 3, lasts: 12, at_once: 1, respite: 10,
/// spared: 15 }`. Its sides are for `define_lair` to say.
pub fn read_raiders(definition: &Map) -> ScriptResult<RaiderRules> {
    let fields = Fields::new(
        "the raiders",
        definition,
        &[
            "clear_of", "apart", "most", "gathers", "lasts", "at_once", "respite", "spared",
        ],
    )?;
    Ok(RaiderRules {
        clear_of: fields.number("clear_of")?,
        apart: fields.number("apart")?,
        most: fields.number("most")?,
        gathers: fields.number("gathers")?,
        lasts: fields.number("lasts")?,
        at_once: fields.number("at_once")?,
        respite: fields.number("respite")?,
        spared: fields.number("spared")?,
        ..RaiderRules::default()
    })
}

impl LairDefinition {
    pub fn read(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::new(
            "a lair",
            definition,
            &[
                "raiders", "name", "id", "type", "units", "near", "midway", "returns", "levels",
            ],
        )?;
        let id = fields.text("id")?;
        let units = fields.map("units")?;
        let units = units.iter().map(|(unit, price)| {
            let what = format!("what `{unit}` takes of `{id}`");
            let price = price
                .read_lock::<Map>()
                .ok_or_else(|| format!("{what} is a map like `#{{ strength: 100, level: 1 }}`"))?;
            let fields = Fields::new(&what, &price, &["strength", "level"])?;
            let price = Price {
                strength: fields.number("strength")?,
                level: fields.optional_number("level")?.unwrap_or(1),
            };
            Ok((SimulationID::new_abstract_id(unit), price))
        });
        let levels = fields.maps("levels")?;
        let levels = levels.iter().enumerate();
        let levels = levels.map(|(index, level)| read_level(&id, index + 1, level));
        let side = Side {
            lair: SimulationID::new_abstract_id(&id),
            units: units.collect::<ScriptResult<_>>()?,
            near: read_reach(&format!("where `{id}` is at first"), &fields, "near")?,
            midway: fields.optional_number("midway")?,
            returns: read_founding(&format!("how `{id}` returns"), &fields, "returns")?,
            levels: levels.collect::<ScriptResult<_>>()?,
        };
        Ok(Self {
            raiders: SimulationID::new_abstract_id(&fields.text("raiders")?),
            name: fields.text("name")?,
            building: BuildingDefinition::read_lair(definition)?,
            side,
        })
    }

    /// The nation this side is, as far as the rules go.
    pub fn nation(&self) -> Nation {
        Nation::new(self.raiders.clone(), self.name.clone()).as_raiders()
    }
}

/// Everything about raiders, if it holds together: `general` with the sides the lairs are of. `outposts` tells how many
/// levels one has, and `units` whether there is one.
pub fn rules_of(
    general: Option<&RaiderRules>,
    lairs: &[LairDefinition],
    outposts: impl Fn(&SimulationID) -> Option<usize>,
    units: impl Fn(&SimulationID) -> bool,
) -> ScriptResult<Option<RaiderRules>> {
    let Some(general) = general else {
        return match lairs {
            [] => Ok(None),
            [lair, ..] => Err(format!(
                "`{}` is a lair, and the scenario defines no raiders",
                lair.side.lair.name()
            )
            .into()),
        };
    };
    if lairs.is_empty() {
        return Err("the scenario defines raiders, and no lair for them".into());
    }
    let mut rules = general.clone();
    for lair in lairs {
        let side = rules.sides.insert(lair.raiders.clone(), lair.side.clone());
        if side.is_some() {
            let raiders = lair.raiders.name();
            return Err(format!("raiders `{raiders}` have two kinds of lairs").into());
        }
    }
    rules.check_against(outposts, units)?;
    Ok(Some(rules))
}

/// What level `number` of the lair `id` is for its raiders; what it is on the map is read along with the building.
fn read_level(id: &str, number: usize, definition: &Map) -> ScriptResult<LairLevel> {
    let what = format!("level {number} of `{id}`");
    let fields = Fields::new(&what, definition, &known_in_level())?;
    let reward = fields.optional_map("reward")?.unwrap_or_default();
    let found = format!("what is found in {what}");
    let reward = Fields::new(&found, &reward, &["goods", "research"])?;
    let guards = fields.optional_texts("guards")?;
    Ok(LairLevel {
        keeps: fields.number("keeps")?,
        sends: fields.number("sends")?,
        guards: guards
            .iter()
            .map(|guard| SimulationID::new_abstract_id(guard))
            .collect(),
        rises_after: fields.optional_number("rises_after")?,
        spreads: read_founding(&format!("how {what} spreads"), &fields, "spreads")?,
        reward: Reward {
            goods: reward.stocks("goods")?,
            research: reward.optional_number("research")?.unwrap_or(0),
        },
    })
}

/// What a level of a lair is on the map, and for its raiders.
pub fn known_in_level() -> Vec<&'static str> {
    let on_the_map = ["supply", "sight", "stops_rivals", "shelters", "sprite"];
    let for_raiders = [
        "keeps",
        "sends",
        "guards",
        "rises_after",
        "spreads",
        "reward",
    ];
    on_the_map.into_iter().chain(for_raiders).collect()
}

/// How far something is, `#{ nearest: 6, farthest: 10 }`, in movement points.
fn read_reach(what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<Option<Reach>> {
    let Some(reach) = fields.optional_map(key)? else {
        return Ok(None);
    };
    let fields = Fields::new(what, &reach, &["nearest", "farthest"])?;
    Ok(Some(Reach {
        nearest: fields.number("nearest")?,
        farthest: fields.number("farthest")?,
    }))
}

/// When and where a lair is founded, `#{ after: 40, nearest: 5, farthest: 7 }`.
fn read_founding(what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<Option<Founding>> {
    let Some(founding) = fields.optional_map(key)? else {
        return Ok(None);
    };
    let fields = Fields::new(what, &founding, &["after", "nearest", "farthest"])?;
    Ok(Some(Founding {
        after: fields.number("after")?,
        nearest: fields.number("nearest")?,
        farthest: fields.number("farthest")?,
    }))
}

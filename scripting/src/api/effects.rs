//! Effects, as scripts write them: what moves the figures of a settlement.
//!
//! ```rhai
//! effects: #{ taxes: percent(10), production: #{ metals: percent(20), electricity: 1 } }
//! ```
//!
//! A figure goes by the name it is defined with - a building level's `production`, the population's
//! `growth` - and `percent(n)` moves it by a share of itself, a plain number by so many units. Of a
//! figure there are several of, a map says which; one value alone moves them all.
//!
//! Whatever a script comes to define that has effects reads them with `read_effects`, for all of them to
//! be written alike.

use rhai::{Dynamic, Engine, INT, Map};

use asterra_core::simulation::effects::{Effects, Modifier, Stat};

use super::ScriptResult;

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Modifier>("Modifier")
        .register_fn("percent", |percent: INT| -> ScriptResult<Modifier> {
            // more than all of it is a slip, and so is twenty times it
            i32::try_from(percent)
                .ok()
                .filter(|percent| (-100..=2_000).contains(percent))
                .map(Modifier::percent)
                .ok_or_else(|| {
                    format!("percent({percent}) is out of range: from -100, all of it, to 2000")
                        .into()
                })
        });
}

/// The effects `what` has, out of the map a script gives them as.
pub fn read_effects(what: &str, effects: &Map) -> ScriptResult<Effects> {
    let mut moves = Vec::new();
    for (figure, by) in effects {
        let stats: Vec<Stat> = Stat::all().filter(|stat| stat.figure() == figure).collect();
        if stats.is_empty() {
            return Err(format!(
                "{what} moves `{figure}`, which is no figure of a settlement; it takes {}",
                listed(Stat::all().map(Stat::figure))
            )
            .into());
        }
        let Some(each) = by.read_lock::<Map>() else {
            let modifier = read_modifier(what, figure, by)?;
            moves.extend(stats.into_iter().map(|stat| (stat, modifier)));
            continue;
        };
        for (of, by) in each.iter() {
            let named = format!("{figure}.{of}");
            let Some(&stat) = stats.iter().find(|stat| stat.of() == Some(of)) else {
                let known = listed(stats.iter().filter_map(|stat| stat.of()));
                return Err(match known.as_str() {
                    "" => format!("{what} moves `{named}`, but there is one `{figure}` only"),
                    _ => format!("{what} moves `{named}`; `{figure}` takes {known}"),
                }
                .into());
            };
            moves.push((stat, read_modifier(what, &named, by)?));
        }
    }
    Ok(moves.into_iter().collect())
}

fn read_modifier(what: &str, figure: &str, by: &Dynamic) -> ScriptResult<Modifier> {
    if let Some(modifier) = by.clone().try_cast::<Modifier>() {
        return Ok(modifier);
    }
    by.as_int()
        .ok()
        .and_then(|units| i32::try_from(units).ok())
        .map(Modifier::units)
        .ok_or_else(|| {
            format!("{what} moves `{figure}` by {by}, which is neither units nor `percent(n)`")
                .into()
        })
}

/// Names in the order they come, each of them once.
fn listed(names: impl Iterator<Item = &'static str>) -> String {
    let mut listed: Vec<&str> = Vec::new();
    for name in names {
        if !listed.contains(&name) {
            listed.push(name);
        }
    }
    listed.join(", ")
}

#[cfg(test)]
mod tests {
    use asterra_core::simulation::{
        effects::{Effects, Modifier, Project, Stat},
        resources::Resource,
    };
    use rhai::{Engine, EvalAltResult, Map};

    use super::{read_effects, register};
    use crate::api::ScriptResult;

    fn read(script: &str) -> ScriptResult<Effects> {
        let mut engine = Engine::new();
        register(&mut engine);
        read_effects("trait `it`", &engine.eval::<Map>(script)?)
    }

    fn refusal(script: &str) -> String {
        match *read(script).expect_err("must be refused") {
            EvalAltResult::ErrorRuntime(message, _) => message.to_string(),
            EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => inner.to_string(),
            other => panic!("refused with `{other}` rather than a message"),
        }
    }

    #[test]
    fn test_a_figure_moves_by_a_share_of_itself_or_by_units() {
        let read = read(
            "#{ taxes: percent(10), growth: -1,
                production: #{ metals: percent(20), electricity: 1 },
                cost: #{ districts: percent(-25) } }",
        );
        let written = [
            (Stat::Taxes, Modifier::percent(10)),
            (Stat::Growth, Modifier::units(-1)),
            (Stat::Production(Resource::Metals), Modifier::percent(20)),
            (Stat::Production(Resource::Electricity), Modifier::units(1)),
            (Stat::Cost(Project::District), Modifier::percent(-25)),
        ];
        assert_eq!(read.unwrap(), written.into_iter().collect());
        assert_eq!(
            super::read_effects("it", &Map::new()).unwrap(),
            Effects::default()
        );
    }

    #[test]
    fn test_a_value_alone_moves_every_one_of_a_figure() {
        let written = Project::ALL.map(|project| (Stat::Turns(project), Modifier::units(-1)));
        assert_eq!(
            read("#{ turns: -1 }").unwrap(),
            written.into_iter().collect()
        );
    }

    /// Whatever effects can move, a script can write.
    #[test]
    fn test_every_figure_can_be_written() {
        for stat in Stat::all() {
            let script = match stat.of() {
                Some(of) => format!("#{{ {}: #{{ {of}: 3 }} }}", stat.figure()),
                None => format!("#{{ {}: 3 }}", stat.figure()),
            };
            let written = [(stat, Modifier::units(3))];
            assert_eq!(
                read(&script).unwrap(),
                written.into_iter().collect(),
                "{script}"
            );
        }
    }

    #[test]
    fn test_what_is_written_wrong_is_refused_with_what_it_takes() {
        assert_eq!(
            refusal("#{ tax: 1 }"),
            "trait `it` moves `tax`, which is no figure of a settlement; it takes production, \
             maintenance, cost, turns, meals, taxes, growth, leaving, housing, electricity, supply, \
             sight"
        );
        assert_eq!(
            refusal("#{ cost: #{ roads: 1 } }"),
            "trait `it` moves `cost.roads`; `cost` takes buildings, districts, levels"
        );
        assert_eq!(
            refusal("#{ growth: #{ people: 1 } }"),
            "trait `it` moves `growth.people`, but there is one `growth` only"
        );
        assert_eq!(
            refusal("#{ production: #{ food: \"10%\" } }"),
            "trait `it` moves `production.food` by 10%, which is neither units nor `percent(n)`"
        );
        assert!(refusal("#{ taxes: percent(-101) }").contains("percent(-101) is out of range"));
    }
}

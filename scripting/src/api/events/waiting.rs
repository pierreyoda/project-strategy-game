//! The events that wait for a nation's answer, as the script that plays for it sees them: what its player would be
//! shown, and no more.

use rhai::{Array, Dynamic, INT, Map};

use asterra_core::{
    game::ai::NationView,
    simulation::{
        incidents::{Subject, Waiting, consequences::Consequence},
        resources::{Resource, ResourceQuantity},
    },
};

use super::super::view::{amounts, effects_figures, id, template_name};

#[derive(Debug)]
pub struct WaitingEvent {
    event: Waiting,
    /// What each of its options comes to, in the order it has them.
    options: Vec<Vec<Consequence>>,
}

/// Every one of a nation's, the oldest first.
pub fn events_of(view: &NationView<'_>) -> Vec<WaitingEvent> {
    let waiting = view.waiting_events().into_iter();
    waiting
        .map(|(event, options)| WaitingEvent {
            event: event.clone(),
            options,
        })
        .collect()
}

impl WaitingEvent {
    /// `#{ event: 3, id: "crowded_quarters", title: "No room left", about: "settlement", settlement: 2, options: [..] }`,
    /// `event` being what `orders.answer` takes. Each option has its `id`, its `text`, its `cost`, why it is `closed` or
    /// `()`, and what it `does`.
    pub fn to_dynamic(&self) -> Dynamic {
        let event = &self.event;
        let mut figures = Map::new();
        figures.insert("event".into(), INT::from(event.number).into());
        figures.insert("id".into(), template_name(&event.incident).into());
        figures.insert("title".into(), event.scene.title.as_str().into());
        figures.insert("about".into(), event.subject.kind().name().into());
        match event.subject {
            Subject::Nation => {}
            Subject::Settlement(settlement) => {
                figures.insert("settlement".into(), id(settlement).into());
            }
            Subject::Unit(unit) => {
                figures.insert("unit".into(), id(unit).into());
            }
        }
        let options = event.scene.choices.iter().zip(&self.options);
        let options = options.map(|(choice, does)| {
            let mut option = Map::new();
            option.insert("id".into(), choice.id.as_str().into());
            option.insert("text".into(), choice.text.as_str().into());
            option.insert("cost".into(), amounts(&choice.cost));
            let closed = choice.closed.as_deref();
            option.insert(
                "closed".into(),
                closed.map_or(Dynamic::UNIT, |reason| reason.into()),
            );
            option.insert("does".into(), listed(does).into());
            Dynamic::from_map(option)
        });
        figures.insert("options".into(), options.collect::<Array>().into());
        Dynamic::from_map(figures)
    }
}

/// A list of consequences, each `#{ kind: "gain", .. }` with its figures, but for those nobody is told of.
fn listed(list: &[Consequence]) -> Array {
    list.iter().filter_map(figures_of).collect()
}

fn figures_of(consequence: &Consequence) -> Option<Dynamic> {
    let mut figures = Map::new();
    let mut put = |key: &str, value: Dynamic| {
        figures.insert(key.into(), value);
    };
    let moved = |resource: Resource, amount: ResourceQuantity| {
        let name: Dynamic = resource.name().into();
        (name, INT::from(amount).into())
    };
    let kind = match consequence {
        &Consequence::Gain {
            resource,
            amount,
            lost,
        } => {
            let (resource, amount) = moved(resource, amount);
            put("resource", resource);
            put("amount", amount);
            // for want of room
            put("lost", INT::from(lost).into());
            "gain"
        }
        &Consequence::Lose { resource, amount } => {
            let (resource, amount) = moved(resource, amount);
            put("resource", resource);
            put("amount", amount);
            "lose"
        }
        &Consequence::People { settlement, change } => {
            put("settlement", id(settlement).into());
            // how many, a share of them having been worked out
            put("change", INT::from(change.units).into());
            "people"
        }
        Consequence::Lasting {
            settlement,
            turns,
            effects,
        } => {
            // `()` for all it has
            put(
                "settlement",
                settlement.map_or(Dynamic::UNIT, |settlement| id(settlement).into()),
            );
            put("turns", INT::from(*turns).into());
            put("effects", effects_figures(effects).into());
            "effects"
        }
        Consequence::Unit {
            template,
            settlement,
        } => {
            put("template", template_name(template).into());
            put("settlement", id(*settlement).into());
            "unit"
        }
        &Consequence::Companies { unit, change } => {
            put("unit", id(unit).into());
            put("change", INT::from(change).into());
            "companies"
        }
        &Consequence::ReplaceMayor { settlement } => {
            put("settlement", id(settlement).into());
            "replace_mayor"
        }
        &Consequence::Research { points, lost } => {
            put("points", INT::from(points).into());
            // for want of anything to learn
            put("lost", INT::from(lost).into());
            "research"
        }
        Consequence::Truce {
            raiders,
            turns,
            strength,
        } => {
            put("raiders", template_name(raiders).into());
            put("turns", INT::from(*turns).into());
            // what it gives a lair of theirs
            put("strength", INT::from(*strength).into());
            "truce"
        }
        Consequence::Chance {
            percent,
            then,
            otherwise,
        } => {
            put("percent", INT::from(*percent).into());
            put("then", listed(then).into());
            put("otherwise", listed(otherwise).into());
            "chance"
        }
        // that there is something, and nothing of what
        Consequence::Unknown(_) => "unknown",
        Consequence::Nothing => "nothing",
        Consequence::Follow { turns, .. } => {
            // that there is more to come, and when
            put("turns", INT::from(*turns).into());
            "follow"
        }
        Consequence::Remember { .. } => return None,
    };
    put("kind", kind.into());
    Some(Dynamic::from_map(figures))
}

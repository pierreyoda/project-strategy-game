//! What an alerts script raises: `alerts.raise(#{...})`.
//!
//! Read strictly, like a scenario's definitions: a field it does not take, or a name that leads
//! nowhere, is an error that says what is expected.

use std::{cell::RefCell, rc::Rc};

use rhai::{Engine, Map};

use crate::alerts::{
    Alert, AlertFigure, AlertLevel, AlertPanel, AlertPlace, AlertRow, AlertSubject, SettlementPage,
};

use super::{Fields, ScriptResult, coords, entity_id};

const LEVELS: &[(&str, AlertLevel)] = &[
    ("critical", AlertLevel::Critical),
    ("warning", AlertLevel::Warning),
    ("notice", AlertLevel::Notice),
];
const PANELS: &[(&str, AlertPanel)] = &[
    ("electricity", AlertPanel::Electricity),
    ("research", AlertPanel::Research),
];
const PAGES: &[(&str, SettlementPage)] = &[
    ("districts", SettlementPage::Districts),
    ("balance", SettlementPage::Balance),
    ("people", SettlementPage::People),
    ("divisions", SettlementPage::Divisions),
    ("mayor", SettlementPage::Mayor),
];

/// The alerts raised during one call.
///
/// A shared handle, so that the host still holds what was raised when the script stops on an error
/// halfway through: those alerts stand all the same.
#[derive(Clone, Debug, Default)]
pub struct Alerts(Rc<RefCell<Vec<Alert>>>);

impl Alerts {
    /// Everything raised so far, in order. Empties the handle.
    pub fn take(&self) -> Vec<Alert> {
        self.0.take()
    }

    fn raise(&self, alert: Alert) -> ScriptResult<()> {
        let mut raised = self.0.borrow_mut();
        if raised.iter().any(|other| other.id == alert.id) {
            return Err(format!("alert `{}` is raised twice", alert.id).into());
        }
        raised.push(alert);
        Ok(())
    }
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Alerts>("Alerts")
        .register_fn(
            "raise",
            |alerts: &mut Alerts, alert: Map| -> ScriptResult<()> { alerts.raise(read(&alert)?) },
        );
}

fn read(alert: &Map) -> ScriptResult<Alert> {
    // named in its errors as soon as it has a name
    let what = alert
        .get("id")
        .map_or("an alert".to_string(), |id| format!("alert `{id}`"));
    let fields = Fields::new(
        &what,
        alert,
        &[
            "id", "level", "icon", "title", "figure", "text", "rows", "opens",
        ],
    )?;
    Ok(Alert {
        id: fields.text("id")?,
        level: one_of(&what, "level", &fields.text("level")?, LEVELS)?,
        icon: fields.text("icon")?,
        title: fields.text("title")?,
        figure: fields.optional_text("figure")?,
        text: fields.optional_text("text")?,
        rows: list(&fields, "rows", |row| read_row(&what, row))?,
        opens: list(&fields, "opens", |place| read_place(&what, place))?,
    })
}

/// `#{ settlement | building | division, tile | label, note, value, of }`, or `change` in place of `value` and `of`.
fn read_row(alert: &str, row: &Map) -> ScriptResult<AlertRow> {
    let what = format!("a row of {alert}");
    let fields = Fields::new(
        &what,
        row,
        &[
            "settlement",
            "building",
            "division",
            "tile",
            "label",
            "note",
            "value",
            "of",
            "change",
        ],
    )?;
    let subject = match (
        fields.optional_number("settlement")?,
        fields.optional_number("building")?,
        fields.optional_text("division")?,
        fields.optional_text("label")?,
    ) {
        (Some(settlement), None, None, None) => {
            AlertSubject::Settlement(entity_id(settlement, "settlement")?)
        }
        (None, Some(building), None, None) => {
            AlertSubject::Building(entity_id(building, "building")?)
        }
        (None, None, Some(kind), None) => AlertSubject::Division {
            kind,
            tile: coords::from_map(&fields.map("tile")?)?,
        },
        (None, None, None, Some(label)) => AlertSubject::Text(label),
        _ => {
            return Err(format!(
                "{what} takes one of `settlement`, `building`, `division` and `label`"
            )
            .into());
        }
    };
    if fields.value("tile").is_some() && !matches!(subject, AlertSubject::Division { .. }) {
        return Err(format!("{what} takes a `tile` for a `division` only").into());
    }
    let figure = match (
        fields.optional_number("value")?,
        fields.optional_number("of")?,
        fields.optional_number("change")?,
    ) {
        (None, None, None) => None,
        (Some(value), of, None) => Some(AlertFigure::Amount { value, of }),
        (None, None, Some(change)) => Some(AlertFigure::Change(change)),
        _ => {
            return Err(
                format!("{what} takes a `value`, with or without `of`, or a `change`").into(),
            );
        }
    };
    Ok(AlertRow {
        subject,
        note: fields.optional_text("note")?,
        figure,
    })
}

/// `#{ panel: "electricity" }`, `#{ unit: 7 }`, `#{ settlement: 3, page: "people" }`, or
/// `#{ tile: offset(4, 2) }`.
fn read_place(alert: &str, place: &Map) -> ScriptResult<AlertPlace> {
    let what = format!("a place {alert} opens");
    let fields = Fields::new(
        &what,
        place,
        &["panel", "unit", "settlement", "page", "tile"],
    )?;
    if let Some(tile) = fields.optional_map("tile")?
        && place.len() == 1
    {
        return Ok(AlertPlace::Tile(coords::from_map(&tile)?));
    }
    match (
        fields.optional_text("panel")?,
        fields.optional_number("unit")?,
        fields.optional_number("settlement")?,
        fields.optional_text("page")?,
    ) {
        (Some(panel), None, None, None) => {
            Ok(AlertPlace::Panel(one_of(&what, "panel", &panel, PANELS)?))
        }
        (None, Some(unit), None, None) => Ok(AlertPlace::Unit(entity_id(unit, "unit")?)),
        (None, None, Some(settlement), Some(page)) => Ok(AlertPlace::Settlement {
            settlement: entity_id(settlement, "settlement")?,
            page: one_of(&what, "page", &page, PAGES)?,
        }),
        _ => Err(format!(
            "{what} is a `panel`, a `unit`, a `tile`, or a `settlement` and its `page`"
        )
        .into()),
    }
}

/// The maps under `key`, each read by `read`; none when the key is left out.
fn list<T>(
    fields: &Fields<'_>,
    key: &str,
    read: impl Fn(&Map) -> ScriptResult<T>,
) -> ScriptResult<Vec<T>> {
    if fields.value(key).is_none() {
        return Ok(Vec::new());
    }
    fields.maps(key)?.iter().map(read).collect()
}

/// What `name` stands for among the names `key` takes.
fn one_of<T: Copy>(what: &str, key: &str, name: &str, known: &[(&str, T)]) -> ScriptResult<T> {
    known
        .iter()
        .find(|(known, _)| *known == name)
        .map(|&(_, value)| value)
        .ok_or_else(|| {
            let names: Vec<&str> = known.iter().map(|&(name, _)| name).collect();
            format!(
                "{what} has no {key} `{name}`; it takes {}",
                names.join(", ")
            )
            .into()
        })
}

//! What a nation's player is alerted to, as the alerts scripts say.
//!
//! An alert is a figure of speech over what the nation already knows: a script reads the nation's view
//! and says what is worth a look, how pressing it is, in which words, and where to go to see to it. It
//! gives no order and draws no random number, so it changes nothing of a game or of its replay - which
//! is what lets it run whenever the player is shown the world, after every order.

use std::{cell::Cell, rc::Rc};

use rhai::{Dynamic, Scope};

use asterra_core::{
    game::ai::NationView,
    hex_map::coordinates::CubeCoords,
    simulation::ids::{BuildingId, SettlementId, UnitId},
};

use crate::{
    api::{Alerts, ScriptView},
    engine::{ALERTS, Runtime, ScriptError},
    script::Script,
};

/// How pressing an alert is, the most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertLevel {
    /// Something is going wrong now.
    Critical,
    /// Something soon will, or is held back.
    Warning,
    /// Something could be done.
    Notice,
}

/// A panel of the interface an alert leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertPanel {
    Electricity,
    Research,
}

/// A side of a settlement an alert leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlementPage {
    Districts,
    Balance,
    People,
    Divisions,
    Mayor,
}

/// Where an alert leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertPlace {
    Panel(AlertPanel),
    Settlement {
        settlement: SettlementId,
        page: SettlementPage,
    },
    /// A unit, where it stands on the map.
    Unit(UnitId),
    /// A place on the map, whatever is there.
    Tile(CubeCoords),
}

/// What a line of an alert is about. Something of the game is told by its ID: what it is called is the
/// interface's to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlertSubject {
    Settlement(SettlementId),
    Building(BuildingId),
    /// A division, which may be no more: told by its template's type, and by the tile it was on.
    Division {
        kind: String,
        tile: CubeCoords,
    },
    Text(String),
}

/// The figure at the end of a line, which the interface writes as it writes its others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertFigure {
    /// So much, out of so much when there is a most.
    Amount { value: i64, of: Option<i64> },
    /// So much more, or less.
    Change(i64),
}

/// A line of an alert's details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertRow {
    pub subject: AlertSubject,
    /// What there is to add to its name: "in 2 turns".
    pub note: Option<String>,
    pub figure: Option<AlertFigure>,
}

/// Something worth its nation's player's attention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    /// What it is from one time to the next, `script/id`: no two raised together share one.
    pub id: String,
    pub level: AlertLevel,
    /// The icon it is shown with, by the name the interface has for it.
    pub icon: String,
    pub title: String,
    /// The gist of it in figures: "2 settlements".
    pub figure: Option<String>,
    pub text: Option<String>,
    pub rows: Vec<AlertRow>,
    /// Where it leads, one after the other.
    pub opens: Vec<AlertPlace>,
}

/// What the alerts scripts said at one time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlertsReport {
    pub alerts: Vec<Alert>,
    /// What they printed, and the errors they stopped on.
    pub log: Vec<String>,
}

/// The alerts scripts of a game: any number of them, each adding its own to the rest.
pub struct AlertScripts {
    runtime: Rc<Runtime>,
    scripts: Vec<AlertScript>,
}

pub(crate) struct AlertScript {
    pub script: Script,
    /// Whether it was once taken for an endless loop. Run again, every order would wait for it to be
    /// stopped again.
    runaway: Cell<bool>,
}

impl AlertScript {
    pub fn new(script: Script) -> Self {
        Self {
            script,
            runaway: Cell::new(false),
        }
    }
}

impl AlertScripts {
    pub(crate) fn new(runtime: Rc<Runtime>, scripts: Vec<AlertScript>) -> Self {
        Self { runtime, scripts }
    }

    /// What there is to alert the nation's player to, as things stand.
    ///
    /// A script that fails takes nothing down with it: what it had raised stands, the other scripts run,
    /// and the reason is in the log.
    pub fn raise(&self, view: &NationView<'_>) -> AlertsReport {
        let mut report = AlertsReport::default();
        if self.scripts.is_empty() {
            return report;
        }
        let view = ScriptView::without_ground(view);
        for AlertScript { script, runaway } in &self.scripts {
            if runaway.get() {
                continue;
            }
            let raised = Alerts::default();
            let result = self.runtime.engine.call_fn::<Dynamic>(
                &mut Scope::new(),
                &script.ast,
                ALERTS.name,
                (view.clone(), raised.clone()),
            );
            let name = &script.name;
            let printed = self.runtime.take_printed();
            report
                .log
                .extend(printed.iter().map(|line| format!("{name}: {line}")));
            if let Err(error) = result {
                let error = self.runtime.describe(script, *error);
                runaway.set(matches!(error, ScriptError::Runaway { .. }));
                report.log.push(error.to_string());
            }
            report
                .alerts
                .extend(raised.take().into_iter().map(|alert| Alert {
                    id: format!("{name}/{}", alert.id),
                    ..alert
                }));
        }
        report
    }
}

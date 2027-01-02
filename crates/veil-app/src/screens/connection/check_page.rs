//! The connection check's page: what will be tested, then one row for each step.
//!
//! Invariants:
//! - Opening the page does nothing. Only its button touches the network.
//! - It never says that hosting works: that needs a second device, and the last row says so.

use std::time::Duration;

use eframe::egui::{Spinner, Ui};

use super::check::{Outcome, Row};
use super::page::{Pinned, announce, narrow};
use super::status_row::status_row;
use super::{Form, View};
use crate::app::VeilApp;
use crate::parts::button::{Button, Size, centred_link, pair};
use crate::parts::chip::Meaning;
use crate::parts::layout::{self, bar, form as shape};
use crate::parts::row::group;
use crate::parts::{page, text};
use crate::theme::{DANGER_TEXT, LINK, MUTED, S2, S4, Type, WARN};

/// The two buttons on the desktop, in the middle of the page.
const ACTIONS: f32 = 400.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    Run,
    Cancel,
    Report,
}

pub(super) fn show(app: &mut VeilApp, ui: &mut Ui, form: &mut Form) {
    let saved_local = app.connection.saved.local_only;
    // The saved Local only stays a limit until another choice is saved.
    let save_first = saved_local && !form.draft.local_only;
    let phone = shape(ui.ctx()) == layout::Form::Phone;
    let mut pressed = None;
    let foot = phone.then(|| Pinned::new(ui, "check"));
    let back = page::page(
        ui,
        "connection-check",
        "Connection check",
        "Connection",
        page::PAGE_WIDTH,
        |ui| {
            if save_first {
                text::coloured(
                    ui,
                    "Save changes first to allow internet tests.",
                    Type::Secondary,
                    WARN,
                );
            } else if form.dirty() {
                text::muted(ui, "Tests this draft without saving it.", Type::Secondary);
            } else {
                text::muted(ui, "Tests your saved settings.", Type::Secondary);
            }
            ui.add_space(S2);
            if form.check.running() {
                checking(ui);
            }
            if let Some(rows) = &form.check.result {
                results(ui, rows);
            }
            if !phone {
                ui.add_space(S2);
                narrow(ui, ACTIONS, |ui| pressed = actions(ui, form, save_first));
            }
        },
    );
    if let Some(foot) = foot {
        foot.show(ui, page::PAGE_WIDTH, |ui| {
            pressed = actions(ui, form, save_first)
        });
    }
    match pressed {
        Some(Press::Run) => {
            let started = form.check.start(&form.draft, saved_local, ui.ctx().clone());
            if let Err(problems) = started {
                // The field that needs mending is on the page before.
                form.show_problems(problems);
                form.view = View::Settings;
            }
        }
        Some(Press::Cancel) => form.check.clear(),
        Some(Press::Report) => app.diagnostics.open_check(),
        None => {}
    }
    if back {
        form.view = View::Settings;
    }
}

fn checking(ui: &mut Ui) {
    bar(ui, 32.0, |ui| {
        ui.add(Spinner::new().size(S4).color(LINK));
        let line = text::muted(ui, "Checking…", Type::Secondary);
        announce(ui, line.id);
    });
    ui.ctx().request_repaint_after(Duration::from_millis(100));
}

fn results(ui: &mut Ui, rows: &[Row]) {
    let failed = rows.iter().filter(|row| row.outcome == Outcome::Failed);
    let failed = failed.count();
    let summary = if failed > 0 {
        let line = match failed {
            1 => format!("{n} issue found", n = 1),
            n => format!("{n} issues found"),
        };
        text::coloured(ui, &line, Type::Button, DANGER_TEXT)
    } else {
        text::label(ui, "Checks complete", Type::Button)
    };
    announce(ui, summary.id);
    group(ui, |ui| {
        for row in rows {
            let mark = match row.outcome {
                Outcome::Passed => Some(Meaning::Good),
                Outcome::Failed => Some(Meaning::Bad),
                Outcome::Note => None,
            };
            status_row(ui, mark, row.label, &row.detail(), "");
        }
        status_row(
            ui,
            Some(Meaning::Warn),
            "Hosting",
            "Join from a second device",
            "Hosting has not been verified. Join from a second device to check the incoming path.",
        );
    });
    text::centred(
        ui,
        "A helper answering does not prove hosting permission, admission or media delivery.",
        Type::Small,
        MUTED,
    );
}

fn actions(ui: &mut Ui, form: &Form, save_first: bool) -> Option<Press> {
    if form.check.running() {
        let cancel = Button::secondary("Cancel check").size(Size::Panel).wide();
        return cancel.show(ui).clicked().then_some(Press::Cancel);
    }
    let run = |label| {
        Button::primary(label)
            .size(Size::Panel)
            .enabled(!save_first)
    };
    if form.check.result.is_none() {
        let run = run("Test these settings").wide().show(ui);
        return run.clicked().then_some(Press::Run);
    }
    let again = run("Run again");
    let (report, again) = if shape(ui.ctx()) == layout::Form::Phone {
        let report = centred_link(ui, "Connection report");
        (report, again.wide().show(ui))
    } else {
        pair(
            ui,
            Button::secondary("Connection report").size(Size::Panel),
            again,
        )
    };
    if report.clicked() {
        Some(Press::Report)
    } else {
        again.clicked().then_some(Press::Run)
    }
}

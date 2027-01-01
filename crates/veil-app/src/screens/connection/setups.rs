//! Which saved setup is being edited, its name, and the list to load, add or remove one.
//!
//! Invariants:
//! - Loading a setup only edits it. Save makes it the one your next call uses.
//! - Nothing in the list works while there are unsaved edits, so none are lost.
//! - Default has no Remove, and the setup in use cannot be removed.

use eframe::egui::{Frame, Margin, Ui};

use super::{Form, SaveProblem};
use crate::connection::{DEFAULT_SETUP, MAX_SETUP_NAME, MAX_SETUPS, Settings, Store};
use crate::parts::button::{Button, danger_link};
use crate::parts::field::Field;
use crate::parts::layout::{self, form as shape};
use crate::parts::row::{Row, group};
use crate::parts::{menu, overlay, text};
use crate::theme::{S2, S3, S4, S5, Type};

const WIDTH: f32 = 340.0;
const SETUP_HELP: &str = "Keep a named setup for each network or VPS. Load one to edit it; Save changes makes it active for your next call. New setup copies the current fields. Default keeps blank servers: to use your own, choose New setup from Default under Servers. Discard edits before loading another setup.";

/// The setup in use, in a few words for the end of a row, such as "Office · Own servers".
pub(crate) fn in_use(ui: &Ui, store: &Store) -> String {
    described(ui, store.active_name(), &store.saved)
}

/// A setup's name and how it connects. The phone has room for the name only.
fn described(ui: &Ui, name: &str, settings: &Settings) -> String {
    if shape(ui.ctx()) == layout::Form::Phone {
        return name.to_owned();
    }
    format!("{name} · {}", route(settings))
}

fn route(settings: &Settings) -> &'static str {
    let own = [&settings.rendezvous, &settings.forwarder];
    if settings.local_only {
        "Local only"
    } else if own.iter().any(|server| !server.trim().is_empty()) {
        "Own servers"
    } else {
        "Internet + local"
    }
}

/// The Setup row with its list, and the name of any setup but Default.
pub(super) fn show(ui: &mut Ui, form: &mut Form, store: &mut Store) {
    let value = match form.setup_id {
        Some(_) => described(ui, &form.baseline_name, &form.baseline),
        None => String::from("New setup"),
    };
    let row = group(ui, |ui| {
        let row = Row::new("Setup").value(&value).hint(SETUP_HELP).nav(ui);
        if form.setup_id != Some(DEFAULT_SETUP) {
            name(ui, form);
        }
        row
    });
    menu::menu(ui, &row, "Setup", WIDTH, |ui| list(ui, form, store));
    if form.edited() {
        form.remove_confirm = false;
    }
    if form.remove_confirm {
        remove(ui, form, store);
    }
}

fn name(ui: &mut Ui, form: &mut Form) {
    let margin = Margin {
        left: S5 as i8,
        right: S5 as i8,
        top: 0,
        bottom: S4 as i8,
    };
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = S2;
        text::muted(ui, "Setup name", Type::Small);
        let entered = Field::new(&mut form.setup_name, "Setup name")
            .hint("Work VPS")
            .limit(MAX_SETUP_NAME)
            .show(ui);
        if std::mem::take(&mut form.name_next) {
            entered.response.request_focus();
        }
        if entered.response.changed() {
            form.saved = false;
            form.save_error = None;
        }
    });
}

fn list(ui: &mut Ui, form: &mut Form, store: &Store) {
    let edited = form.edited();
    if edited {
        let margin = Margin::symmetric(S3 as i8, S2 as i8);
        Frame::new().inner_margin(margin).show(ui, |ui| {
            text::muted(
                ui,
                "Save or discard edits before loading another setup.",
                Type::Small,
            );
        });
    }
    for setup in store.setups() {
        let name = setup.name.as_str();
        let active = format!("{name} · Active");
        let label = if setup.id == store.active_id() {
            &active
        } else {
            name
        };
        let row = Row::new(label)
            .value(route(&setup.settings))
            .enabled(!edited)
            .tick(ui, form.setup_id == Some(setup.id));
        if row.clicked() {
            form.load_setup(store, setup.id);
            ui.close();
        }
    }
    menu::separator(ui);
    let full = store.setups().len() >= MAX_SETUPS;
    let mut new = Row::new("New setup").enabled(!edited && !full);
    if full {
        new = new.detail("Keep up to 16 saved setups. Remove one first.");
    }
    if new.action(ui).clicked() {
        form.new_setup();
        ui.close();
    }
    let Some(id) = form.setup_id.filter(|id| *id != DEFAULT_SETUP) else {
        return;
    };
    let active = id == store.active_id();
    let mut remove = Row::new("Remove setup").enabled(!edited && !active);
    if active {
        remove = remove.detail("Switch to another setup before removing this one.");
    }
    if remove.danger(ui).clicked() {
        form.remove_confirm = true;
        ui.close();
    }
}

/// Asks before a setup goes. Closing keeps it.
fn remove(ui: &Ui, form: &mut Form, store: &mut Store) {
    let (mut keep, mut gone) = (false, false);
    let open = overlay::overlay(
        ui,
        "remove-setup",
        "Remove this setup?",
        "Cancel",
        overlay::DIALOG,
        |ui| {
            text::label(ui, &form.baseline_name, Type::Body);
            ui.add_space(S2);
            // The destructive choice is a link under the button, never beside it (BTN-02).
            keep = Button::secondary("Keep setup").wide().show(ui).clicked();
            gone = danger_link(ui, "Remove").clicked();
        },
    );
    if gone && let Some(id) = form.setup_id {
        match store.remove_setup(id) {
            Ok(()) => form.load_setup(store, store.active_id()),
            Err(problem) => form.save_error = Some(SaveProblem::Setup(problem)),
        }
    }
    form.remove_confirm &= open && !keep && !gone;
}

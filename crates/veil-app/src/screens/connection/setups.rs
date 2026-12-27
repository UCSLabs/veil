//! Which saved setup is being edited, its name, and the list to load, add or remove one.
//!
//! Invariants:
//! - Loading a setup only edits it. Save makes it the one your next call uses.
//! - Nothing in the list works while there are unsaved edits, so none are lost.
//! - Default has no Remove, and the setup in use cannot be removed.

use eframe::egui::{Frame, Margin, Ui};

use super::{Form, SaveProblem};
use crate::connection::{DEFAULT_SETUP, MAX_SETUP_NAME, MAX_SETUPS, Settings, Store};
use crate::parts::button::{Button, pair};
use crate::parts::field::Field;
use crate::parts::layout::{self, form as shape};
use crate::parts::row::{Row, group};
use crate::parts::{menu, overlay, text};
use crate::theme::{S2, S3, S4, S5, Type};

const WIDTH: f32 = 340.0;
const SETUP_HELP: &str = "Keep a named setup for each network or VPS. Load one to edit it; Save changes makes it active for your next call. New setup copies the current fields. Default keeps blank servers: to save servers from it, give them a new name. Discard edits before loading another setup.";

/// The setup in use, in a few words for the end of a row, such as "Office · Own servers".
pub(crate) fn in_use(ui: &Ui, store: &Store) -> String {
    described(ui, store.active_id(), store.active_name(), &store.saved)
}

/// A setup's name and how it connects. The phone has room for the name only.
fn described(ui: &Ui, id: u64, name: &str, settings: &Settings) -> String {
    let shown = shown_name(id, name);
    // A row translates its value, so a name that is also one of Veil's own words never stands
    // alone there: a setup called "Home" stays "Home" in Hebrew.
    let chosen = id != DEFAULT_SETUP && crate::i18n::tr(name) != name;
    if shape(ui.ctx()) == layout::Form::Phone && !chosen {
        return shown.to_owned();
    }
    format!("{shown} · {}", crate::i18n::tr(route(settings)))
}

fn shown_name(id: u64, name: &str) -> &str {
    if id == DEFAULT_SETUP {
        crate::i18n::tr(name)
    } else {
        name
    }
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
        Some(id) => described(ui, id, &form.baseline_name, &form.baseline),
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
        let name = shown_name(setup.id, &setup.name);
        let active = crate::i18n::trf("{name} · Active", &[("name", name)]);
        let label = if setup.id == store.active_id() {
            &active
        } else {
            name
        };
        let row = Row::named(label)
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
            text::name(ui, &form.baseline_name, Type::Body);
            ui.add_space(S2);
            let (first, second) = pair(
                ui,
                Button::secondary("Keep setup"),
                Button::danger("Remove"),
            );
            (keep, gone) = (first.clicked(), second.clicked());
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

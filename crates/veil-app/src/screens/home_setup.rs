//! The connection setup on Home: a chip that names it, and the saved setups it opens, in a menu on
//! the desktop and a sheet on the phone.
//!
//! Invariants:
//! - Trouble comes first on the chip, so a long name cannot push it out of sight, and the list
//!   the chip opens says it too.
//! - It tells what is saved, never that a call will get through. Only an explicit check says a
//!   server can be reached, and a chip in need of a look says so in words, not by its dot alone.
//! - Unless the address is hidden, the tooltip says that people in a call may see it.
//! - Choosing a setup is the only thing here that changes one.

use eframe::egui::{Response, Ui};

use crate::connection::{DEFAULT_SETUP, Field, Settings, Setup, Store};
use crate::engine::plan::NetConfig;
use crate::parts::chip::{self, Meaning};
use crate::parts::menu;
use crate::parts::overlay;
use crate::parts::row::{Row, inset_group};
use crate::theme::S2;

/// Wide enough for a setup's name and its kind.
const MENU: f32 = 340.0;

const ADDRESS_SEEN: &str =
    "Direct connections are allowed when joining. Other participants may see your IP address.";

pub(super) enum Action {
    Activate(u64),
    Manage,
    Report,
}

/// What the chip shows.
#[derive(Debug, PartialEq, Eq)]
struct Summary {
    label: String,
    meaning: Meaning,
    /// The rest of the setup, for the tooltip.
    hint: String,
}

/// What kind of calls the settings make, in a word or two.
fn kind(local_only: bool, own_servers: bool) -> &'static str {
    match (local_only, own_servers) {
        (true, _) => "Local only",
        (false, true) => "Own servers",
        (false, false) => "Internet + local",
    }
}

fn kind_of(settings: &Settings) -> &'static str {
    let own = [&settings.rendezvous, &settings.forwarder];
    let own = own.iter().any(|server| !server.trim().is_empty());
    kind(settings.local_only, own)
}

fn summary(store: &Store) -> Summary {
    let config = store.summary_config();
    let (kind, servers) = match &config {
        Ok(config) => (
            kind(
                config.local_only,
                config.rendezvous.is_some() || config.forwarder.is_some(),
            ),
            server_status(store, config),
        ),
        Err(_) => (kind_of(&store.saved), "Not checked"),
    };
    let mut label = format!("{} · {}", store.active_name(), kind);
    let problem = match (&store.problem, &config) {
        (Some(problem), _) => Some(problem.clone()),
        (None, Err(problem)) => Some(problem.to_string()),
        (None, Ok(_)) => None,
    };
    let trouble = match &problem {
        Some(_) => Some("Check settings"),
        None => Some(servers).filter(|servers| *servers == CHECK_FAILED),
    };
    if let Some(trouble) = trouble {
        label = format!("{trouble} · {label}");
    }
    let hidden = match &config {
        Ok(config) => config.relay_only,
        Err(_) => store.saved.hide_address,
    };
    let joining = if hidden {
        "Address hidden"
    } else {
        "Direct allowed"
    };
    let facts = [
        ("Joining", joining),
        ("Servers", servers),
        ("Hosting", "Not verified"),
    ];
    let mut lines = Vec::from_iter(problem);
    lines.extend(facts.map(|(what, state)| format!("{what}: {state}")));
    if !hidden {
        lines.push(ADDRESS_SEEN.to_owned());
    }
    Summary {
        label,
        meaning: match trouble {
            Some(_) => Meaning::Warn,
            None => Meaning::Good,
        },
        hint: lines.join("\n"),
    }
}

/// The chip that names the setup in use. `mirrored` is the screen's direction.
pub(super) fn chip(ui: &mut Ui, mirrored: bool, store: &Store) -> Response {
    let summary = summary(store);
    chip::status(ui, mirrored, &summary.label, summary.meaning, &summary.hint)
}

/// The desktop's menu of saved setups, opened by the chip.
pub(super) fn menu(ui: &Ui, chip: &Response, store: &Store) -> Option<Action> {
    let action = menu::menu(ui, chip, "Setup", MENU, |ui| {
        menu::heading(ui, "Setup");
        let chosen = setups(ui, store);
        menu::separator(ui);
        let action = chosen.or(manage(ui, store).then_some(Action::Manage));
        if action.is_some() {
            ui.close();
        }
        action
    });
    action.flatten()
}

/// The same on the phone, with the connection report. Returns false once it is closed.
pub(super) fn sheet(ui: &Ui, store: &Store) -> (bool, Option<Action>) {
    let mut action = None;
    let open = overlay::overlay(ui, "setups", "Setup", "Done", overlay::DIALOG, |ui| {
        action = inset_group(ui, |ui| setups(ui, store));
        ui.add_space(S2);
        inset_group(ui, |ui| {
            if manage(ui, store) {
                action = Some(Action::Manage);
            }
            if Row::new("Connection report").nav(ui).clicked() {
                action = Some(Action::Report);
            }
        });
    });
    (open, action)
}

/// A row for each saved setup. Pressing the one in use only tries a save that failed again.
fn setups(ui: &mut Ui, store: &Store) -> Option<Action> {
    let mut action = None;
    for setup in store.setups() {
        let mut row = Row::new(&setup.name).value(row_value(setup));
        if setup.id == DEFAULT_SETUP {
            row = row.hint("Default always stays, so the defaults are one load away.");
        }
        let active = setup.id == store.active_id();
        if row.tick(ui, active).clicked() {
            action = Some(Action::Activate(setup.id));
        }
    }
    action
}

/// Default is Veil's own settings and is always there. If it only makes local calls, that is what
/// matters.
fn row_value(setup: &Setup) -> &'static str {
    if setup.id == DEFAULT_SETUP && !setup.settings.local_only {
        "Always here"
    } else {
        kind_of(&setup.settings)
    }
}

fn manage(ui: &mut Ui, store: &Store) -> bool {
    let overrides = Field::ALL
        .iter()
        .any(|field| std::env::var(field.env()).is_ok_and(|value| !value.trim().is_empty()));
    let problem = store.problem.clone();
    let failed = store
        .summary_config()
        .is_ok_and(|config| server_status(store, &config) == CHECK_FAILED);
    let mut row = if problem.is_some() {
        Row::new("Review connection settings")
    } else if overrides {
        Row::new("Manage · environment overrides")
    } else {
        Row::new("Manage connections")
    };
    let hint = problem.unwrap_or_else(|| {
        "Add, rename, remove or test saved setups. Saving a setup makes it active for your next call."
            .to_owned()
    });
    if failed {
        row = row.detail("Check failed: a server did not answer.");
    }
    row.hint(&hint).nav(ui).clicked()
}

const CHECK_FAILED: &str = "Check failed";

/// What is known about the servers. Only a recent check of these same settings counts.
fn server_status(store: &Store, config: &NetConfig) -> &'static str {
    if config.local_only {
        return "Off";
    }
    if config.rendezvous.is_none() && config.forwarder.is_none() {
        return "Built in";
    }
    let checked = store.checked.as_ref().filter(|checked| {
        checked.config == *config && checked.at.elapsed() < std::time::Duration::from_secs(300)
    });
    match checked.and_then(|checked| checked.servers_reachable) {
        Some(true) => "Reachable",
        Some(false) => CHECK_FAILED,
        None => "Not checked",
    }
}

pub(super) fn apply(app: &mut crate::app::VeilApp, action: Action) {
    match action {
        // The setup in use is saved again only if the last save did not reach the disk.
        Action::Activate(id)
            if id == app.connection.active_id() && app.connection.problem.is_none() => {}
        Action::Activate(id) => match app.connection.activate(id) {
            Ok(()) => {
                app.nearby.stop();
                app.updates
                    .set_network_allowed(!app.connection.saved.local_only);
                app.data_use.set(app.connection.saved.data_use);
                match &app.connection.problem {
                    Some(problem) => app.home_error = Some(problem.clone()),
                    None => app.home_error = None,
                }
            }
            Err(problem) => {
                let cause = match &problem {
                    crate::connection::SaveError::Fields(_) => {
                        "This setup has invalid fields. Open Connection to fix them."
                    }
                    crate::connection::SaveError::Conflict(why) => why,
                    crate::connection::SaveError::Setup(why) => why,
                };
                app.home_error = Some(format!("Cannot use this setup: {cause}"));
            }
        },
        Action::Report => app.diagnostics.open(),
        Action::Manage => {
            app.nearby.stop();
            app.screen = crate::app::Screen::Connection(Box::new(super::connection::Form::new(
                &app.connection,
            )));
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests;

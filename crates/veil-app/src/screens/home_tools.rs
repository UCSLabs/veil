//! The tools on Settings: the device key, the logs, the demo call, and which
//! Veil this is. They stood on Home once, hence the name.
//!
//! Invariants:
//! - "New device key" asks once before it replaces the key: the first click says what a new key
//!   means and arms it, the second replaces it. Opening or leaving Settings disarms it.
//! - The phone shows only what works there: the key and the version. Its Start a call does not
//!   leave the demo again, so it has no Demo call row.

use eframe::egui::{Id, Ui};

use crate::app::VeilApp;
use crate::parts::button::danger_link;
use crate::parts::hint;
use crate::parts::layout::{Form, form};
use crate::parts::row::{Row, group};
use crate::parts::text;
use crate::theme::{MUTED, Type, WARN};

/// How long "Copied" stays, in seconds.
const COPIED_FOR: f64 = 2.0;

const COPY_HINT: &str = "Puts this device's key on the clipboard. Send it to someone who runs a veil-node, so they can let you host calls through it. It is public: it identifies this device, and cannot be used to sign in as you.";
const LOGS_HINT: &str = "Opens the folder with Veil's log files. If something goes wrong, send veil.log, or veil.previous.log if Veil froze or closed. They hold states, timings and errors: no names, chat or invite links.";
const DEMO_HINT: &str = "Try the interface with simulated people. Nothing is sent.";
const UPDATES_HINT: &str = "Asks GitHub once per start whether a newer Veil is out. GitHub sees your IP address. Nothing is downloaded unless you choose Install.";

pub(super) fn this_device(app: &mut VeilApp, ui: &mut Ui) {
    let desktop = form(ui.ctx()) == Form::Desktop;
    text::section(ui, "This device");
    group(ui, |ui| {
        copy_key(app, ui);
        if !desktop {
            version(app, ui);
            return;
        }
        let logs = Row::new("Logs").value("Open folder").hint(LOGS_HINT);
        if logs.action(ui).clicked() {
            match app.log_opener.start(ui.ctx()) {
                Ok(()) => app.settings_error = None,
                Err(problem) => app.settings_error = Some(problem.clone()),
            }
        }
        if Row::new("Demo call").hint(DEMO_HINT).nav(ui).clicked() {
            // Home would show this under its form, where nobody who is here can see it.
            if app.name.trim().is_empty() {
                app.settings_error = Some(String::from("Enter your name on Home first."));
            } else {
                app.settings_error = None;
                app.demo = true;
                super::home::start(app, true);
            }
        }
    });
    let problem = crate::media::lock(&app.keys).problem.clone();
    if let Some(problem) = problem {
        text::coloured(ui, &problem, Type::Small, WARN);
    }
}

fn copy_key(app: &VeilApp, ui: &mut Ui) {
    let at = Id::unique("veil-key-copied");
    let now = ui.input(|input| input.time);
    let copied: Option<f64> = ui.data(|data| data.get_temp(at));
    let left = copied.map_or(0.0, |then| then + COPIED_FOR - now);
    let mut row = Row::new("Copy device key").hint(COPY_HINT);
    if left > 0.0 {
        row = row.value("Copied");
        let again = std::time::Duration::from_secs_f64(left);
        ui.ctx().request_repaint_after(again);
    }
    if row.action(ui).clicked() {
        let key = crate::media::lock(&app.keys).public();
        crate::mobile::copy(ui.ctx(), &veil_net::node_addr::key_text(&key));
        ui.data_mut(|data| data.insert_temp(at, now));
    }
}

/// Replaces the device key, only after a second click.
pub(super) fn replace_key(app: &mut VeilApp, ui: &mut Ui) {
    let short = crate::engine::short(&crate::media::lock(&app.keys).public());
    let what = format!(
        "This device is {short}. A new key means people who verified you see a new device. Use it if you think your key was copied."
    );
    let armed = app.confirm_new_key;
    let label = if armed {
        "Confirm new key"
    } else {
        "New device key"
    };
    // The link comes first, so that it keeps the keyboard for the second press.
    let mut link = danger_link(ui, label);
    if armed {
        text::centred(ui, &what, Type::Small, MUTED);
    } else {
        link = hint::on(link, &what);
    }
    if link.clicked() {
        if armed {
            crate::media::lock(&app.keys).renew();
        }
        app.confirm_new_key = !armed;
    }
}

pub(super) fn about(app: &mut VeilApp, ui: &mut Ui) {
    text::section(ui, "About");
    group(ui, |ui| {
        version(app, ui);
        updates(app, ui);
    });
}

fn version(app: &VeilApp, ui: &mut Ui) {
    let dev = crate::update::DEV_BUILD;
    let mut shown = crate::update::shown_version(dev);
    if dev.is_none() && app.updates.status() == crate::update::Status::UpToDate {
        shown = format!("{shown} · up to date");
    }
    let note = crate::update::dev_note(dev).unwrap_or_default();
    Row::new("Version").value(&shown).hint(&note).fact(ui);
}

fn updates(app: &mut VeilApp, ui: &mut Ui) {
    let local_only = app.connection.saved.local_only;
    let mut on = app.updates.enabled() && !local_only;
    let mut row = Row::new("Check for updates").hint(UPDATES_HINT);
    row = if local_only {
        row.enabled(false).detail("Off while Local only is on.")
    } else {
        row.detail("GitHub sees your IP address.")
    };
    if row.switch(ui, &mut on).changed() {
        app.updates.set_enabled(on, ui.ctx());
    }
}

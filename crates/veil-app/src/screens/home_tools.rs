//! The tools on Settings: the device key, the logs, the demo call, the language, and which
//! Veil this is. They stood on Home once, hence the name.
//!
//! Invariants:
//! - "New device key" asks once before it replaces the key: the first click says what a new key
//!   means and arms it, the second replaces it. Opening Settings disarms it.
//! - The phone shows only what works there: the key and the version. Its Start a call does not
//!   leave the demo again, so it has no Demo call row.

use eframe::egui::{Id, Ui};

use crate::app::VeilApp;
use crate::i18n::Lang;
use crate::parts::button::danger_link;
use crate::parts::layout::{Form, form};
use crate::parts::row::{Row, group};
use crate::parts::{menu, text};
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
                Ok(()) => app.clear_home_error(),
                Err(problem) => app.set_localized_home_error(problem.localized()),
            }
        }
        if Row::new("Demo call").hint(DEMO_HINT).nav(ui).clicked() {
            app.demo = true;
            super::home::start(app, true);
        }
        language(app, ui);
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
    let what = crate::i18n::trf(
        "This device is {short}. A new key means people who verified you see a new device. Use it if you think your key was copied.",
        &[("short", &short)],
    );
    let armed = app.confirm_new_key;
    if armed {
        text::centred(ui, &what, Type::Small, MUTED);
    }
    let label = if armed {
        "Confirm new key"
    } else {
        "New device key"
    };
    let link = crate::i18n::hover_text(danger_link(ui, label), &what);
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
        shown = format!("{shown} · {}", crate::i18n::tr("up to date"));
    }
    let note = crate::update::dev_note(dev).unwrap_or_default();
    Row::new("Version").value(&shown).hint(&note).fact(ui);
}

fn updates(app: &mut VeilApp, ui: &mut Ui) {
    let local_only = app.connection.saved.local_only;
    let mut on = app.updates.enabled() && !local_only;
    let mut row = Row::new("Check for updates").hint(UPDATES_HINT);
    if local_only {
        row = row.enabled(false).detail("Off while Local only is on.");
    }
    if row.switch(ui, &mut on).changed() {
        app.updates.set_enabled(on, ui.ctx());
    }
}

fn language(app: &mut VeilApp, ui: &mut Ui) {
    let mut chosen = app.language.clone();
    let shown = match chosen {
        None => "System default",
        Some(_) => crate::i18n::current().native_name(),
    };
    let row = Row::new("Language").value(shown).nav(ui);
    menu::menu(ui, &row, "Language", menu::WIDTH, |ui| {
        let system = Row::new("System default").tick(ui, chosen.is_none());
        if system.clicked() {
            chosen = None;
            ui.close();
        }
        for lang in Lang::ALL {
            let on = chosen.as_deref() == Some(lang.code());
            if Row::named(lang.native_name()).tick(ui, on).clicked() {
                chosen = Some(lang.code().to_owned());
                ui.close();
            }
        }
    });
    if chosen != app.language {
        app.set_language(chosen);
    }
}

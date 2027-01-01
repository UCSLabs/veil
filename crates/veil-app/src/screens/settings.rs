//! Settings, and the gear on Home that opens it: calls, sound, this device's tools and about
//! Veil, each a group of rows (LAY-02).
//!
//! Invariants:
//! - A problem from a tool here is shown here too, not only once you are back on Home.
//! - Everything acts at once. Only Connection has a Save, on its own page.
//!
//! shortcut: no camera, microphone or speaker rows yet. Listing the devices here without first
//! choosing the saved ones would make `preferences.rs` forget them, and only `app.rs` can
//! choose them; add the rows once it has a call that does both.

use eframe::egui::{Rect, Ui, UiBuilder};

use super::connection::{Form as Connection, in_use};
use super::home_tools;
use crate::app::{Screen, VeilApp};
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{Form, across, form, rtl};
use crate::parts::page::Half;
use crate::parts::row::{Row, group};
use crate::parts::{notice, page, text};
use crate::theme::S2;

const CONNECTION_HINT: &str =
    "Local networks, nearby discovery, your own servers and a fixed port.";
const REPORT_HINT: &str = "Review local evidence before copying a redacted report";
const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";
const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";
const AUTO_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";
const ALERTS_HINT: &str = "When someone starts waiting, your system shows a notification with their name and plays its sound, and Veil's taskbar button flashes.";

/// Opens Settings. An error left on Home, such as a bad invite link, stays behind, and a search
/// for nearby calls stops, as it does on every way out of Home.
pub fn open(app: &mut VeilApp) {
    app.nearby.stop();
    app.home_error = None;
    app.confirm_new_key = false;
    app.screen = Screen::Settings;
}

/// The gear in the top corner of Home, `corner` being the strip along the top of the page. It
/// stands at the end on the desktop and at the start on the phone, beside the connection.
pub fn gear(app: &mut VeilApp, ui: &mut Ui, corner: Rect) {
    let from_end = form(ui.ctx()) == Form::Desktop;
    let layout = across(rtl(ui) != from_end);
    let mut strip = ui.new_child(UiBuilder::new().max_rect(corner).layout(layout));
    let gear = IconButton::new(Icon::Settings, "Settings").place(Place::Corner);
    if gear.show(&mut strip).clicked() {
        open(app);
    }
}

pub fn show(app: &mut VeilApp, ui: &mut Ui) {
    if let Some(Err(problem)) = app.log_opener.poll() {
        app.home_error = Some(problem.clone());
    }
    let back = page::page(ui, "settings", "Settings", "Home", page::WIDE, |ui| {
        if form(ui.ctx()) == Form::Phone {
            sound(app, ui);
            ui.add_space(S2);
            calls(app, ui);
            ui.add_space(S2);
            device(app, ui);
            return;
        }
        page::columns(ui, 0.5, |ui, half| match half {
            Half::First => {
                calls(app, ui);
                ui.add_space(S2);
                sound(app, ui);
            }
            Half::Second => {
                device(app, ui);
                home_tools::replace_key(app, ui);
                ui.add_space(S2);
                home_tools::about(app, ui);
            }
        });
    });
    if back {
        app.go_home();
    }
}

/// This device's tools, and what went wrong with the last one.
fn device(app: &mut VeilApp, ui: &mut Ui) {
    home_tools::this_device(app, ui);
    if let Some(problem) = &app.home_error {
        notice::error(ui, problem);
    }
}

fn calls(app: &mut VeilApp, ui: &mut Ui) {
    text::section(ui, "Calls");
    group(ui, |ui| {
        let setup = in_use(ui, &app.connection);
        let connection = Row::new("Connection").value(&setup).hint(CONNECTION_HINT);
        if connection.nav(ui).clicked() {
            app.nearby.stop();
            app.confirm_new_key = false;
            app.screen = Screen::Connection(Box::new(Connection::from_settings(&app.connection)));
        }
        let hint = REPORT_HINT;
        let hint = crate::shortcuts::label(ui.ctx(), hint, &crate::shortcuts::REPORT);
        if Row::new("Connection report").hint(&hint).nav(ui).clicked() {
            app.diagnostics.open();
        }
        Row::new("Lobby alerts")
            .hint(ALERTS_HINT)
            .switch(ui, &mut app.lobby_alerts);
    });
}

/// The microphone switches of the call's Audio panel, so they can be set before a call.
fn sound(app: &VeilApp, ui: &mut Ui) {
    let media = &app.media;
    text::section(ui, "Sound");
    group(ui, |ui| {
        let mut noise = media.noise_suppression();
        if Row::new("Noise suppression")
            .hint(NOISE_HINT)
            .switch(ui, &mut noise)
            .changed()
        {
            media.set_noise_suppression(noise);
        }
        let mut echo = media.cancel_echo();
        if Row::new("Cancel echo")
            .hint(ECHO_HINT)
            .switch(ui, &mut echo)
            .changed()
        {
            media.set_cancel_echo(echo);
        }
        let mut auto = media.auto_gain();
        if Row::new("Auto volume")
            .hint(AUTO_HINT)
            .switch(ui, &mut auto)
            .changed()
        {
            media.set_auto_gain(auto);
        }
    });
}

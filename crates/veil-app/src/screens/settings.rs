//! Settings, and the gear on Home that opens it.
//!
//! The gear and the way in are settled so that Home (#172) and Settings (#173) can be redrawn
//! at the same time. What is on the page is #173's to redraw: on the desktop it is still the
//! grid of tools that Home used to show.
//!
//! Invariant: a problem from a tool here is shown here too, not only once you are back on Home.

use eframe::egui::{Rect, Ui, UiBuilder};

use super::connection::Form as Connection;
use super::home::HomeHelpState;
use crate::app::{Screen, VeilApp};
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{Form, across, form, rtl};
use crate::parts::notice;
use crate::parts::page;
use crate::parts::row::{Row, group};

/// Opens Settings. An error left on Home, such as a bad invite link, stays behind.
pub fn open(app: &mut VeilApp) {
    app.clear_home_error();
    app.screen = Screen::Settings;
}

/// The gear in the top corner of Home, `corner` being the strip along the top of the page. It
/// stands at the end on the desktop and at the start on the phone, beside the connection.
pub fn gear(app: &mut VeilApp, ui: &mut Ui, corner: Rect) {
    let from_end = form(ui.ctx()) == Form::Desktop;
    let layout = across(rtl() != from_end);
    let mut strip = ui.new_child(UiBuilder::new().max_rect(corner).layout(layout));
    let gear = IconButton::new(Icon::Settings, "Settings").place(Place::Corner);
    if gear.show(&mut strip).clicked() {
        open(app);
    }
}

pub fn show(app: &mut VeilApp, ui: &mut Ui) {
    if let Some(Err(problem)) = app.log_opener.poll() {
        app.set_localized_home_error(problem.localized());
    }
    let back = page::page(ui, "settings", "Settings", "Home", |ui| {
        match form(ui.ctx()) {
            Form::Desktop => {
                let width = ui.available_width();
                super::home_tools::show(app, ui, width, &mut HomeHelpState::default());
            }
            Form::Phone => phone(app, ui),
        }
        if let Some(problem) = &app.home_error {
            notice::error(ui, problem);
        }
    });
    if back {
        app.go_home();
    }
}

/// What the phone could already reach from Home: the connection and its report.
fn phone(app: &mut VeilApp, ui: &mut Ui) {
    group(ui, |ui| {
        if Row::new("Connection").nav(ui).clicked() {
            app.screen = Screen::Connection(Box::new(Connection::new(&app.connection)));
        }
        if Row::new("Connection report").nav(ui).clicked() {
            app.diagnostics.open();
        }
    });
}

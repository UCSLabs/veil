//! The phone call's More: the button in the header and the sheet it opens. The Data use choice
//! on its own is also the pre-join screen's menu.
//!
//! Invariant: the sheet covers the call, so a row that shows something else, and a new layout,
//! close it. A switch and the data use choice leave it open.

use eframe::egui::{self, Id, Ui, UiBuilder};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::row::{Row, inset_group};
use crate::parts::{menu, overlay, text};
use crate::screens::call::CallView;
use crate::screens::{bar_menus, effects, panels::Panel};

/// The More button, with its sheet while open. Returns whether Share, or Stop share, was pressed
/// there: the bar has the share sheet.
pub fn button(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) -> bool {
    let more = IconButton::new(Icon::More, "Call options").place(Place::Bar);
    let id = Id::unique("phone-more-sheet");
    let mut open = ui.ctx().data(|data| data.get_temp(id)).unwrap_or(false);
    open |= more.show(ui).clicked();
    let mut share = false;
    if open {
        open = overlay::overlay(ui, "more", "More", "Done", overlay::DIALOG, |ui| {
            share = sheet(view, app, ui);
        });
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, open));
    share
}

fn sheet(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) -> bool {
    let mut share = false;
    text::section(ui, "Data use");
    bar_menus::data_use(app, ui);
    text::section(ui, "Layout");
    if bar_menus::layout(view, ui) {
        ui.close();
    }
    inset_group(ui, |ui| {
        let sharing = app.share.is_sharing();
        let label = if sharing {
            "Stop share"
        } else {
            "Share screen"
        };
        if Row::new(label).action(ui).clicked() {
            share = true;
            ui.close();
        }
        if view.call.is_host && Row::new("Invite someone").nav(ui).clicked() {
            view.mobile_invite = !view.mobile_invite;
            view.panel = None;
            ui.close();
        }
        if Row::new("Call security").nav(ui).clicked() {
            view.panel = Some(Panel::Security);
            ui.close();
        }
        if Row::new("Call stats").nav(ui).clicked() {
            view.stats = true;
            ui.close();
        }
        if Row::new("Connection report").nav(ui).clicked() {
            app.diagnostics.open();
            ui.close();
        }
    });
    inset_group(ui, |ui| {
        bar_menus::mirror(app, ui);
        let mut framing = app.framing.enabled();
        let row = Row::new("Face framing").hint(effects::FRAMING_HINT);
        if row.switch(ui, &mut framing).changed() {
            app.framing.set_enabled(framing);
        }
    });
    bar_menus::follow_keyboard(ui);
    share
}

/// The Data use choices, opened from `response`. A choice closes the menu.
pub fn data_menu(app: &mut VeilApp, response: &egui::Response) {
    let ui = Ui::new(
        response.ctx.clone(),
        response.id.with("data-menu"),
        UiBuilder::new().layer_id(response.layer_id),
    );
    bar_menus::open(&ui, response, "Data use", menu::WIDTH, |ui| {
        menu::heading(ui, "Data use");
        if bar_menus::data_use_list(app, ui) {
            ui.close();
        }
    });
}

//! The phone call's More: the button in the bar and the sheet it opens.
//!
//! Invariant: the sheet covers the call, so a row that shows something else, and a new layout,
//! close it. A switch and the data use choice leave it open.

use eframe::egui::{Id, Ui};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::row::{Row, inset_group};
use crate::parts::{overlay, text};
use crate::screens::call::CallView;
use crate::screens::{bar_menus, effects, panels::Panel};

/// The More button, with its sheet while open. Returns whether Share, or Stop share, was pressed
/// there: the bar has the share sheet.
pub fn button(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) -> bool {
    let more = IconButton::new(Icon::More, "Call options").place(Place::Bar);
    let id = Id::unique("phone-more-sheet");
    // Only a sheet drawn in the last pass is still open, so it never opens over the next call.
    let pass = ui.ctx().cumulative_pass_nr();
    let last = ui.ctx().data(|data| data.get_temp::<u64>(id));
    let mut open = last.is_some_and(|last| pass.saturating_sub(last) <= 1);
    open |= more.show(ui).clicked();
    let mut share = false;
    if open {
        open = overlay::overlay(ui, "more", "More", "Done", overlay::DIALOG, |ui| {
            share = sheet(view, app, ui);
        });
    }
    ui.ctx().data_mut(|data| {
        if open {
            data.insert_temp(id, pass);
        } else {
            data.remove::<u64>(id);
        }
    });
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
            // An open panel is in the stage's place, and the stats are over the stage.
            view.panel = None;
            ui.close();
        }
        if Row::new("Connection report").nav(ui).clicked() {
            app.diagnostics.open();
            ui.close();
        }
    });
    inset_group(ui, |ui| {
        bar_menus::mirror(app, ui);
        effects::framing(app, ui);
    });
    bar_menus::follow_keyboard(ui);
    share
}

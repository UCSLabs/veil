//! The bar's More button: how the call is laid out, its stats and the connection report. They
//! are not needed every time, so they stay off the header (VEIL-04) and the bar (BAR-04).

use eframe::egui;

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::menu;
use crate::parts::row::Row;
use crate::parts::switch::segmented;
use crate::screens::call::{CallView, View};
use crate::shortcuts;

/// The button and its menu while open.
pub fn button(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    let more = IconButton::new(Icon::More, "More")
        .place(Place::Bar)
        .show(ui);
    menu::menu(ui, &more, "More", menu::WIDTH, |ui| rows(view, app, ui));
}

/// What the menu holds, for any menu that has the call at hand.
pub fn rows(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    menu::heading(ui, "Layout");
    let mut chosen = usize::from(view.view == View::Focus);
    if segmented(ui, "Layout", &["Group", "Focus"], &mut chosen) {
        view.view = if chosen == 1 {
            View::Focus
        } else {
            View::Group
        };
    }
    menu::separator(ui);
    let tip = shortcuts::label(
        ui.ctx(),
        crate::i18n::tr("Call stats: delay, loss, bit rate"),
        &shortcuts::STATS,
    );
    Row::new("Call stats")
        .hint(&tip)
        .switch(ui, &mut view.stats);
    let tip = shortcuts::label(
        ui.ctx(),
        crate::i18n::tr("Connection report"),
        &shortcuts::REPORT,
    );
    if Row::new("Connection report")
        .hint(&tip)
        .action(ui)
        .clicked()
    {
        app.diagnostics.open();
        ui.close();
    }
}

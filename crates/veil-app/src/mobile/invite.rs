//! The phone's Invite sheet for a host: the nearby code, copy and QR, and whether guests can
//! reach the call.

use super::waiting;
use crate::screens::call::CallView;
use eframe::egui::{self, Align};

pub fn invitation(view: &mut CallView, ui: &mut egui::Ui) {
    if view.call.invite_full.is_empty() {
        crate::i18n::row(ui, Align::Center, |ui| {
            ui.spinner();
            crate::i18n::ui_plain_label(ui, crate::i18n::tr("Preparing your invitation…"));
        });
        return;
    }
    ui.vertical_centered(|ui| {
        waiting::code(view, ui);
        waiting::controls(view, ui);
        crate::screens::invite::way_in(ui, &view.call.way_in);
    });
}

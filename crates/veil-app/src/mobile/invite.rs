//! The phone's Invite sheet for a host: the nearby code, copy and QR, and whether guests can
//! reach the call.

use super::waiting;
use crate::screens::call::CallView;
use eframe::egui;

pub fn invitation(view: &mut CallView, ui: &mut egui::Ui) {
    if view.call.invite_full.is_empty() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Preparing your invitation…");
        });
        return;
    }
    ui.vertical_centered(|ui| {
        waiting::code(view, ui);
        waiting::controls(view, ui);
        crate::screens::invite::way_in(ui, &view.call.way_in);
    });
}

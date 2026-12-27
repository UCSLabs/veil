//! Leaving from the phone: the question Android's back gesture asks before it ends your call.

use super::action;
use crate::widgets::Tone;
use eframe::egui::{self, Align2, vec2};

/// Asks before leaving, when back was pressed. True once the person chose to leave.
pub fn confirmed(ui: &egui::Ui) -> bool {
    let mut leave = false;
    let confirm = egui::Id::unique("mobile-leave");
    if ui
        .ctx()
        .data(|data| data.get_temp::<bool>(confirm))
        .unwrap_or(false)
    {
        egui::Window::new(crate::i18n::display_button(
            ui,
            crate::i18n::tr("Leave this call?"),
        ))
        .collapsible(false)
        .resizable(false)
        .default_width(280.0)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            if action(ui, None, crate::i18n::tr("Leave call"), Tone::Danger) {
                leave = true;
                ui.ctx().data_mut(|data| data.remove::<bool>(confirm));
            }
            if action(ui, None, crate::i18n::tr("Stay in call"), Tone::Quiet) {
                ui.ctx().data_mut(|data| data.remove::<bool>(confirm));
            }
        });
    }
    leave
}

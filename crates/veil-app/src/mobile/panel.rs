//! People, Chat and Security on the phone: the open panel takes the stage's place. The panels
//! are the desktop's own (`screens/panels.rs`), which size themselves for the phone.

use std::time::Instant;

use eframe::egui;

use crate::app::VeilApp;
use crate::screens::call::CallView;
use crate::screens::panels::{self, Panel};

/// Draws `panel` where the stage was.
pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui, panel: Panel) {
    // The call keeps a margin for the stage. A panel has its own, so it takes that room back,
    // but not from a line that the call has drawn above it.
    let mut room = ui.clip_rect();
    if ui.min_rect().height() > 0.0 {
        room.min.y = ui.cursor().top();
    }
    let mut whole = ui.new_child(egui::UiBuilder::new().max_rect(room));
    panels::show(view, app, &mut whole, panel, Instant::now());
    if panel == Panel::People {
        super::people::lobby_question(view, ui);
    }
}

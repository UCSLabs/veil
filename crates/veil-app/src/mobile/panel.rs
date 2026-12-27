//! People, Chat and Security on the phone: the open panel takes the stage's place. The panels
//! are the desktop's own (`screens/panels.rs`), which size themselves for the phone.

use std::time::Instant;

use eframe::egui;

use crate::app::VeilApp;
use crate::screens::call::CallView;
use crate::screens::panels::{self, Panel};

/// Draws `panel` where the stage was.
pub fn show(view: &mut CallView, app: &VeilApp, ui: &mut egui::Ui, panel: Panel) {
    // The call keeps a margin for the stage. A panel has its own, so it takes that room back.
    let mut whole = ui.new_child(egui::UiBuilder::new().max_rect(ui.clip_rect()));
    let playback = app.media.playback();
    panels::show(view, &playback, &mut whole, panel, Instant::now());
    if panel == Panel::People {
        super::people::lobby_question(view, ui);
    }
}

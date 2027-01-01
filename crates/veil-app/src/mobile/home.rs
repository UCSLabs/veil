//! Home on the phone. It is the same screen as the desktop's (`screens/home.rs`): the shared parts
//! pick the phone's sizes, and put the ways into a call at the bottom, in thumb reach. The setup, a
//! newer Veil, the gear and your name are above them.

use eframe::egui;

use crate::app::VeilApp;

pub fn home(app: &mut VeilApp, ui: &mut egui::Ui) {
    crate::screens::home::show(app, ui);
}

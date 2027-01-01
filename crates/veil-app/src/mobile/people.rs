//! The question before the lobby goes off, over the phone's open People panel. The desktop asks
//! it from the call screen; the phone has the switch only in the panel. The panel itself is
//! shared (`screens/panels/people.rs`).

use eframe::egui::Ui;

use crate::screens::call::CallView;

pub fn lobby_question(view: &mut CallView, ui: &Ui) {
    crate::lobby_gate::show(view, ui.ctx());
}

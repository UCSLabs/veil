//! What the People panel has only on the phone: the invite opens in a sheet. The panel itself is
//! `people.rs`.

use eframe::egui::Ui;

use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::screens::{call::CallView, invite};

/// The host's button at the foot of the panel.
pub fn invite(view: &mut CallView, ui: &mut Ui) {
    let life = invite::lifetime_text(&view.call, invite::now_unix());
    let add = Button::secondary("Add people")
        .icon(Icon::People)
        .size(Size::Panel)
        .wide()
        .hint(&life);
    if add.show(ui).clicked() {
        view.mobile_invite = true;
        // The call draws the invite over the stage, which an open panel hides.
        view.panel = None;
    }
}

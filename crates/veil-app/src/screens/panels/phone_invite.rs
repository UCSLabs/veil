//! What the People panel has only on the phone: the invite opens in a sheet,
//! and one switch keeps its links working. The panel itself is `people.rs`.

use eframe::egui::Ui;

use crate::icons::Icon;
use crate::model::Action;
use crate::parts::button::{Button, Size};
use crate::parts::row::Row;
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

/// The host's switch for links that last as long as the call.
pub fn keep_links(view: &mut CallView, ui: &mut Ui) {
    let mut until_end = view.call.invite_until_end;
    let row = Row::new("Keep links working").hint(if view.call.lobby_on {
        "Until the call ends. Each link still lets one person in, and you still admit them. \
         Changing this makes a new link."
    } else {
        "Until the call ends. Each link still lets one person in. Changing this makes a new \
         link."
    });
    if row.switch(ui, &mut until_end).changed() {
        view.call.invite_until_end = until_end;
        view.call.outbox.push(Action::InviteUntilEnd(until_end));
    }
}

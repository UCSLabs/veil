//! The menu on a person, on their tile and on their row in People: a right-click, or Enter when
//! they have the keyboard. On the phone, a long press, and the menu is a sheet.
//!
//! Purpose: everyone gets that person's volume and "Mute for me", which change only what this
//! device plays (`volume.rs`). The host and moderators also get "Mute for everyone" and
//! "Remove from call"; the host also names or drops moderators (`model/moderation.rs`).
//!
//! Invariants:
//! - What is for you comes first, then the host's Moderator switch, then the red rows, which act
//!   on the person for everyone.
//! - Your own tile and row have no menu. Nobody gets moderation controls on the host.
//! - One menu is open at a time, and it belongs to a person as well as to a place. If the list
//!   moves so that someone else is in that place, the menu closes, so a red row can never act
//!   on the wrong person.
//! - The menu only returns a [`Pick`]; the caller applies it to the call after drawing, so a
//!   person list being drawn is never changed under it.

use eframe::egui::accesskit::{self, HasPopup};
use eframe::egui::{Context, Id, Key, PointerButton, Popup, Pos2, Rect, Response};
use eframe::egui::{Sense, Ui, UiBuilder, Vec2};

use crate::icons::Icon;
use crate::model::{Call, Participant};
use crate::parts::layout::{Form, focus_ring_inside, form};
use crate::parts::row::{Row, inset_group};
use crate::parts::{menu, overlay, text};
use crate::screens::bar_menus::{follow_keyboard, padded, volume};
use crate::theme::{R_MD, S2, Type};
use crate::volume::{Playback, VOICE_MAX};

const WIDTH: f32 = 300.0;
const VOLUME_HINT: &str = "How loud this person plays for you. Nobody else hears a change.";
const MUTE_ME_HINT: &str = "Silences this person for you only. They are not told.";
const MUTE_ALL_HINT: &str =
    "Mutes their microphone for everyone in the call. They can unmute themselves.";
const REMOVE_HINT: &str =
    "Takes them out of the call. A new key epoch starts, so they cannot decrypt anything new.";
const MODERATOR_HINT: &str =
    "A moderator can admit, decline, remove and mute people, as you can. Not you.";

/// A moderation choice made in the menu, for the caller to apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    MuteForEveryone(u32),
    Remove(u32),
    Moderator(u32, bool),
}

/// The menu that is open: whose it is, and where.
#[derive(Clone, Copy)]
struct Open {
    /// The tile or row it was opened from.
    owner: Id,
    person: u32,
    at: Pos2,
    /// A new pop-up each time, so a second right-click moves the menu.
    count: u64,
    /// The pass it was last drawn in. A menu whose person was not drawn since is closed.
    pass: u64,
}

impl Open {
    fn slot() -> Id {
        Id::unique("person-menu-open")
    }

    /// The open menu, if it belongs to `person` at `owner`.
    fn load(ctx: &Context, owner: &Response, person: u32) -> Option<Self> {
        let now = ctx.cumulative_pass_nr();
        ctx.data(|data| data.get_temp::<Self>(Self::slot()))
            .filter(|open| open.owner == owner.id && open.person == person)
            .filter(|open| open.pass + 1 >= now)
    }

    fn save(self, ctx: &Context) {
        ctx.data_mut(|data| data.insert_temp(Self::slot(), self));
    }

    fn clear(ctx: &Context) {
        ctx.data_mut(|data| data.remove::<Self>(Self::slot()));
    }
}

/// Opens the menu on a right-click, a long press or Enter on `response`. Returns the
/// moderation choice made, if any. The menu reads in the direction of `ui`, which the person
/// is drawn in. The caller names the response.
pub fn attach(
    ui: &Ui,
    response: &Response,
    call: &Call,
    playback: &Playback,
    person: &Participant,
) -> Option<Pick> {
    if person.is_you {
        return None;
    }
    let ctx = &response.ctx;
    say_it_opens(response);
    let by_pointer = response.secondary_clicked();
    let by_keyboard = response.clicked() && !response.clicked_by(PointerButton::Primary);
    let opening = by_pointer || by_keyboard;
    let mut open = Open::load(ctx, response, person.id);
    if opening {
        let pointer = ctx.pointer_latest_pos().filter(|_| by_pointer);
        open = Some(Open {
            owner: response.id,
            person: person.id,
            at: pointer.unwrap_or(response.rect.center()),
            count: open.map_or(0, |open| open.count + 1),
            pass: 0,
        });
    }
    if open.is_none() && !response.has_focus() {
        return None;
    }
    // Over the whole of the person, in their reading direction, and not cut off by their list.
    let ui = Ui::new(
        ctx.clone(),
        response.id.with("person-menu"),
        UiBuilder::new()
            .layer_id(response.layer_id)
            .max_rect(response.rect)
            .layout(*ui.layout()),
    );
    focus_ring_inside(&ui, response, response.rect, R_MD);
    let mut open = open?;
    let mut pick = None;
    let mut content = |ui: &mut Ui| {
        pick = content(ui, call, playback, person);
        follow_keyboard(ui);
    };
    let stays = match form(ctx) {
        Form::Desktop => popup(&ui, open, opening, by_keyboard, person, &mut content),
        Form::Phone => {
            let title = &person.name;
            overlay::overlay(&ui, "person", title, "Done", overlay::DIALOG, &mut content)
        }
    };
    if stays {
        open.pass = ctx.cumulative_pass_nr();
        open.save(ctx);
    } else {
        Open::clear(ctx);
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            response.request_focus();
        }
    }
    pick
}

/// Tells a screen reader that the tile or row opens a menu. Its name stays the person's.
fn say_it_opens(response: &Response) {
    if response.ctx.has_accesskit_node(response.id) {
        let menu = |node: &mut _| accesskit::Node::set_has_popup(node, HasPopup::Menu);
        response.ctx.accesskit_node_builder(response.id, menu);
    }
}

fn options_for(person: &Participant) -> String {
    format!("Options for {name}", name = person.name)
}

/// Draws the desktop's menu at the point it was opened from. False once it is closed.
fn popup(
    ui: &Ui,
    open: Open,
    opening: bool,
    by_keyboard: bool,
    person: &Participant,
    content: &mut dyn FnMut(&mut Ui),
) -> bool {
    let point = Rect::from_min_size(open.at, Vec2::ZERO);
    let id = open.owner.with(("person-menu", open.count));
    // It takes the keyboard for the menu, whose rows come next in the order.
    let anchor = ui.interact(point, id, Sense::focusable_noninteractive());
    if opening {
        Popup::open_id(ui.ctx(), Popup::default_response_id(&anchor));
        if by_keyboard {
            anchor.request_focus();
        }
    }
    let name = options_for(person);
    menu::menu(ui, &anchor, &name, WIDTH, content);
    Popup::is_id_open(ui.ctx(), Popup::default_response_id(&anchor))
}

fn content(ui: &mut Ui, call: &Call, playback: &Playback, person: &Participant) -> Option<Pick> {
    let phone = form(ui.ctx()) == Form::Phone;
    let role = if call.is_moderator(person.id) {
        "Moderator"
    } else if person.is_host {
        "Host"
    } else {
        ""
    };
    // The phone's sheet has the name as its title.
    if !(phone && role.is_empty()) {
        padded(ui, S2, |ui| {
            if !phone {
                text::label(ui, &person.name, Type::Button);
            }
            if !role.is_empty() {
                text::muted(ui, role, Type::Small);
            }
        });
    }
    let mut level = playback.voice_level(person.id);
    let mut heard = volume(
        ui,
        Some(Icon::Volume),
        "Volume",
        &mut level.volume,
        VOICE_MAX,
        VOLUME_HINT,
    );
    let moderating = call.can_moderate() && !person.is_host;
    let mut pick = None;
    block(ui, phone, |ui| {
        let row = Row::new("Mute for me").hint(MUTE_ME_HINT);
        heard |= row.switch(ui, &mut level.muted).changed();
        if moderating && call.is_host {
            if !phone {
                menu::separator(ui);
            }
            let mut moderator = call.is_moderator(person.id);
            let row = Row::new("Moderator").hint(MODERATOR_HINT);
            if row.switch(ui, &mut moderator).changed() {
                pick = Some(Pick::Moderator(person.id, moderator));
            }
        }
    });
    if heard {
        playback.set_voice_level(person.id, level);
    }
    if !moderating {
        return pick;
    }
    if !phone {
        menu::separator(ui);
    }
    block(ui, phone, |ui| {
        if !person.muted {
            let row = Row::new("Mute for everyone").hint(MUTE_ALL_HINT);
            if row.danger(ui).clicked() {
                pick = Some(Pick::MuteForEveryone(person.id));
                ui.close();
            }
        }
        let row = Row::new("Remove from call").hint(REMOVE_HINT);
        if row.danger(ui).clicked() {
            pick = Some(Pick::Remove(person.id));
            ui.close();
        }
    });
    pick
}

/// A group of rows in the phone's sheet, and plain rows in a menu.
fn block(ui: &mut Ui, phone: bool, add: impl FnOnce(&mut Ui)) {
    if phone {
        inset_group(ui, add);
    } else {
        add(ui);
    }
}

/// Applies `pick` to the call, with the notice the People panel's Remove shows.
pub fn apply(view: &mut crate::screens::call::CallView, pick: Pick) {
    match pick {
        Pick::MuteForEveryone(id) => view.call.mute_for_everyone(id),
        Pick::Remove(id) => {
            view.call.remove(id);
            view.notify("Removed. A new key epoch started, so they cannot decrypt anything new.");
        }
        Pick::Moderator(id, on) => view.call.set_moderator(id, on),
    }
}

#[cfg(all(test, windows))]
mod tests;

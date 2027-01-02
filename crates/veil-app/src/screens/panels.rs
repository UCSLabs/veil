//! The call's side panels: People (`panels/people.rs`, with the lobby), Chat (`chat_panel.rs`),
//! Security (`security_panel.rs`), and on the desktop Audio and Video (`device_settings.rs`) and
//! Effects (`effects.rs`). One is open at a time. Desktop and phone share them: the part
//! `page::side_panel` puts the panel beside the stage or in its place.
//!
//! Invariants:
//! - A panel's main action stays at its foot, in reach of a thumb, while the rest scrolls
//!   (LAY-04), and comes last in the keyboard order, as it does on screen ([`with_foot`]).
//! - Closing a panel changes nothing in the call.
//! - On the desktop, Escape closes any panel (`CallView::show`).
//! - A panel opened by keyboard takes the keyboard, and gives it back to its button when the
//!   keyboard closes it ([`toggled_by`], [`close`]).

use std::time::Instant;

use eframe::egui::{Context, Id, PointerButton, Response, ScrollArea, Ui, UiBuilder};

use crate::app::VeilApp;
use crate::engine::names::key_tail;
use crate::parts::layout::{Form, column, form, rtl};
use crate::parts::page;
use crate::screens::call::{CallView, toggle};
use crate::screens::{bar_menus, chat_panel, device_settings, effects, security_panel};
use crate::theme::{S2, S3};

mod people;
mod phone_invite;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    People,
    Chat,
    Security,
    Audio,
    Video,
    Effects,
}

/// Lets `button` open and close `panel`. Call it each time the button is drawn.
pub(crate) fn toggled_by(view: &mut CallView, button: &Response, panel: Panel) {
    if button.clicked() {
        view.panel = toggle(view.panel, panel);
        // Enter, Space or a screen reader.
        view.enter_panel = view.panel.is_some() && !button.clicked_by(PointerButton::Primary);
    }
    if view.panel == Some(panel) {
        view.panel_button = Some((panel, button.id));
    }
}

/// Closes the open panel and puts the keyboard on the button it belongs to.
pub(crate) fn close(view: &mut CallView, ctx: &Context) {
    let panel = view.panel.take();
    if let Some((owner, button)) = view.panel_button.take()
        && panel == Some(owner)
    {
        ctx.memory_mut(|memory| memory.request_focus(button));
    }
}

/// Draws the open panel. Draw it before the stage, which takes what is left.
pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui, panel: Panel, now: Instant) {
    let (id, title) = match panel {
        Panel::People => ("people", "People"),
        Panel::Chat => ("chat", "Chat"),
        Panel::Security => ("security", "Security"),
        Panel::Audio => ("audio", "Audio"),
        Panel::Video => ("video", "Video"),
        Panel::Effects => ("effects", "Effects"),
    };
    let label = match form(ui.ctx()) {
        Form::Desktop => "Close panel",
        Form::Phone => "Back",
    };
    let enter = std::mem::take(&mut view.enter_panel);
    let open = page::side_panel(ui, id, title, label, enter, |ui| match panel {
        Panel::People => people::show(view, &app.media.playback(), ui, now),
        Panel::Chat => chat_panel::show(view, ui, now),
        Panel::Security => security_panel::show(view, ui),
        Panel::Audio => settings(ui, id, |ui| device_settings::audio_panel(app, ui)),
        Panel::Video => settings(ui, id, |ui| device_settings::video_panel(app, ui)),
        Panel::Effects => settings(ui, id, |ui| effects::panel(app, ui)),
    });
    if !open {
        // After a click the keyboard stays where it was.
        if ui.input(|input| input.pointer.any_click()) {
            view.panel = None;
        } else {
            close(view, ui.ctx());
        }
    }
}

/// `body` scrolls and `foot` stays under it at the bottom of the panel. `newest` keeps the end
/// of the body in view, for chat. The foot's height is remembered, so it settles one frame
/// after it changes.
pub(super) fn with_foot(
    ui: &mut Ui,
    id: &str,
    newest: bool,
    view: &mut CallView,
    body: impl FnOnce(&mut Ui, &mut CallView),
    foot: impl FnOnce(&mut Ui, &mut CallView),
) {
    let key = Id::unique(("veil-panel-foot", id));
    let last: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(48.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let room = (ui.available_height() - last - S3).max(80.0);
    ScrollArea::vertical()
        .id_salt(("veil-panel-body", id))
        .max_height(room)
        .auto_shrink([false, false])
        .stick_to_bottom(newest)
        .show(ui, |ui| {
            ui.with_layout(column(rtl(ui)), |ui| {
                ui.spacing_mut().item_spacing.y = S2;
                body(ui, view);
            });
        });
    ui.add_space(S3);
    let height = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = S2;
            foot(ui, view);
        })
        .response
        .rect
        .height();
    if (height - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(key, height));
        ui.ctx().request_repaint();
    }
}

/// A panel with nothing at its foot, all of which scrolls.
pub(super) fn scrolled(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .id_salt(("veil-panel-body", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.with_layout(column(rtl(ui)), |ui| {
                ui.spacing_mut().item_spacing.y = S2;
                add(ui);
            });
        });
}

/// A panel of settings, which follows the keyboard down.
fn settings(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    scrolled(ui, id, |ui| {
        add(ui);
        bar_menus::follow_keyboard(ui);
    });
}

/// A name short enough for a line of words: the first word, and the key prefix after it where
/// two people share the name, because that is what tells them apart (`engine/names.rs`).
pub(super) fn short_name(name: &str) -> String {
    let Some(first) = name.split_whitespace().next() else {
        return name.to_owned();
    };
    match key_tail(name) {
        Some(key) => format!("{first} {key}"),
        None => first.to_owned(),
    }
}

/// A `Ui` to open `parts::overlay` from, where the caller has only the context. It draws
/// nothing itself.
pub(crate) fn over(ctx: &Context, id: &str) -> Ui {
    Ui::new(ctx.clone(), Id::unique(("veil-over", id)), UiBuilder::new())
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn short_names_keep_the_key_that_tells_two_people_apart() {
        assert_eq!(short_name("Amara Okafor"), "Amara");
        assert_eq!(short_name("Ana Silva (1a2b3c4d)"), "Ana (1a2b3c4d)");
        assert_eq!(short_name("Guest 1a2b3c4d"), "Guest 1a2b3c4d");
        assert_eq!(short_name("Ana [1a2b3c4d]"), "Ana [1a2b3c4d]");
        assert_eq!(short_name("Ana Silva · 1a2b3c4d -"), "Ana 1a2b3c4d");
        assert_eq!(short_name("1a2b3c4d"), "1a2b3c4d");
        assert_eq!(short_name("Kenji"), "Kenji");
        assert_eq!(short_name("   "), "   ");
        assert_eq!(short_name(""), "");
    }
}

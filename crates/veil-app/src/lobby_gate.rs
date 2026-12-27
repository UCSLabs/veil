//! The host's Lobby switch, and the warning before it goes off. The phone draws the same
//! rows and gets the warning as a sheet.
//!
//! Purpose: with the lobby on (the default) the host admits each guest. Turning it off lets
//! anyone with a valid invite link come straight in, so the host confirms first in a dialog
//! with Cancel and Turn off. Turning it back on needs no confirmation.
//!
//! Invariants:
//! - [`flip`] is pure. Turning the switch off only opens the warning; only Turn off in the
//!   warning changes the call.
//! - The host session enforces the switch (`veil_call::HostHandle::set_gate`). This module
//!   only asks and queues it. Identity checks, single-use invites, the seat limit and removal
//!   apply either way.
//! - With the lobby off the host gets no lobby reminder or alert: nobody new waits.

use eframe::egui;

use crate::i18n::{hover_text, tr};
use crate::parts::button::{Button, pair};
use crate::parts::layout::{Form, form};
use crate::parts::overlay::{self, overlay};
use crate::parts::row::Row;
use crate::parts::text;
use crate::screens::call::CallView;
use crate::theme::{MUTED, S2, Type};

/// What a click on the Lobby switch does.
#[derive(Debug, PartialEq, Eq)]
pub enum Flip {
    /// Change the call now.
    Apply(bool),
    /// Open the warning; the call keeps its lobby until the host confirms.
    Ask,
    /// The switch did not move.
    Nothing,
}

/// What moving the switch from `on` to `wanted` does: off asks first, on applies at once.
pub fn flip(on: bool, wanted: bool) -> Flip {
    match (on, wanted) {
        (true, false) => Flip::Ask,
        (false, true) => Flip::Apply(true),
        _ => Flip::Nothing,
    }
}

/// The host's Lobby switch and, on the desktop, its alerts, as rows of a group in the People
/// panel. Not for a demo, which has no real guests.
pub fn rows(view: &mut CallView, ui: &mut egui::Ui) {
    let mut wanted = view.call.lobby_on;
    Row::new("Lobby")
        .hint(
            "On: guests wait until you admit them. Off: anyone with a valid invite link joins \
                 straight away. Each link still works once, and you can still remove people.",
        )
        .switch(ui, &mut wanted);
    moved(view, wanted);
    if form(ui.ctx()) == Form::Desktop {
        let on = view.call.lobby_on;
        Row::new("Alerts")
            .enabled(on)
            .hint(if on {
                "When someone starts waiting, your system shows a notification with their name and plays its sound, and Veil's taskbar button flashes."
            } else {
                "Alerts are for the lobby, which is off."
            })
            .switch(ui, &mut view.lobby_alerts);
    }
}

/// Acts on the host moving the Lobby switch to `wanted`, on desktop or phone.
fn moved(view: &mut CallView, wanted: bool) {
    match flip(view.call.lobby_on, wanted) {
        Flip::Apply(on) => {
            view.call.set_lobby(on);
            view.notify(crate::i18n::tr(
                "Lobby on. Guests wait for you to admit them.",
            ));
        }
        Flip::Ask => view.lobby_warning = true,
        Flip::Nothing => {}
    }
}

/// Whether the warning should be drawn this frame. Closes it once it no longer applies.
fn warning_open(view: &mut CallView) -> bool {
    if view.lobby_warning && (!view.call.is_host || !view.call.lobby_on) {
        view.lobby_warning = false;
    }
    view.lobby_warning
}

/// The host's answer in the warning: Turn off (`true`), or Cancel or closing it (`false`).
fn answer(view: &mut CallView, turn_off: bool) {
    if turn_off {
        view.call.set_lobby(false);
        view.notify(crate::i18n::tr(
            "Lobby off. Guests with an invite link join straight away.",
        ));
    }
    view.lobby_warning = false;
}

/// The warning's line and its detail.
const WARNING: &str = "Guests with a valid link join straight away, without you admitting them.";
const WARNING_DETAIL: &str = "Anyone holding a valid link can join, so share links only \
    with people you trust. Each link still works once, the call still has a size limit, and \
    you can still remove people. Anyone already waiting still needs you to admit them.";

/// The warning before the lobby goes off, while the host has it open: a dialog, or a sheet on
/// the phone. Closing it keeps the lobby on.
pub fn show(view: &mut CallView, ctx: &egui::Context) {
    if !warning_open(view) {
        return;
    }
    let ui = crate::screens::panels::over(ctx, "lobby-off");
    let close = match form(ctx) {
        Form::Desktop => "Close (Esc)",
        Form::Phone => "Close",
    };
    let mut chosen = None;
    let title = "Turn off the lobby?";
    let open = overlay(&ui, "lobby-off", title, close, overlay::DIALOG, |ui| {
        let line = text::centred(ui, tr(WARNING), Type::Secondary, MUTED);
        hover_text(line, tr(WARNING_DETAIL));
        ui.add_space(S2);
        let (cancel, off) = pair(
            ui,
            Button::secondary("Cancel").hint("Keeps the lobby on."),
            Button::primary("Turn off").hint("Lets guests with a valid link join straight away."),
        );
        if off.clicked() {
            chosen = Some(true);
        } else if cancel.clicked() {
            chosen = Some(false);
        }
    });
    if let Some(turn_off) = chosen.or((!open).then_some(false)) {
        answer(view, turn_off);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_the_lobby_off_asks_first() {
        assert_eq!(flip(true, false), Flip::Ask);
    }

    #[test]
    fn turning_the_lobby_on_needs_no_confirmation() {
        assert_eq!(flip(false, true), Flip::Apply(true));
    }

    #[test]
    fn a_switch_that_did_not_move_does_nothing() {
        assert_eq!(flip(true, true), Flip::Nothing);
        assert_eq!(flip(false, false), Flip::Nothing);
    }
}

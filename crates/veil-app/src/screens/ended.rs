//! The screen after a call: why it ended, how long it lasted, and the ways on.
//!
//! Invariant: the reason is always shown in full. It may be a security state, such as being
//! removed from the call or a host who did not let you in.

use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, Sense, vec2};

use crate::app::{Screen, VeilApp};
use crate::model::{Call, CallStatus, clock};
use crate::parts::button::{Button, Size, centred_link};
use crate::parts::layout::{Form, form};
use crate::parts::page::{self, Part};
use crate::parts::text;
use crate::theme::{self, S1, S3, S6, Type};

/// Wider than `page::COLUMN`, so that a short reason fits on one or two lines. A longer one wraps
/// over more of them: `text::centred_heading` never cuts it.
const COLUMN: f32 = 440.0;
const LOGO: f32 = 96.0;

/// What the screen shows about the call that ended.
pub struct Ended {
    pub title: String,
    pub lasted: Duration,
    pub reason: String,
}

impl Ended {
    pub fn of(call: &Call, now: Instant) -> Self {
        let reason = match &call.status {
            CallStatus::Ended(reason) => reason.clone(),
            _ => String::from("You left the call"),
        };
        Self {
            title: call.title.clone(),
            lasted: call.elapsed(now),
            reason,
        }
    }
}

/// After leaving: why, how long the call lasted, and the way back. One screen for desktop and
/// phone (LAY-01): `parts::page::start` puts the buttons where each needs them.
pub fn show(app: &mut VeilApp, ui: &mut egui::Ui) {
    let Screen::Ended(ended) = &app.screen else {
        return;
    };
    match draw(ui, ended) {
        Some(Pressed::Home) => app.go_home(),
        Some(Pressed::Report) => app.diagnostics.open(),
        None => {}
    }
}

/// What was pressed on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Home,
    Report,
}

/// Draws the screen from what it shows alone, so a test can draw it without the app.
fn draw(ui: &mut egui::Ui, ended: &Ended) -> Option<Pressed> {
    let mut pressed = None;
    page::start(ui, "ended", COLUMN, |ui, part| match part {
        Part::Body => {
            ui.spacing_mut().item_spacing.y = S1;
            logo(ui);
            ui.add_space(S6);
            text::centred_heading(ui, &ended.reason, Type::Page);
            let facts = format!("{} · {}", ended.title, clock(ended.lasted));
            text::centred(ui, &facts, Type::Body, theme::MUTED);
        }
        Part::Actions => {
            let form = form(ui.ctx());
            ui.spacing_mut().item_spacing.y = S3;
            ui.add_space(form.pick(S6, 0.0));
            // The phone keeps the button lowest, nearest the thumb.
            let order = match form {
                Form::Desktop => [Pressed::Home, Pressed::Report],
                Form::Phone => [Pressed::Report, Pressed::Home],
            };
            for action in order {
                let response = match action {
                    Pressed::Home => Button::primary("Back to home")
                        .size(Size::Panel)
                        .width(form.pick(220.0, f32::INFINITY))
                        .centred()
                        .show(ui),
                    Pressed::Report => centred_link(ui, "Connection report"),
                };
                if response.clicked() {
                    pressed = Some(action);
                }
            }
        }
    });
    pressed
}

/// Veil's mark, still: nothing is going on any more.
fn logo(ui: &mut egui::Ui) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), LOGO), Sense::hover());
    let rect = Rect::from_center_size(row.center(), vec2(LOGO, LOGO));
    crate::logo::still(ui, rect, theme::PAGE);
}

#[cfg(all(test, windows))]
mod tests;

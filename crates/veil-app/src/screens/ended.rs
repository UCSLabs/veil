//! The screen after a call: why it ended, how long it lasted, and the ways on.
//!
//! Invariant: the reason is always shown. It may be a security state, such as being removed
//! from the call or a host who did not let you in. `reason.rs` picks the words.

use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, Sense, vec2};

mod reason;

use reason::{Badge, said};

use crate::app::{Screen, VeilApp};
use crate::model::{Call, CallStatus, clock};
use crate::parts::button::{Button, Size, centred_link};
use crate::parts::layout::{Form, form};
use crate::parts::page::{self, Part};
use crate::parts::text;
use crate::theme::{self, R_XL, S1, S3, S6, Type};

/// Wide enough for the longest reason on two lines.
const COLUMN: f32 = 440.0;
const BADGE: f32 = 96.0;
const GLYPH: f32 = 36.0;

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
            let said = said(&ended.reason);
            ui.spacing_mut().item_spacing.y = S1;
            paint_badge(ui, said.badge);
            ui.add_space(S6);
            text::centred_heading(ui, said.title, Type::Page);
            if !said.detail.is_empty() {
                let line = text::centred(ui, said.detail, Type::Body, theme::MUTED);
                if !said.hint.is_empty() {
                    crate::i18n::hover_text(line, crate::i18n::tr(said.hint));
                }
            }
            if said.joined {
                let facts = format!("{} · {}", ended.title, clock(ended.lasted));
                text::centred(ui, &facts, Type::Body, theme::MUTED);
            }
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

/// Veil's mark, still, for an ordinary end; otherwise a glyph for what happened.
fn paint_badge(ui: &mut egui::Ui, badge: Badge) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), BADGE), Sense::hover());
    let rect = Rect::from_center_size(row.center(), vec2(BADGE, BADGE));
    let (icon, colour) = match badge {
        Badge::Logo => return crate::logo::still(ui, rect, theme::PAGE),
        Badge::Quiet(icon) => (icon, theme::MUTED),
        Badge::Warn(icon) => (icon, theme::WARN),
    };
    ui.painter().rect_filled(rect, R_XL, theme::TILE);
    icon.paint(ui.painter(), rect.center(), GLYPH, colour);
}

#[cfg(all(test, windows))]
mod tests;

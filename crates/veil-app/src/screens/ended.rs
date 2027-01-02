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
use crate::parts::button::{Button, Size, centred_link, pair};
use crate::parts::layout::{Form, form};
use crate::parts::page::{self, Half, Part};
use crate::parts::text;
use crate::theme::{self, R_XL, S1, S3, S4, S5, S6, Type};

/// Wider than `page::COLUMN`, so that a short reason fits on one or two lines. A longer one wraps
/// over more of them: `text::centred_heading` never cuts it.
const COLUMN: f32 = 440.0;
/// Wide enough for the badge beside the words.
const WIDE: f32 = 760.0;
const BADGE: f32 = 96.0;
const WIDE_BADGE: f32 = 168.0;
/// The glyph's share of its badge.
const GLYPH: f32 = 0.375;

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
    if page::is_wide(ui, ui.available_width() - 2.0 * S4) {
        return beside(ui, ended);
    }
    let mut pressed = None;
    page::start(ui, "ended", COLUMN, |ui, part| match part {
        Part::Body => {
            let said = said(&ended.reason);
            ui.spacing_mut().item_spacing.y = S1;
            paint_badge(ui, said.badge, BADGE);
            ui.add_space(S6);
            text::centred_heading(ui, said.title, Type::Page);
            if !said.detail.is_empty() {
                let line = text::centred(ui, said.detail, Type::Body, theme::MUTED);
                if !said.hint.is_empty() {
                    line.on_hover_text(said.hint);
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

/// A wide window: the badge, and beside it the words and both buttons in one row.
fn beside(ui: &mut egui::Ui, ended: &Ended) -> Option<Pressed> {
    let mut pressed = None;
    let said = said(&ended.reason);
    page::start(ui, "ended-wide", WIDE, |ui, part| {
        if part == Part::Actions {
            return;
        }
        page::columns(ui, 0.3, |ui, half| match half {
            Half::First => paint_badge(ui, said.badge, WIDE_BADGE),
            Half::Second => {
                ui.spacing_mut().item_spacing.y = S1;
                text::heading(ui, said.title, Type::Page);
                if !said.detail.is_empty() {
                    let line = text::muted(ui, said.detail, Type::Body);
                    if !said.hint.is_empty() {
                        line.on_hover_text(said.hint);
                    }
                }
                if said.joined {
                    let facts = format!("{} · {}", ended.title, clock(ended.lasted));
                    text::muted(ui, &facts, Type::Body);
                }
                ui.add_space(S5);
                let report = Button::secondary("Connection report").size(Size::Panel);
                let home = Button::primary("Back to home").size(Size::Panel);
                let (report, home) = pair(ui, report, home);
                if home.clicked() {
                    pressed = Some(Pressed::Home);
                } else if report.clicked() {
                    pressed = Some(Pressed::Report);
                }
            }
        });
    });
    pressed
}

/// Veil's mark, still, for an ordinary end; otherwise a glyph for what happened.
fn paint_badge(ui: &mut egui::Ui, badge: Badge, size: f32) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
    let rect = Rect::from_center_size(row.center(), vec2(size, size));
    let (icon, colour) = match badge {
        Badge::Logo => return crate::logo::still(ui, rect, theme::PAGE),
        Badge::Quiet(icon) => (icon, theme::MUTED),
        Badge::Warn(icon) => (icon, theme::WARN),
    };
    ui.painter().rect_filled(rect, R_XL, theme::TILE);
    icon.paint(ui.painter(), rect.center(), size * GLYPH, colour);
}

#[cfg(all(test, windows))]
mod tests;

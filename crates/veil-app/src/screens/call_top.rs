//! The quiet line across the top of a call (VEIL-04): title, lock, time and, in a demo, the Demo
//! chip. The desktop adds a chip when a meeting is due, the phone its Share and Flip buttons.
//!
//! Invariants:
//! - The lock is always there and always opens Security. It is green only once the call's keys
//!   are in use, never while still on the way in (WRD-10).
//! - Everything else about the call is on the bar, under More or in a panel.

use std::time::Instant;

use eframe::egui::{Color32, Frame, Margin, Panel as Edge, Role, Sense, Ui, WidgetInfo, vec2};

use crate::icons::Icon;
use crate::model::{CallStatus, clock};
use crate::parts::chip;
use crate::parts::layout::{Form, bar, fill_for, focus_ring, form};
use crate::parts::text::{self, Place};
use crate::screens::call::{CallView, toggle};
use crate::screens::panels::Panel;
use crate::theme::{self, MUTED, PAGE, R_SM, S2, S3, S4, S6, SPEAKING, TEXT, Type};

const HEIGHT: f32 = 64.0;
/// The least of a long title that still shows.
const TITLE: f32 = 48.0;

pub fn show(view: &mut CallView, app: &mut crate::app::VeilApp, ui: &mut Ui, now: Instant) {
    Edge::top("call_top")
        .exact_size(HEIGHT)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(PAGE)
                .inner_margin(Margin::symmetric(S6 as i8, 0)),
        )
        .show(ui, |ui| {
            bar(ui, HEIGHT, |ui| {
                let room = ui.available_width() * 0.6;
                facts(view, ui, now, room);
                ui.add_space(S2);
                super::calendar::call_chip(app, ui);
            });
        });
}

/// Title, lock, time and Demo, from the reading edge, in `room`. The title gives way first.
pub fn facts(view: &mut CallView, ui: &mut Ui, now: Instant, room: f32) {
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.x);
    let clock = clock(view.call.elapsed(now));
    let line = |text: &str, role| text::line(ui, text, role, f32::INFINITY).size().x;
    let mut rest = form(ui.ctx()).target() + line(&widest(&clock), Type::Body);
    if view.call.demo {
        // The gap before the chip and the space inside it.
        rest += S4 + 2.0 * S3 + line(crate::i18n::tr("Demo"), Type::Small);
    }
    title(ui, &view.call.title, (room - rest).max(TITLE));
    if lock(ui, &view.call.status, view.panel == Some(Panel::Security)) {
        view.panel = toggle(view.panel, Panel::Security);
    }
    time(ui, &clock);
    if view.call.demo {
        ui.add_space(S4);
        chip::warning(ui, "Demo", "Other people are simulated.");
    }
    ui.spacing_mut().item_spacing.x = gap;
}

/// The call's name on one line. A long one is cut, and its tooltip has all of it.
fn title(ui: &mut Ui, title: &str, room: f32) {
    let role = match form(ui.ctx()) {
        Form::Desktop => Type::Bar,
        Form::Phone => Type::Sheet,
    };
    let words = text::line(ui, title, role, room);
    let (rect, response) = ui.allocate_exact_size(words.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, title));
    let cut = words.elided;
    text::paint(ui, rect, words, Place::Start, TEXT);
    if cut {
        crate::i18n::hover_text(response, title);
    }
}

/// The lock. True when pressed.
fn lock(ui: &mut Ui, status: &CallStatus, open: bool) -> bool {
    let secure = matches!(status, CallStatus::Live | CallStatus::Reconnecting);
    let (name, hint, ink) = if secure {
        (
            crate::i18n::tr("Encrypted"),
            crate::i18n::tr(
                "End-to-end encrypted. Show safety numbers and how each person is connected.",
            ),
            SPEAKING,
        )
    } else {
        (
            crate::i18n::tr("Security"),
            crate::i18n::tr("Safety numbers and connections"),
            MUTED,
        )
    };
    let side = form(ui.ctx()).target();
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), open, name));
    let rest = if open {
        theme::RAISED_HOVER
    } else {
        Color32::TRANSPARENT
    };
    let fill = fill_for(&response, rest, theme::RAISED_HOVER, theme::RAISED_PRESSED);
    ui.painter().rect_filled(rect, R_SM, fill);
    Icon::Lock.paint(ui.painter(), rect.center(), 16.0, ink);
    focus_ring(ui, &response, rect, R_SM);
    crate::i18n::hover_text(response, hint).clicked()
}

/// The call time in a box as wide as its widest digits, so what follows does not move.
fn time(ui: &mut Ui, time: &str) {
    let size = text::line(ui, &widest(time), Type::Body, f32::INFINITY).size();
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| {
        let spoken = crate::i18n::trf("Call time {text}", &[("text", time)]);
        WidgetInfo::labeled(Role::Label, true, spoken)
    });
    let words = text::line(ui, time, Type::Body, f32::INFINITY);
    text::paint(ui, rect, words, Place::Start, MUTED);
}

fn widest(time: &str) -> String {
    let zero = |c: char| if c.is_ascii_digit() { '0' } else { c };
    time.chars().map(zero).collect()
}

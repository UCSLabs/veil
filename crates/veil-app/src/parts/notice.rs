//! What Veil tells you without being asked: a toast that goes by itself, a card that stays
//! while something needs you, and the line under a field that says what is wrong.
//!
//! Invariants:
//! - A toast is never the only place a security state is shown, because it goes away.
//! - All three are announced by a screen reader when they appear, without taking the focus.

use eframe::egui::{
    self, Align2, Frame, Id, Margin, Order, Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2,
};

use super::button::{Button, Size};
use super::chip::Meaning;
use super::layout::{Lane, across, column, rtl};
use super::text::{self, Place};
use crate::icons::Icon;
use crate::theme::{self, LINE, MUTED, R_MD, R_SM, RAISED, S1, S2, S3, S4, TEXT, TILE, Type};

/// Asks a screen reader to read `id` when it appears or changes.
fn announce(ctx: &egui::Context, id: Id) {
    ctx.accesskit_node_builder(id, |node| node.set_live(egui::accesskit::Live::Polite));
}

/// A short message in the middle at the bottom, `above` points from the edge so it clears an
/// action bar. The caller shows it for as long as it should stay. Returns true when `action`,
/// the one thing to do about it, was pressed.
pub fn toast(ui: &Ui, id: &str, message: &str, action: Option<&str>, above: f32) -> bool {
    let message = text::words(message);
    let mirrored = rtl();
    let room = ui.ctx().content_rect().width() - 2.0 * S4;
    egui::Area::new(Id::unique(("veil-toast", id)))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -above))
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(RAISED)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(R_SM)
                .inner_margin(Margin::symmetric(16, 4))
                .show(ui, |ui| {
                    ui.with_layout(across(mirrored), |ui| {
                        ui.spacing_mut().item_spacing.x = S3;
                        let taken = if action.is_some() { 120.0 } else { 0.0 };
                        let width = room - 2.0 * S4 - taken;
                        let words = text::wrapped(ui, message, Type::Secondary, width);
                        let size = vec2(words.size().x, 36.0_f32.max(words.size().y));
                        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
                        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, message));
                        announce(ui.ctx(), response.id);
                        text::paint(ui, rect, words, Place::Start, TEXT);
                        action.is_some_and(|label| {
                            Button::secondary(label)
                                .size(Size::Compact)
                                .show(ui)
                                .clicked()
                        })
                    })
                    .inner
                })
                .inner
        })
        .inner
}

/// Something that stays until it is dealt with, such as a firewall in the way. A short title,
/// one line of detail (may be empty), and the actions `add` draws under them.
pub fn card<R>(
    ui: &mut Ui,
    meaning: Meaning,
    title: &str,
    detail: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let (title, detail) = (text::words(title), text::words(detail));
    let layout = column(rtl());
    Frame::new()
        .fill(TILE)
        .corner_radius(R_MD)
        .inner_margin(Margin::same(S4 as i8))
        .show(ui, |ui| {
            ui.with_layout(layout, |ui| {
                let width = ui.available_width();
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = S1;
                let words = text::wrapped(ui, title, Type::Button, width - 28.0);
                let size = vec2(width, words.size().y.max(20.0));
                let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
                announce(ui.ctx(), response.id);
                let mut lane = Lane::new(rect, 0.0);
                let icon = match meaning {
                    Meaning::Good | Meaning::New => Icon::Info,
                    Meaning::Warn | Meaning::Bad => Icon::Warn,
                };
                icon.paint(
                    ui.painter(),
                    lane.start(18.0).center(),
                    18.0,
                    meaning.colour(),
                );
                lane.start(S2 + 2.0);
                text::paint(ui, lane.rest(), words, Place::Start, TEXT);
                if !detail.is_empty() {
                    text::coloured(ui, detail, Type::Small, MUTED);
                }
                ui.add_space(S2);
                add(ui)
            })
            .inner
        })
        .inner
}

/// What is wrong, in red words, under the thing it is about.
pub fn error(ui: &mut Ui, message: &str) -> Response {
    let response = text::coloured(ui, message, Type::Small, theme::DANGER_TEXT);
    announce(ui.ctx(), response.id);
    response
}

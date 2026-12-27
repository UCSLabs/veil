//! The pop-up menu under or over a button. Its rows are `Row`s, and it can also hold a
//! `switch::level` or `switch::segmented`.
//!
//! Invariants:
//! - A menu never opens another pop-up: egui keeps one open, so the first would vanish. Show a
//!   second page in the same menu, with [`back`] at its top.
//! - It closes on Escape and on a press outside. A row that acts calls `ui.close()` itself, so
//!   switches and levels can be changed without the menu going away.

use eframe::egui::{
    self, Frame, Margin, PopupCloseBehavior, RectAlign, Response, Role, Sense, Stroke, Ui,
    WidgetInfo, vec2,
};

use super::layout::{Lane, column, fill_for, focus_ring_inside, form, paint_chevron, rtl};
use super::text::{self, Place};
use crate::theme::{self, LINE, R_MD, R_XS, S1, S2, S3, SURFACE, TEXT, Type};

/// The usual width of a menu. It holds a device name.
pub const WIDTH: f32 = 280.0;

/// Shows a menu named `name` from `anchor`, `width` wide, while it is open.
pub fn menu<R>(
    ui: &Ui,
    anchor: &Response,
    name: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let mirrored = rtl();
    let row = form(ui.ctx()).pick(38.0, 48.0);
    let screen = ui.ctx().content_rect().size();
    let width = width.min(screen.x - 2.0 * theme::S4);
    let (below, above) = if mirrored {
        (RectAlign::BOTTOM_END, RectAlign::TOP_END)
    } else {
        (RectAlign::BOTTOM_START, RectAlign::TOP_START)
    };
    egui::Popup::menu(anchor)
        .accessible_name(text::words(name))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .align(below)
        .align_alternatives(&[
            above,
            RectAlign::BOTTOM_END,
            RectAlign::TOP_END,
            RectAlign::BOTTOM_START,
            RectAlign::TOP_START,
        ])
        .gap(S2)
        .layout(column(mirrored))
        .frame(
            Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(R_MD)
                .inner_margin(Margin::same(6)),
        )
        .show(|ui| {
            // A pop-up otherwise stops at 400 points and scrolls with room to spare.
            ui.set_max_height(screen.y);
            ui.set_width(width - 12.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = row;
            egui::ScrollArea::vertical()
                .max_height((screen.y - 96.0).max(120.0))
                .show(ui, |ui| {
                    ui.set_width(width - 12.0);
                    add(ui)
                })
                .inner
        })
        .map(|shown| shown.inner)
}

/// A small heading over the rows that follow.
pub fn heading(ui: &mut Ui, label: &str) {
    let label = text::words(label);
    ui.add_space(S1);
    let width = ui.available_width();
    let words = text::line(ui, &label.to_uppercase(), Type::Section, width - 2.0 * S3);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, words.size().y + 2.0 * S1 + S1), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, label));
    let inside = Lane::new(rect, S3).rest();
    text::paint(ui, inside, words, Place::Start, theme::MUTED);
}

/// A hairline between two kinds of row.
pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 13.0), Sense::hover());
    let line = Lane::new(rect, S3).rest();
    ui.painter()
        .hline(line.x_range(), rect.center().y, Stroke::new(1.0, LINE));
}

/// The top of a menu's second page: an arrow back and the page's title. `hint` is what the
/// arrow does, such as "Back".
pub fn back(ui: &mut Ui, title: &str, hint: &str) -> Response {
    let (title, hint) = (text::words(title), text::words(hint));
    let width = ui.available_width();
    let words = text::line(ui, title, Type::Button, width - 2.0 * S3 - 24.0);
    let height = ui.spacing().interact_size.y.max(words.size().y + 2.0 * S2);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let spoken = format!("{hint}, {title}");
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, ui.is_enabled(), &spoken));
    let clear = egui::Color32::TRANSPARENT;
    let fill = fill_for(&response, clear, theme::RAISED_HOVER, theme::RAISED_PRESSED);
    ui.painter().rect_filled(rect, R_XS, fill);
    let mut lane = Lane::new(rect, S3);
    paint_chevron(ui, lane.start(12.0).center(), true, theme::MUTED);
    lane.start(S3);
    text::paint(ui, lane.rest(), words, Place::Start, TEXT);
    focus_ring_inside(ui, &response, rect, R_XS);
    crate::i18n::hover_text(response, hint)
}

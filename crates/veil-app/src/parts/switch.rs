//! A switch, a choice between two to four short options, and a level.
//!
//! Invariant: a switch acts at once (CTL-02). It says "on" by its fill and its knob, and to a
//! screen reader by its state.

use eframe::egui::{Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2};

use super::layout::{Lane, chosen_edge, focus_ring, focus_ring_inside, form, rtl};
use super::slider::slider_sized;
use super::text::{self, Place};
use crate::theme::{self, MUTED, R_SM, R_XS, RAISED, S1, TEXT, TILE, Type};

/// The drawn size. What can be pressed is larger on the phone.
pub const SWITCH: Vec2 = vec2(44.0, 26.0);
const KNOB: f32 = 20.0;

/// A switch on its own, named `name`. In a list, use `Row::switch` instead, where the whole
/// row can be pressed.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let height = form(ui.ctx()).target();
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(SWITCH.x, height), sense);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, name));
    let track = Rect::from_center_size(rect.center(), SWITCH);
    let lit = ui.is_enabled() && response.hovered();
    paint_switch(ui, track, *on, ui.is_enabled(), lit);
    focus_ring(ui, &response, track, 13);
    response
}

/// Paints a switch in `track`. The knob is at the end of the line when it is on. `on_hover` is
/// whether the pointer is on the switch or its row. A lit row is almost the colour of an off
/// track, so the track then has an edge.
pub fn paint_switch(ui: &Ui, track: Rect, on: bool, enabled: bool, on_hover: bool) {
    let fill = if on && enabled {
        theme::ACCENT
    } else {
        theme::SWITCH_OFF
    };
    let painter = ui.painter();
    painter.rect_filled(track, 13, fill);
    if on_hover && !on {
        painter.rect_stroke(track, 13, Stroke::new(1.0, MUTED), StrokeKind::Inside);
    }
    let inset = track.height() / 2.0;
    let x = if on != rtl(ui) {
        track.right() - inset
    } else {
        track.left() + inset
    };
    let knob = if enabled { TEXT } else { MUTED };
    painter.circle_filled(pos2(x, track.center().y), KNOB / 2.0, knob);
}

/// Two to four short options in one bar, `chosen` being the index of the current one.
/// `name` says what is being chosen. Returns true when the choice changed.
pub fn segmented(ui: &mut Ui, name: &str, options: &[&str], chosen: &mut usize) -> bool {
    let height = form(ui.ctx()).pick(36.0, 44.0);
    let words: Vec<_> = options
        .iter()
        .map(|option| text::line(ui, option, Type::Button, f32::INFINITY))
        .collect();
    let height = words.iter().fold(height, |height, words| {
        height.max(words.size().y + 2.0 * S1 + S1)
    });
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(track, R_SM, TILE);
    let each = (track.width() - 2.0 * S1) / options.len().max(1) as f32;
    let mut lane = Lane::new(ui, track, S1);
    let mut changed = false;
    for (index, option) in options.iter().enumerate() {
        let part = lane.start(each);
        // The whole height can be pressed; the painted part is a little smaller.
        let sense = if ui.is_enabled() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let id = ui.scope_id().with(("segment", name, index));
        let response = ui.interact(part, id, sense);
        if response.clicked() && *chosen != index {
            *chosen = index;
            changed = true;
        }
        let on = *chosen == index;
        response.widget_info(|| {
            let spoken = format!("{name}, {option}");
            WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, spoken)
        });
        let inner = part.shrink2(vec2(0.0, S1));
        if on {
            ui.painter().rect_filled(inner, R_XS, RAISED);
        }
        if on && ui.is_enabled() {
            chosen_edge(ui.painter(), inner, R_XS);
        }
        focus_ring_inside(ui, &response, inner, R_XS);
        let ink = if ui.is_enabled() && (on || response.hovered()) {
            TEXT
        } else {
            MUTED
        };
        let role = if on { Type::Button } else { Type::Secondary };
        let words = text::line(ui, option, role, each - 2.0 * S1);
        text::paint(ui, part, words, Place::Middle, ink);
    }
    changed
}

/// A level from 0 to `max`, where 1 is normal. Drag, click, or use the arrow keys.
pub fn level(ui: &mut Ui, name: &str, value: &mut f32, max: f32) -> Response {
    let size = vec2(ui.available_width(), form(ui.ctx()).target());
    slider_sized(ui, value, max, size, name)
}

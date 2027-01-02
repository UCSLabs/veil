//! The slider behind `switch::level` and the volume rows of the older menus: its drawing, its
//! keys and its whole percents.
//!
//! Invariant: with room above 100%, the normal level holds the knob, so it is easy to find again.

use eframe::egui::{
    self, CornerRadius, Key, Rect, Response, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::layout::{form, rtl};
use crate::theme::{self, ACCENT, LINE, MUTED, TEXT};

const KNOB: f32 = 7.0;

/// A gain as a whole percentage.
pub fn percent(gain: f32) -> u16 {
    (gain.max(0.0) * 100.0).round() as u16
}

/// The gain for a point `t` (0 to 1) along a slider that ends at `max`: whole percents, held
/// at 100% when close to it so the normal level is easy to find again.
fn gain_at(t: f32, max: f32) -> f32 {
    let gain = (t.clamp(0.0, 1.0) * max * 100.0).round() / 100.0;
    if max > 1.0 && (gain - 1.0).abs() < 0.04 {
        1.0
    } else {
        gain
    }
}

/// A slim slider: a track filled in the accent colour up to a round knob, with a mark at 100%
/// when the slider goes past it. Drag, click, or use the arrow keys when focused.
///
/// It fills from the reading edge, so in a right-to-left `ui` it runs the other way.
pub fn slider(ui: &mut Ui, gain: &mut f32, max: f32, width: f32, label: &str) -> Response {
    let height = form(ui.ctx()).pick(24.0, 44.0);
    slider_sized(ui, gain, max, vec2(width, height), label)
}

/// [`slider`] with its own height, for the phone's larger touch target.
pub fn slider_sized(ui: &mut Ui, gain: &mut f32, max: f32, size: Vec2, label: &str) -> Response {
    let mirrored = rtl(ui);
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(size, sense);
    let track = Rect::from_min_max(
        pos2(rect.left() + KNOB, rect.center().y - 2.0),
        pos2(rect.right() - KNOB, rect.center().y + 2.0),
    );
    let old = *gain;
    if let Some(pointer) = response.interact_pointer_pos() {
        let along = (pointer.x - track.left()) / track.width();
        *gain = gain_at(if mirrored { 1.0 - along } else { along }, max);
    }
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let step = ui.input(|i| {
            i32::from(i.key_pressed(Key::ArrowRight)) - i32::from(i.key_pressed(Key::ArrowLeft))
        }) * if mirrored { -1 } else { 1 };
        if step != 0 {
            *gain = (*gain + step as f32 * 0.05).clamp(0.0, max);
        }
    }
    if (*gain - old).abs() > f32::EPSILON {
        response.mark_changed();
    }
    let value = f64::from(percent(*gain));
    response.widget_info(|| WidgetInfo::slider(enabled, value, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let at = |share: f32| {
        let share = if mirrored { 1.0 - share } else { share };
        track.left() + track.width() * share.clamp(0.0, 1.0)
    };
    let x = at(*gain / max);
    painter.rect_filled(track, CornerRadius::same(2), LINE);
    let from = if mirrored {
        track.right()
    } else {
        track.left()
    };
    let filled = Rect::from_two_pos(pos2(from, track.min.y), pos2(x, track.max.y));
    // One that is off has no fill, as a switch has none, so its dim knob stands clear.
    if enabled {
        painter.rect_filled(filled, CornerRadius::same(2), ACCENT);
    }
    if max > 1.0 {
        let normal = at(1.0 / max);
        painter.line_segment(
            [
                pos2(normal, track.top() - 3.0),
                pos2(normal, track.bottom() + 3.0),
            ],
            Stroke::new(1.5, MUTED),
        );
    }
    let active = enabled && (response.hovered() || response.dragged());
    let knob = pos2(x, rect.center().y);
    let ink = if enabled { TEXT } else { MUTED };
    painter.circle_filled(knob, if active { KNOB + 1.0 } else { KNOB }, ink);
    if response.has_focus() {
        painter.circle_stroke(knob, KNOB + 3.0, Stroke::new(2.0, theme::LINK));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_show_as_whole_percentages() {
        assert_eq!(percent(1.0), 100);
        assert_eq!(percent(2.0), 200);
        assert_eq!(percent(0.333), 33);
        assert_eq!(percent(-1.0), 0);
        assert_eq!(percent(8.0), 800, "the slider sets the end, not this");
    }

    #[test]
    fn slider_ends_and_whole_percents() {
        assert_eq!(gain_at(0.0, 2.0), 0.0);
        assert_eq!(gain_at(1.0, 2.0), 2.0);
        assert_eq!(gain_at(-0.5, 2.0), 0.0);
        assert_eq!(gain_at(0.256, 2.0), 0.51);
    }

    #[test]
    fn slider_holds_at_the_normal_level() {
        assert_eq!(gain_at(0.51, 2.0), 1.0);
        assert_eq!(gain_at(0.49, 2.0), 1.0);
        assert_eq!(gain_at(0.6, 2.0), 1.2);
        // A slider that ends at 100% has no hold.
        assert_eq!(gain_at(0.98, 1.0), 0.98);
    }
}

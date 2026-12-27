//! The frame of chat's pop-ups and the volume slider. The call bar's own menus are in
//! `bar_menus.rs`, and their rows in `parts/`.
//!
//! Purpose: one slider for every volume, on the desktop and the phone.
//!
//! Invariants:
//! - Nothing here opens a pop-up of its own. egui keeps one open pop-up per window
//!   (`Memory::popups`), so a drop-down inside a menu replaces the menu and the choice is
//!   lost. That is why the menus first shipped broken in 0.1.6.
//! - Every control reports a label and its state to screen readers.

use eframe::egui::{
    self, Color32, CornerRadius, Key, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2,
};

use crate::theme::{self, ACCENT, LINE, MUTED, SURFACE, TEXT};

const KNOB: f32 = 7.0;

/// The frame around every call-bar menu.
pub fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(8))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

/// A gain as a whole percentage.
pub fn percent(gain: f32) -> u16 {
    (gain.clamp(0.0, 6.0) * 100.0).round() as u16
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

/// [`slider`] with its own height, for the phone's larger touch target.
pub(crate) fn slider_sized(
    ui: &mut Ui,
    gain: &mut f32,
    max: f32,
    size: egui::Vec2,
    label: &str,
) -> Response {
    let rtl = crate::parts::layout::rtl();
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let track = Rect::from_min_max(
        pos2(rect.left() + KNOB, rect.center().y - 2.0),
        pos2(rect.right() - KNOB, rect.center().y + 2.0),
    );
    let old = *gain;
    if let Some(pointer) = response.interact_pointer_pos() {
        let along = (pointer.x - track.left()) / track.width();
        *gain = gain_at(if rtl { 1.0 - along } else { along }, max);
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
        }) * if rtl { -1 } else { 1 };
        if step != 0 {
            *gain = (*gain + step as f32 * 0.05).clamp(0.0, max);
        }
    }
    if (*gain - old).abs() > f32::EPSILON {
        response.mark_changed();
    }
    let value = f64::from(percent(*gain));
    response.widget_info(|| WidgetInfo::slider(true, value, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let at = |share: f32| {
        let share = if rtl { 1.0 - share } else { share };
        track.left() + track.width() * share.clamp(0.0, 1.0)
    };
    let x = at(*gain / max);
    painter.rect_filled(track, CornerRadius::same(2), LINE);
    let from = if rtl { track.right() } else { track.left() };
    let filled = Rect::from_two_pos(pos2(from, track.min.y), pos2(x, track.max.y));
    painter.rect_filled(filled, CornerRadius::same(2), ACCENT);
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
    let active = response.hovered() || response.dragged();
    let knob = pos2(x, rect.center().y);
    painter.circle_filled(knob, if active { KNOB + 1.0 } else { KNOB }, TEXT);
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

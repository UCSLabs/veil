//! The pieces the call bar's pop-up menus are built from: the menu frame, section headings,
//! choice rows with a tick, the volume row and a full-width on/off button. The slider is in
//! `parts/slider.rs`, the blur switch in `effects.rs` and the look grid in `swatches.rs`.
//!
//! Purpose: the Audio, Video and Effects menus look like Zoom's and Teams' (a list you tick,
//! not a drop-down inside a pop-up).
//!
//! Invariants:
//! - Nothing here opens a pop-up of its own. egui keeps one open pop-up per window
//!   (`Memory::popups`), so a drop-down inside a menu replaces the menu and the choice is
//!   lost. That is why the menus first shipped broken in 0.1.6.
//! - Every control reports a label and its state to screen readers.

// shortcut: the redesign (UI-01) leaves these old controls without users one screen at a time.
// The clean-up at the end of its stack removes them, and this line with them.
#![allow(dead_code)]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, WidgetInfo, pos2, vec2,
};

use crate::icons::Icon;
pub(crate) use crate::parts::slider::{percent, slider};
use crate::theme::{self, ACCENT, LINE, MUTED, RAISED, RAISED_HOVER, SURFACE, TEXT};

const ROW_H: f32 = 32.0;
/// Device lists longer than this scroll.
const LIST_MAX_H: f32 = 6.0 * ROW_H;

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

/// A small muted heading with an icon, at the top of a menu section.
pub fn section(ui: &mut Ui, icon: Icon, title: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let painter = ui.painter();
    icon.paint(
        painter,
        pos2(rect.left() + 12.0, rect.center().y),
        14.0,
        MUTED,
    );
    painter.text(
        pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::bold(12.0),
        MUTED,
    );
}

/// A setting in a list: the label at the left, a small switch at the right, the whole row
/// clickable and focusable. For side panels and menus, where a centred [`toggle_row`] would
/// float away from its switch. Flips `value` on click; the response is `changed()` then.
///
/// [`toggle_row`]: crate::widgets::toggle_row
pub fn switch_row(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    switch_row_with(ui, None, value, label)
}

/// A [`switch_row`] for a menu of icon rows (`person_menu.rs`): an icon in the left column,
/// the label after it, and a hover fill like the menu's other rows.
pub fn icon_switch_row(ui: &mut Ui, icon: Icon, value: &mut bool, label: &str) -> Response {
    switch_row_with(ui, Some(icon), value, label)
}

/// Where a menu row's icon is centred and its label starts, from the row's left edge.
pub const ROW_ICON_X: f32 = 14.0;
pub const ROW_TEXT_X: f32 = 34.0;

fn switch_row_with(ui: &mut Ui, icon: Option<Icon>, value: &mut bool, label: &str) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let on = *value;
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let hovered = response.hovered() && enabled;
    let colour = if enabled { TEXT } else { MUTED };
    let mut text_x = rect.left();
    if let Some(icon) = icon {
        if hovered {
            painter.rect_filled(rect, CornerRadius::same(6), RAISED_HOVER);
        }
        let at = pos2(rect.left() + ROW_ICON_X, rect.center().y);
        icon.paint(painter, at, 15.0, MUTED);
        text_x += ROW_TEXT_X;
    }
    // In a row of icons the switch keeps clear of the hover fill's rounded edge.
    let rect = if icon.is_some() {
        rect.shrink2(vec2(8.0, 0.0))
    } else {
        rect
    };
    painter.text(
        pos2(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        colour,
    );
    let track = switch_track(rect);
    let fill = match (on && enabled, hovered) {
        (true, true) => theme::ACCENT_HOVER,
        (true, false) => ACCENT,
        (false, true) => RAISED_HOVER,
        (false, false) => RAISED,
    };
    let round = (SWITCH.y / 2.0) as u8;
    painter.rect_filled(track, round, fill);
    if !on {
        painter.rect_stroke(track, round, Stroke::new(1.0, LINE), StrokeKind::Inside);
    }
    let knob_x = if on {
        track.right() - SWITCH.y / 2.0
    } else {
        track.left() + SWITCH.y / 2.0
    };
    let knob = if on { Color32::WHITE } else { colour };
    painter.circle_filled(pos2(knob_x, track.center().y), SWITCH.y / 2.0 - 3.0, knob);
    if response.has_focus() {
        painter.rect_stroke(
            track.expand(3.0),
            round + 3,
            Stroke::new(2.0, TEXT),
            StrokeKind::Outside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The switch in a [`switch_row`].
const SWITCH: egui::Vec2 = vec2(34.0, 20.0);

/// Where a row's switch goes: flush with its right edge, on its centre line.
fn switch_track(row: Rect) -> Rect {
    Rect::from_center_size(pos2(row.right() - SWITCH.x / 2.0, row.center().y), SWITCH)
}

/// A thin line between menu sections.
pub fn divider(ui: &mut Ui) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, LINE);
    ui.add_space(4.0);
}

/// One choice in a list: a tick when chosen, the name cut short with "…" if it is long
/// (the full name is then in the tooltip). Returns the row's response; it was picked when
/// `clicked()`.
pub fn choice(ui: &mut Ui, label: &str, chosen: bool) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, CornerRadius::same(6), RAISED_HOVER);
    }
    if chosen {
        tick(painter, pos2(rect.left() + 13.0, rect.center().y), theme::LINK);
    }
    let text_left = rect.left() + 28.0;
    let mut job = egui::text::LayoutJob::single_section(
        label.to_string(),
        egui::TextFormat::simple(FontId::proportional(13.5), TEXT),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - 8.0 - text_left);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let elided = galley.elided;
    painter.galley(
        pos2(text_left, rect.center().y - galley.size().y / 2.0),
        galley,
        TEXT,
    );
    if elided {
        response.on_hover_text(label)
    } else {
        response
    }
}

/// A list of devices with "default" first. Returns the new choice when one was picked
/// (`Some(None)` for the default).
pub fn device_list(
    ui: &mut Ui,
    id: &str,
    list: &[crate::devices::Device],
    chosen: Option<&str>,
    default: &str,
) -> Option<Option<String>> {
    let mut picked = None;
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(LIST_MAX_H)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // A choice that was unplugged shows the default as ticked, as the label does.
            let known = chosen.filter(|c| list.iter().any(|d| d.id == *c));
            if choice(ui, default, known.is_none()).clicked() && chosen.is_some() {
                picked = Some(None);
            }
            for device in list {
                let this = known == Some(device.id.as_str());
                if choice(ui, &device.name, this).clicked() && !this {
                    picked = Some(Some(device.id.clone()));
                }
            }
        });
    picked
}

/// A volume row: speaker icon, slider and the percentage. Returns true when it moved.
pub fn volume(ui: &mut Ui, label: &str, gain: &mut f32, max: f32, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (icon, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
        Icon::Volume.paint(ui.painter(), icon.center(), 14.0, MUTED);
        let width = ui.available_width() - 44.0;
        changed = slider(ui, gain, max, width, label)
            .on_hover_text(hint)
            .changed();
        let (text, _) = ui.allocate_exact_size(vec2(36.0, 24.0), Sense::hover());
        ui.painter().text(
            text.right_center(),
            Align2::RIGHT_CENTER,
            format!("{}%", percent(*gain)),
            FontId::proportional(12.5),
            MUTED,
        );
    });
    changed
}

/// The edge round a choice filled in the accent colour. The fill alone is under 3:1 against the
/// surfaces around it (A11Y-03). Paint it before the focus ring, which goes over it.
pub(in crate::screens) fn chosen_edge(painter: &egui::Painter, rect: Rect, radius: u8) {
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.5, theme::LINK),
        StrokeKind::Inside,
    );
}

/// A full-width button with an icon, filled in the accent colour while `on`. Sized and coloured
/// like `effects::blur_switch`.
pub fn toggle_button(ui: &mut Ui, icon: Icon, label: &str, on: bool) -> Response {
    const ICON: f32 = 16.0;
    const GAP: f32 = 8.0;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let fill = if on {
        ACCENT
    } else if response.hovered() {
        RAISED_HOVER
    } else {
        RAISED
    };
    painter.rect_filled(rect, CornerRadius::same(8), fill);
    if on {
        chosen_edge(painter, rect, 8);
    }
    if response.has_focus() {
        painter.rect_stroke(rect, 8, Stroke::new(2.0, TEXT), StrokeKind::Inside);
    }
    let colour = if on { Color32::WHITE } else { TEXT };
    let galley = painter.layout_no_wrap(label.to_string(), FontId::proportional(13.0), colour);
    let left = rect.center().x - (ICON + GAP + galley.size().x) / 2.0;
    let y = rect.center().y;
    icon.paint(painter, pos2(left + ICON / 2.0, y), ICON, colour);
    let text_at = pos2(left + ICON + GAP, y - galley.size().y / 2.0);
    painter.galley(text_at, galley, colour);
    response
}

/// A tick mark, for the chosen row.
fn tick(painter: &egui::Painter, c: egui::Pos2, colour: Color32) {
    let stroke = Stroke::new(2.0, colour);
    painter.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x - 1.5, c.y + 3.5)], stroke);
    painter.line_segment(
        [pos2(c.x - 1.5, c.y + 3.5), pos2(c.x + 5.0, c.y - 4.0)],
        stroke,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_sits_flush_right_on_the_rows_centre_line() {
        let row = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, ROW_H));
        let track = switch_track(row);
        assert_eq!(track.right(), row.right());
        assert_eq!(track.center().y, row.center().y);
        assert_eq!(track.size(), SWITCH);
    }
}

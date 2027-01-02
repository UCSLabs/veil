//! Veil's own controls: call-bar buttons, pill buttons, avatars, video tiles, the meter.
//!
//! Purpose: every screen draws with these, so a control looks and behaves the same
//! everywhere. Each control is painted by hand for the rounded, quiet look, and reports a
//! label to screen readers (AccessKit) and as a tooltip, because many show only an icon.
//!
//! Invariants:
//! - Every clickable control has a text label for assistive technology.
//! - Colours come from [`crate::theme`] only.

// shortcut: the redesign (UI-01) leaves these old controls without users one screen at a time.
// The clean-up at the end of its stack removes them, and this line with them.
#![allow(dead_code)]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, WidgetInfo, pos2, vec2,
};

mod tile;

pub use tile::{CARD_RADIUS, Tile, card_marks, tile, tile_card};

use crate::icons::Icon;
use crate::theme::{self, ACCENT, DANGER, MUTED, RADIUS, RAISED, RAISED_HOVER, TEXT};

/// Collect control help in draw order, preferring pointer hover over keyboard focus.
#[derive(Default)]
pub struct HelpState<T> {
    hovered: Option<T>,
    focused: Option<T>,
}

impl<T: Copy + Default> HelpState<T> {
    pub fn track(&mut self, response: &Response, topic: T) {
        if response.contains_pointer() {
            self.hovered = Some(topic);
        }
        if response.has_focus() {
            self.focused = Some(topic);
        }
    }

    pub fn active(&self) -> T {
        self.hovered.or(self.focused).unwrap_or_default()
    }
}

/// How a call-bar button looks.
#[derive(Clone, Copy, Default)]
pub struct ControlState {
    /// The thing it controls is off (muted, camera off): slashed icon.
    pub off: bool,
    /// Its panel is open or its mode is on: accent underline.
    pub selected: bool,
    /// A count to show in a badge, such as people waiting.
    pub badge: usize,
    /// The left half of a split button: square right corners and no gap after it, so the
    /// menu arrow drawn next joins on.
    pub split: bool,
}

/// The corners of a call-bar button, square on the right when it is split.
pub fn control_corners(split: bool) -> CornerRadius {
    if split {
        CornerRadius {
            nw: RADIUS,
            sw: RADIUS,
            ne: 0,
            se: 0,
        }
    } else {
        CornerRadius::same(RADIUS)
    }
}

/// A square call-bar button: icon above a short label.
pub fn control(ui: &mut Ui, icon: Icon, label: &str, hint: &str, state: ControlState) -> Response {
    // egui adds the item gap after a widget, so a split button drops it: the arrow drawn
    // next joins on.
    let gap = ui.spacing().item_spacing.x;
    if state.split {
        ui.spacing_mut().item_spacing.x = 0.0;
    }
    let (rect, response) = ui.allocate_exact_size(vec2(68.0, 58.0), Sense::click());
    ui.spacing_mut().item_spacing.x = gap;
    let response = response.on_hover_text(hint);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, state.selected, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.hovered() {
            RAISED_HOVER
        } else {
            RAISED
        };
        let corners = control_corners(state.split);
        painter.rect_filled(rect, corners, fill);
        if response.has_focus() {
            painter.rect_stroke(rect, corners, Stroke::new(2.0, theme::LINK), StrokeKind::Inside);
        }
        let colour = if state.off { theme::DANGER_TEXT } else { TEXT };
        let center = pos2(rect.center().x, rect.top() + 22.0);
        if state.off {
            icon.paint_off(painter, center, 20.0, colour, fill);
        } else {
            icon.paint(painter, center, 20.0, colour);
        }
        painter.text(
            pos2(rect.center().x, rect.bottom() - 13.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            if state.off { colour } else { MUTED },
        );
        if state.selected {
            let bar =
                Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 2.0), vec2(22.0, 3.0));
            painter.rect_filled(bar, CornerRadius::same(2), theme::LINK);
        }
        if state.badge > 0 {
            badge(
                painter,
                pos2(rect.right() - 14.0, rect.top() + 10.0),
                state.badge,
            );
        }
    }
    response
}

/// A small red count, as on the People button when someone waits.
pub fn badge(painter: &egui::Painter, center: egui::Pos2, count: usize) {
    let text = if count > 9 {
        String::from("9+")
    } else {
        count.to_string()
    };
    painter.circle_filled(center, 8.5, DANGER);
    painter.text(
        center,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(10.5),
        Color32::WHITE,
    );
}

/// What a pill button looks like.
#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Danger,
    Quiet,
}

/// A rounded button with an optional icon, `width` wide (or fitted to its text for 0).
pub fn pill(ui: &mut Ui, icon: Option<Icon>, label: &str, tone: Tone, width: f32) -> Response {
    pill_sized(ui, icon, label, tone, width, 40.0)
}

/// A [`pill`] `height` tall, to sit level with taller buttons such as the call bar's. On
/// Android the phone's own action button is drawn at its usual height instead.
pub fn pill_sized(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    tone: Tone,
    width: f32,
    height: f32,
) -> Response {
    if cfg!(target_os = "android") {
        let width = if width > 0.0 {
            width
        } else {
            ui.painter()
                .layout_no_wrap(
                    label.to_owned(),
                    crate::mobile::widgets::font(ui, 14.0, true),
                    TEXT,
                )
                .size()
                .x
                + if icon.is_some() { 60.0 } else { 32.0 }
        };
        return crate::mobile::widgets::action(ui, icon, label, tone, width);
    }
    let font = theme::bold(14.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), TEXT)
        .size()
        .x;
    let icon_w = if icon.is_some() { 26.0 } else { 0.0 };
    let w = width.max(text_w + icon_w + 32.0);
    let (rect, response) = ui.allocate_exact_size(vec2(w, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (fill, fg) = if !ui.is_enabled() {
            (RAISED, MUTED)
        } else {
            match tone {
                Tone::Primary => (
                    if hovered { theme::ACCENT_HOVER } else { ACCENT },
                    Color32::WHITE,
                ),
                Tone::Danger => (
                    if hovered { theme::DANGER_HOVER } else { DANGER },
                    Color32::WHITE,
                ),
                Tone::Quiet => (if hovered { RAISED_HOVER } else { RAISED }, TEXT),
            }
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(RADIUS), fill);
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                RADIUS + 2,
                Stroke::new(2.0, TEXT),
                StrokeKind::Outside,
            );
        }
        let content_w = text_w + icon_w;
        let left = rect.center().x - content_w / 2.0;
        if let Some(icon) = icon {
            icon.paint(painter, pos2(left + 9.0, rect.center().y), 16.0, fg);
        }
        painter.text(
            pos2(left + icon_w, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    response
}

/// A settings row with a labelled switch. The whole row is clickable and keyboard focusable.
pub fn toggle_row(ui: &mut Ui, value: &mut bool, label: &str, detail: &str) -> Response {
    let compact = detail.is_empty();
    let width = ui.available_width();
    let foreground = if ui.is_enabled() { TEXT } else { MUTED };
    // Reserve the switch's space on both sides so the text stays on the card's centre line.
    let text_width = (width - if compact { 96.0 } else { 144.0 }).max(1.0);
    let mut title_job =
        egui::text::LayoutJob::simple(label.to_owned(), theme::bold(14.0), foreground, text_width);
    title_job.halign = egui::Align::Center;
    let title = ui.painter().layout_job(title_job);
    let mut detail_job = egui::text::LayoutJob::simple(
        detail.to_owned(),
        FontId::proportional(13.0),
        MUTED,
        text_width,
    );
    detail_job.halign = egui::Align::Center;
    let detail = ui.painter().layout_job(detail_job);
    let height = if compact {
        (title.size().y + 12.0).max(48.0)
    } else {
        (title.size().y + detail.size().y + 6.0).max(48.0) + 16.0
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *value, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let top = if compact {
            rect.center().y - title.size().y / 2.0
        } else {
            rect.top() + 8.0
        };
        let detail_y = top + title.size().y + 6.0;
        // Center-aligned egui galleys already extend equally either side of x=0
        // (Galley::rect.center().x == 0). Paint at the row centre; subtracting
        // half the wrap width would shift the label and detail to the left.
        painter.galley(pos2(rect.center().x, top), title, foreground);
        if !compact {
            painter.galley(pos2(rect.center().x, detail_y), detail, MUTED);
        }
        let track =
            Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(44.0, 24.0));
        let fill = match (*value, response.hovered()) {
            (true, true) => theme::ACCENT_HOVER,
            (true, false) => ACCENT,
            (false, true) => RAISED_HOVER,
            (false, false) => RAISED,
        };
        painter.rect_filled(track, 12, if ui.is_enabled() { fill } else { theme::LINE });
        if !*value {
            painter.rect_stroke(track, 12, Stroke::new(1.0, MUTED), StrokeKind::Inside);
        }
        let thumb_x = if *value {
            track.right() - 12.0
        } else {
            track.left() + 12.0
        };
        painter.circle_filled(pos2(thumb_x, track.center().y), 8.0, foreground);
        if response.has_focus() {
            painter.rect_stroke(
                track.expand(3.0),
                15,
                Stroke::new(2.0, TEXT),
                StrokeKind::Outside,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small icon-only button with a tooltip and an accessible label.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    if cfg!(target_os = "android") {
        return crate::mobile::widgets::icon(ui, icon, label, false);
    }
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let response = response.on_hover_text(label);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() || response.has_focus() {
            painter.rect_filled(rect, CornerRadius::same(6), RAISED_HOVER);
        }
        icon.paint(painter, rect.center(), 15.0, TEXT);
    }
    response
}

/// A small chevron centred on `center`, pointing up or down.
pub fn chevron(painter: &egui::Painter, center: egui::Pos2, up: bool, colour: Color32) {
    let tip = if up { -2.0 } else { 2.0 };
    let tip_at = pos2(center.x, center.y + tip);
    let stroke = Stroke::new(1.6, colour);
    painter.line_segment([pos2(center.x - 4.0, center.y - tip), tip_at], stroke);
    painter.line_segment([tip_at, pos2(center.x + 4.0, center.y - tip)], stroke);
}

/// A round avatar with initials, coloured from the name.
pub fn avatar(painter: &egui::Painter, center: egui::Pos2, radius: f32, name: &str) {
    painter.circle_filled(center, radius, theme::avatar_colour(name));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        theme::initials(name),
        theme::bold(radius * 0.8),
        Color32::WHITE,
    );
}

/// A row of segments lighting up with the microphone level, 0 to 1.
pub fn level_meter(ui: &mut Ui, level: f32, width: f32) -> Response {
    named_level_meter(ui, level, width, "Microphone level")
}

/// [`level_meter`] for another sound, named `name` for screen readers.
pub fn named_level_meter(ui: &mut Ui, level: f32, width: f32, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, name));
    let segments = 16;
    let gap = 3.0;
    let w = (rect.width() - gap * (segments - 1) as f32) / segments as f32;
    let lit = (level.clamp(0.0, 1.0) * segments as f32).round() as usize;
    for i in 0..segments {
        let x = rect.left() + i as f32 * (w + gap);
        let seg = Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()));
        let colour = if i < lit {
            theme::SPEAKING
        } else {
            theme::LINE
        };
        ui.painter().rect_filled(seg, CornerRadius::same(2), colour);
    }
    response
}

/// A rounded card on the page, for home and pre-join content.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, theme::LINE))
        .inner_margin(egui::Margin::same(20))
}

/// A device error, in short, under its picker.
pub fn device_error(ui: &mut Ui, error: Option<String>) {
    if let Some(error) = error {
        ui.label(
            egui::RichText::new(error)
                .small()
                .color(theme::DANGER_TEXT),
        );
    }
}

#[cfg(all(test, windows))]
mod tests;

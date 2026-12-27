//! What `parts/` does not have: video tiles, the microphone meter and the small chevron.
//!
//! Purpose: each is painted by hand for the rounded, quiet look, and reports a label to
//! screen readers (AccessKit), because it shows no words.
//!
//! Invariants:
//! - Everything with a meaning has a text label for assistive technology.
//! - Colours come from [`crate::theme`] only.

use eframe::egui::{
    self, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};

mod tile;

pub use tile::{CARD_RADIUS, Tile, card_marks, tile_card};

use crate::theme::{self};

/// A small chevron centred on `center`, pointing up or down.
pub fn chevron(painter: &egui::Painter, center: egui::Pos2, up: bool, colour: Color32) {
    let tip = if up { -2.0 } else { 2.0 };
    let tip_at = pos2(center.x, center.y + tip);
    let stroke = Stroke::new(1.6, colour);
    painter.line_segment([pos2(center.x - 4.0, center.y - tip), tip_at], stroke);
    painter.line_segment([tip_at, pos2(center.x + 4.0, center.y - tip)], stroke);
}

/// A row of segments lighting up with the microphone level, 0 to 1.
pub fn level_meter(ui: &mut Ui, level: f32, width: f32) -> Response {
    named_level_meter(ui, level, width, crate::i18n::tr("Microphone level"))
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

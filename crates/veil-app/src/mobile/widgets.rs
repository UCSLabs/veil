//! Phone controls. Touch targets stay 48 points while labels use the shared type scale.

use crate::{icons::Icon, theme};
use eframe::egui::{
    self, Color32, FontFamily, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind,
    WidgetInfo, pos2, vec2,
};

pub const TARGET: f32 = 48.0;
pub const LINK: Color32 = theme::LINK;

pub fn font(ui: &egui::Ui, size: f32, bold: bool) -> FontId {
    let scale = egui::TextStyle::Body.resolve(ui.style()).size / theme::Type::Body.size();
    FontId::new(
        size * scale,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}

/// A quiet text button for a secondary choice. It keeps a 48 point touch height.
pub fn link(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui, 16.0, false),
        LINK,
    );
    let icon_space = if icon.is_some() { 26.0 } else { 0.0 };
    let width = (galley.size().x + icon_space + 24.0).min(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(vec2(width, TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let ink = if ui.is_enabled() {
        LINK
    } else {
        theme::MUTED
    };
    if response.hovered() {
        ui.painter().rect_filled(rect, 24, theme::RAISED);
    }
    focus(ui, &response, rect, 24);
    let left = rect.left() + 12.0;
    if let Some(icon) = icon {
        icon.paint(ui.painter(), pos2(left + 9.0, rect.center().y), 18.0, ink);
    }
    ui.painter().galley_with_override_text_color(
        pos2(left + icon_space, rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
    response
}

fn focus(ui: &egui::Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            radius,
            Stroke::new(2.0, theme::TEXT),
            StrokeKind::Outside,
        );
    }
}

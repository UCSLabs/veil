//! A person's round picture: initials on a colour that stays theirs.

use eframe::egui::{Pos2, Response, Role, Sense, Ui, WidgetInfo, vec2};

use crate::theme::{self, ON_FILL};

/// An avatar `diameter` wide. The colour comes from `id`, so two people with one name differ;
/// pass the name's bytes where there is no ID yet.
pub fn avatar(ui: &mut Ui, diameter: f32, name: &str, id: &[u8]) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
    paint_avatar(ui, rect.center(), diameter, name, id);
    response
}

/// The same picture at a place already set aside, for tiles and painted rows.
pub fn paint_avatar(ui: &Ui, centre: Pos2, diameter: f32, name: &str, id: &[u8]) {
    let painter = ui.painter();
    painter.circle_filled(centre, diameter / 2.0, theme::person_colour(id));
    crate::i18n::paint_visual_text(
        painter,
        centre,
        eframe::egui::Align2::CENTER_CENTER,
        &theme::initials(name),
        theme::bold(diameter * 0.36),
        ON_FILL,
    );
}

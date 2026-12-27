//! Every word the parts draw goes through here: the font for a role, measuring, painting and
//! the plain labels.
//!
//! Purpose: one seam. Text scale, translation and right-to-left shaping are added here once
//! rather than in each part.
//!
//! Invariant: a size is always `Type` times the person's own text scale.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, FontId, Galley, Rect, Response, RichText, Role, Sense, TextStyle, Ui,
    WidgetInfo, pos2,
};

use super::layout::{Lane, rtl};
use crate::theme::{self, MUTED, S1, TEXT, Type};

/// The font for `role` at the person's text scale.
pub fn font(ui: &Ui, role: Type) -> FontId {
    let scale = TextStyle::Body.resolve(ui.style()).size / Type::Body.size();
    let size = role.size() * scale;
    if role.semibold() {
        theme::bold(size)
    } else {
        FontId::proportional(size)
    }
}

/// `text` laid out to wrap at `width`.
pub fn wrapped(ui: &Ui, text: &str, role: Type, width: f32) -> Arc<Galley> {
    ui.painter().layout(
        text.to_owned(),
        font(ui, role),
        Color32::PLACEHOLDER,
        width.max(1.0),
    )
}

/// `text` on one line, cut with "…" at `width`.
pub fn line(ui: &Ui, text: &str, role: Type, width: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        font(ui, role),
        Color32::PLACEHOLDER,
        width.max(1.0),
    );
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// Where text sits in the space it is given, in reading order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Start,
    Middle,
    End,
}

/// Paints `galley` in `rect`, centred on its middle line.
pub fn paint(ui: &Ui, rect: Rect, galley: Arc<Galley>, place: Place, colour: Color32) {
    let size = galley.size();
    let left = match (place, rtl(ui)) {
        (Place::Middle, _) => rect.center().x - size.x / 2.0,
        (Place::Start, false) | (Place::End, true) => rect.left(),
        (Place::Start, true) | (Place::End, false) => rect.right() - size.x,
    };
    ui.painter().galley_with_override_text_color(
        pos2(left, rect.center().y - size.y / 2.0),
        galley,
        colour,
    );
}

/// Plain words in `TEXT`.
pub fn label(ui: &mut Ui, text: &str, role: Type) -> Response {
    coloured(ui, text, role, TEXT)
}

/// A quieter supporting line.
pub fn muted(ui: &mut Ui, text: &str, role: Type) -> Response {
    coloured(ui, text, role, MUTED)
}

/// Words in a token colour that has a meaning, such as `WARN` for someone waiting.
pub fn coloured(ui: &mut Ui, text: &str, role: Type, colour: Color32) -> Response {
    ui.label(RichText::new(text).font(font(ui, role)).color(colour))
}

/// A title, announced as a heading.
pub fn heading(ui: &mut Ui, text: &str, role: Type) -> Response {
    let response = label(ui, text, role);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    drop_value(ui, &response);
    response
}

/// A label keeps its words as a value; as a heading they are its name, and must not be read
/// twice.
fn drop_value(ui: &Ui, response: &Response) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.clear_value());
}

/// Words centred in the width of a column, which keeps its own reading direction.
pub fn centred(ui: &mut Ui, text: &str, role: Type, colour: Color32) -> Response {
    let width = ui.available_width();
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        font(ui, role),
        Color32::PLACEHOLDER,
        width.max(1.0),
    );
    job.halign = Align::Center;
    let galley = ui.painter().layout_job(job);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, galley.size().y), Sense::hover());
    // Centred lines already sit either side of the galley's own zero.
    ui.painter()
        .galley_with_override_text_color(pos2(rect.center().x, rect.top()), galley, colour);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    response
}

/// A start screen's title: centred, and announced as a heading.
pub fn centred_heading(ui: &mut Ui, text: &str, role: Type) -> Response {
    let response = centred(ui, text, role, TEXT);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    drop_value(ui, &response);
    response
}

/// A small heading above a group. Drawn in capitals; screen readers get it as written.
pub fn section(ui: &mut Ui, text: &str) -> Response {
    let width = ui.available_width();
    let galley = line(ui, &text.to_uppercase(), Type::Section, width - 2.0 * S1);
    let size = egui::vec2(width, galley.size().y + theme::S2);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let inside = Lane::new(ui, rect, S1).rest();
    paint(ui, inside, galley, Place::Start, MUTED);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    response
}

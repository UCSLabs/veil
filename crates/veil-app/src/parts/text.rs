//! Every word the parts draw goes through here: the font for a role, measuring, painting and
//! the plain labels.
//!
//! Purpose: one seam. Text scale, translation ([`words`]) and right-to-left order are added
//! here once rather than in each part or by its callers.
//!
//! Invariants:
//! - A size is always `Type` times the person's own text scale.
//! - A part translates what it is given where it comes in, so the painted, the spoken and the
//!   tooltip words agree. [`line`], [`wrapped`] and [`paint`] only order and draw.
//! - A name someone chose is never translated: [`name`], `Row::named` and `person`.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, FontId, Galley, Rect, Response, Role, Sense, TextStyle, Ui, WidgetInfo,
    pos2, text::LayoutJob,
};

use super::layout::{Lane, rtl};
use crate::i18n::{self, bidi};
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

/// `text` in the language in use, or as it is when there is no translation. The parts call
/// this on every word they are given, once, where it comes in.
pub(super) fn words(text: &str) -> &str {
    let shown = crate::i18n::tr(text);
    #[cfg(test)]
    super::missed::note(text, shown);
    shown
}

/// Words laid out in reading order, ready for [`paint`].
#[derive(Clone)]
pub struct Laid {
    galley: Arc<Galley>,
    /// Some of the text did not fit and was cut with "…".
    pub elided: bool,
}

impl Laid {
    pub fn size(&self) -> egui::Vec2 {
        self.galley.size()
    }
}

/// How `text` breaks into lines `width` wide. Hebrew is broken in its spoken order and only
/// then turned round for the screen (`i18n`).
fn job(ui: &Ui, text: &str, role: Type, width: f32) -> LayoutJob {
    let font = font(ui, role);
    let width = width.max(1.0);
    if !(rtl() && bidi::contains_rtl(text)) {
        return LayoutJob::simple(text.to_owned(), font, Color32::PLACEHOLDER, width);
    }
    let lines = i18n::wrapped_logical_lines(ui, text, &font, width);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let format = egui::TextFormat::simple(font, Color32::PLACEHOLDER);
    let mut job = i18n::visual_layout_job(&lines, format);
    if lines.len() > 1 {
        job.halign = Align::Max;
    }
    job
}

/// `text` laid out to wrap at `width`.
pub fn wrapped(ui: &Ui, text: &str, role: Type, width: f32) -> Laid {
    let galley = ui.painter().layout_job(job(ui, text, role, width));
    Laid {
        galley,
        elided: false,
    }
}

/// `text` on one line, cut with "…" at `width`.
pub fn line(ui: &Ui, text: &str, role: Type, width: f32) -> Laid {
    let (font, width) = (font(ui, role), width.max(1.0));
    let cut = i18n::truncated_galley(ui.painter(), text, font, Color32::PLACEHOLDER, width);
    Laid {
        galley: cut.galley,
        elided: cut.elided,
    }
}

/// Where text sits in the space it is given, in reading order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Start,
    Middle,
    End,
}

/// Paints `laid` in `rect`, centred on its middle line.
pub fn paint(ui: &Ui, rect: Rect, laid: Laid, place: Place, colour: Color32) {
    let size = laid.size();
    let left = match (place, rtl()) {
        (Place::Middle, _) => rect.center().x - size.x / 2.0,
        (Place::Start, false) | (Place::End, true) => rect.left(),
        (Place::Start, true) | (Place::End, false) => rect.right() - size.x,
    };
    ui.painter().galley_with_override_text_color(
        // Lines set to the right hang left of the galley's own zero.
        pos2(left, rect.center().y - size.y / 2.0) - laid.galley.rect.min.to_vec2(),
        laid.galley,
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
    show(ui, words(text), role, colour)
}

/// A name or a title that someone chose, or a code. It is shown as it is, in any language.
pub fn name(ui: &mut Ui, name: &str, role: Type) -> Response {
    show(ui, name, role, TEXT)
}

fn show(ui: &mut Ui, text: &str, role: Type, colour: Color32) -> Response {
    let font = font(ui, role);
    i18n::ui_label(ui, text, |text| text.font(font).color(colour))
}

/// A title, announced as a heading.
pub fn heading(ui: &mut Ui, text: &str, role: Type) -> Response {
    let text = words(text);
    let response = show(ui, text, role, TEXT);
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
    let text = words(text);
    let width = ui.available_width();
    let mut job = job(ui, text, role, width);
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
    let text = words(text);
    let response = centred(ui, text, role, TEXT);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    drop_value(ui, &response);
    response
}

/// A small heading above a group. Drawn in capitals; screen readers get it as written.
pub fn section(ui: &mut Ui, text: &str) -> Response {
    let text = words(text);
    let width = ui.available_width();
    let galley = line(ui, &text.to_uppercase(), Type::Section, width - 2.0 * S1);
    let size = egui::vec2(width, galley.size().y + theme::S2);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let inside = Lane::new(rect, S1).rest();
    paint(ui, inside, galley, Place::Start, MUTED);
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    response
}

//! What a part needs to know about where it is drawn: desktop or phone, which way the text
//! runs, and the ring that shows keyboard focus.
//!
//! Invariants:
//! - [`rtl`] is the only place that reads the direction. It is a fact about the language, kept in
//!   the context like the form, and not the layout of the `ui`: a corner filled from the end of
//!   the line runs the other way, and a part in it must still read the same.
//! - A plainly centred column always reads left to right in egui: containers here set `Align::Min`
//!   or `Align::Max` and centre by hand instead.
//! - The form is a fact about the device, not the width of the window.

use eframe::egui::{
    self, Align, Color32, Layout, Pos2, Rect, Response, Stroke, StrokeKind, Ui, pos2,
};

use crate::theme::{self, S2, S3};

/// Which set of sizes to draw with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Desktop,
    Phone,
}

impl Form {
    /// `desktop` or `phone`, for this form.
    pub fn pick(self, desktop: f32, phone: f32) -> f32 {
        match self {
            Self::Desktop => desktop,
            Self::Phone => phone,
        }
    }

    /// The least height and width of anything that can be pressed (SIZ-01).
    pub fn target(self) -> f32 {
        self.pick(32.0, 44.0)
    }
}

fn form_id() -> egui::Id {
    egui::Id::unique("veil-parts-form")
}

/// The form in use: the phone's on Android, the desktop's elsewhere.
pub fn form(ctx: &egui::Context) -> Form {
    let native = if cfg!(target_os = "android") {
        Form::Phone
    } else {
        Form::Desktop
    };
    ctx.data(|data| data.get_temp(form_id())).unwrap_or(native)
}

/// Draws with `form` instead of the device's own, to test a phone screen on a desktop.
#[cfg(test)]
pub fn set_form(ctx: &egui::Context, form: Form) {
    ctx.data_mut(|data| data.insert_temp(form_id(), form));
}

fn covered_id() -> egui::Id {
    egui::Id::unique("veil-parts-covered")
}

/// Says how much of each edge of the window the system covers: Android's bars and its keyboard.
/// `app.rs` keeps the page clear of them, and [`clear_rect`] does it for what is over the page.
#[cfg(any(all(test, windows), target_os = "android"))]
pub fn set_covered(ctx: &egui::Context, covered: egui::epaint::MarginF32) {
    ctx.data_mut(|data| data.insert_temp(covered_id(), covered));
}

/// How much of each edge of the window the system covers. Nothing on the desktop.
pub fn covered(ctx: &egui::Context) -> egui::epaint::MarginF32 {
    ctx.data(|data| data.get_temp(covered_id()))
        .unwrap_or_default()
}

/// The part of the window that nothing covers.
pub fn clear_rect(ctx: &egui::Context) -> Rect {
    ctx.content_rect() - covered(ctx)
}

fn rtl_id() -> egui::Id {
    egui::Id::unique("veil-parts-rtl")
}

/// Whether the screen reads right to left. The same everywhere on it, whatever the layout of
/// this `ui`.
pub fn rtl(ui: &Ui) -> bool {
    ui.data(|data| data.get_temp(rtl_id())).unwrap_or(false)
}

/// Sets the reading direction of every screen. Veil has no right-to-left language yet, so only
/// tests call it.
#[cfg(test)]
pub fn set_rtl(ctx: &egui::Context, rtl: bool) {
    ctx.data_mut(|data| data.insert_temp(rtl_id(), rtl));
}

/// A column whose content starts at the reading edge.
pub fn column(rtl: bool) -> Layout {
    Layout::top_down(if rtl { Align::Max } else { Align::Min })
}

/// A row that runs in the reading direction, centred on its middle line.
pub fn across(rtl: bool) -> Layout {
    if rtl {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    }
}

/// Runs `add` in a row across the full width, `height` tall, in the reading direction.
pub fn bar<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let layout = across(rtl(ui));
    let size = egui::vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_size(size);
        ui.spacing_mut().item_spacing.x = S2;
        add(ui)
    })
    .inner
}

/// Space inside a painted row, handed out from its two ends. `start` is the left end when
/// reading left to right and the right end otherwise, so a row painted with it mirrors itself.
pub struct Lane {
    rest: Rect,
    rtl: bool,
}

impl Lane {
    pub fn new(ui: &Ui, rect: Rect, pad: f32) -> Self {
        Self {
            rest: rect.shrink2(egui::vec2(pad.min(rect.width() / 2.0), 0.0)),
            rtl: rtl(ui),
        }
    }

    /// Takes `width` from the start.
    pub fn start(&mut self, width: f32) -> Rect {
        self.take(width, !self.rtl)
    }

    /// Takes `width` from the end.
    pub fn end(&mut self, width: f32) -> Rect {
        self.take(width, self.rtl)
    }

    fn take(&mut self, width: f32, left: bool) -> Rect {
        let width = width.clamp(0.0, self.rest.width());
        let mut taken = self.rest;
        if left {
            taken.max.x = taken.min.x + width;
            self.rest.min.x = taken.max.x;
        } else {
            taken.min.x = taken.max.x - width;
            self.rest.max.x = taken.min.x;
        }
        taken
    }

    /// What is left in the middle.
    pub fn rest(&self) -> Rect {
        self.rest
    }
}

/// The ring round whatever has the keyboard, 2 points outside `rect` (FOC-01).
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            radius.saturating_add(2),
            Stroke::new(2.0, theme::LINK),
            StrokeKind::Outside,
        );
    }
}

/// The same ring inside `rect`, for rows that touch the edge of their menu or group.
pub fn focus_ring_inside(ui: &Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, theme::LINK),
            StrokeKind::Inside,
        );
    }
}

/// The edge round the chosen one of several. Its fill alone is under 3:1 against what is around
/// it (A11Y-03), and that is what the edge is measured against: on an `ACCENT` fill it is the
/// outline of the whole shape, not a mark on the fill. Paint it before the focus ring, which
/// goes over it.
pub fn chosen_edge(painter: &egui::Painter, rect: Rect, radius: u8) {
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.5, theme::LINK),
        StrokeKind::Inside,
    );
}

/// The fill for what the pointer is doing: resting, hovering or pressing.
pub fn fill_for(response: &Response, rest: Color32, hovered: Color32, pressed: Color32) -> Color32 {
    if response.is_pointer_button_down_on() {
        pressed
    } else if response.hovered() {
        hovered
    } else {
        rest
    }
}

/// A tick, for the chosen row.
pub fn paint_tick(painter: &egui::Painter, centre: Pos2, colour: Color32) {
    let stroke = Stroke::new(2.0, colour);
    let at = |x: f32, y: f32| centre + egui::vec2(x, y);
    painter.line_segment([at(-5.0, 0.0), at(-1.5, 3.5)], stroke);
    painter.line_segment([at(-1.5, 3.5), at(5.0, -4.0)], stroke);
}

/// A small arrow head. `back` points to the start of the line, otherwise to its end.
pub fn paint_chevron(ui: &Ui, centre: Pos2, back: bool, colour: Color32) {
    let tip = if back == rtl(ui) { 2.5 } else { -2.5 };
    let stroke = Stroke::new(1.6, colour);
    let point = pos2(centre.x + tip, centre.y);
    for y in [-4.5, 4.5] {
        ui.painter()
            .line_segment([pos2(centre.x - tip, centre.y + y), point], stroke);
    }
}

/// The two halves of a row with `S3` between them, as (start, end).
pub fn halves(ui: &Ui, row: Rect) -> (Rect, Rect) {
    let each = ((row.width() - S3) / 2.0).max(0.0);
    let mut lane = Lane::new(ui, row, 0.0);
    (lane.start(each), lane.end(each))
}

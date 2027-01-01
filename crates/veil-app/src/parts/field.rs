//! A one-line input, with an optional button at its end and an error line under it.
//!
//! Invariants:
//! - The name is always spoken, because the hint inside the field goes away when you type.
//! - The error is words, not only a red edge.
//! - Enter does the same as the button at the end, and neither works while it is disabled.

use eframe::egui::{
    self, Frame, Key, Rect, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2,
};

use super::button::{Button, Size};
use super::layout::{Lane, column, form, rtl};
use super::{notice, text};
use crate::theme::{self, MUTED, R_SM, RAISED, S1, S2, S3, TEXT, Type};

pub struct Field<'a> {
    value: &'a mut String,
    name: &'a str,
    hint: &'a str,
    error: Option<&'a str>,
    submit: Option<(&'a str, bool)>,
    submit_hint: &'a str,
    secret: bool,
    limit: usize,
}

/// What happened to a [`Field`].
pub struct Entered {
    /// The input itself, for focus and changes.
    pub response: Response,
    /// Enter was pressed or the button at the end was, while it was enabled.
    pub submitted: bool,
}

impl<'a> Field<'a> {
    /// An input for `value`, called `name` by screen readers.
    pub fn new(value: &'a mut String, name: &'a str) -> Self {
        Self {
            value,
            name,
            hint: "",
            error: None,
            submit: None,
            submit_hint: "",
            secret: false,
            limit: usize::MAX,
        }
    }

    /// Muted words inside the empty field.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// What is wrong with the value, if anything.
    pub fn error(mut self, error: Option<&'a str>) -> Self {
        self.error = error;
        self
    }

    /// A button at the end of the field, such as "Join".
    pub fn submit(mut self, label: &'a str, enabled: bool) -> Self {
        self.submit = Some((label, enabled));
        self
    }

    /// The tooltip of the button at the end.
    pub fn submit_hint(mut self, hint: &'a str) -> Self {
        self.submit_hint = hint;
        self
    }

    /// Draws dots in place of the text.
    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    /// The most characters it takes.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Entered {
        let layout = column(rtl(ui));
        ui.with_layout(layout, |ui| {
            ui.spacing_mut().item_spacing.y = S1 + 2.0;
            let entered = self.input(ui);
            if let Some(error) = self.error {
                notice::error(ui, error);
            }
            entered
        })
        .inner
    }

    fn input(&mut self, ui: &mut Ui) -> Entered {
        let font = text::font(ui, Type::Body);
        let line = text::line(ui, "Ag", Type::Body, f32::INFINITY).size().y;
        let height = form(ui.ctx()).pick(44.0, 52.0).max(line + 2.0 * S3);
        // Pressing the box around the words is pressing the field. The box comes before the
        // input, so the input is on top and keeps its own clicks: a double-click selects a word.
        let (rect, around) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::CLICK);
        ui.painter().rect_filled(rect, R_SM, RAISED);
        let mut lane = Lane::new(ui, rect, S1);
        let button = self.submit.map(|(label, enabled)| {
            let words = text::line(ui, label, Type::Button, rect.width() / 2.0);
            let place = lane.end(words.size().x + 2.0 * theme::S4);
            lane.end(S2);
            (label, enabled, place)
        });
        lane.start(S3 - S1);
        if button.is_none() {
            lane.end(S3 - S1);
        }
        let room = lane.rest();
        let place = Rect::from_center_size(room.center(), vec2(room.width(), line));
        let align = if rtl(ui) {
            egui::Align2::RIGHT_CENTER
        } else {
            egui::Align2::LEFT_CENTER
        };
        let edit = TextEdit::singleline(self.value)
            .id_salt(("field", self.name))
            .font(font)
            .text_color(TEXT)
            .hint_text(
                egui::RichText::new(self.hint)
                    .font(text::font(ui, Type::Body))
                    .color(MUTED),
            )
            .password(self.secret)
            .char_limit(self.limit)
            .align(align)
            .frame(Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(room.width());
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
        // An input is otherwise at least as tall as a control, and would sit too low.
        inside.spacing_mut().interact_size.y = 0.0;
        let response = inside.add_sized(place.size(), edit);
        let name = match self.error {
            Some(error) => format!("{}, {error}", self.name),
            None => self.name.to_owned(),
        };
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
        if around.clicked() {
            response.request_focus();
        }
        let edge = match (response.has_focus(), self.error.is_some()) {
            (true, _) => Some((2.0, theme::LINK)),
            (false, true) => Some((1.0, theme::DANGER_TEXT)),
            (false, false) => None,
        };
        if let Some((width, colour)) = edge {
            let stroke = Stroke::new(width, colour);
            ui.painter()
                .rect_stroke(rect, R_SM, stroke, StrokeKind::Inside);
        }
        let enter = ui.is_enabled()
            && response.lost_focus()
            && ui.input(|input| input.key_pressed(Key::Enter));
        let mut submitted = enter && button.is_none();
        if let Some((label, enabled, place)) = button {
            let place = place.shrink2(vec2(0.0, S1));
            let button = Button::secondary(label)
                .size(Size::Compact)
                .hint(self.submit_hint)
                .enabled(enabled);
            let pressed = button
                .show_in(ui, place, response.id.with("submit"))
                .clicked();
            submitted = enabled && (enter || pressed);
        }
        Entered {
            response,
            submitted,
        }
    }
}

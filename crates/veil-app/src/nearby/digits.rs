//! The six boxes for the code on the host's screen.
//!
//! One ordinary text input lies over the painted boxes and draws nothing itself, so typing,
//! pasting "123 456", the phone's keyboard and screen readers all work as in any input.
//!
//! Invariants:
//! - The value holds digits only, six at most.
//! - Typing always goes on at the end: the marked box is where the next digit lands.
//! - A whole code that arrives at once, as from a paste, takes the place of what was there.
//! - The boxes run left to right in a mirrored layout too, as numbers do. This is the one
//!   place here that does not follow the reading direction.

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    Color32, Frame, Key, Margin, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2,
    vec2,
};

use crate::parts::layout::form;
use crate::parts::text::{self, Place};
use crate::theme::{self, R_SM, RAISED, S2, S3, S5, TEXT, Type};

const DIGITS: usize = 6;
const WIDTH: f32 = 48.0;
/// The most characters taken from a paste, before all but the digits are dropped.
const PASTE: usize = 32;

/// Draws the boxes for `typed` and takes the keyboard while `focus` is true. True when Enter was
/// pressed with every box filled.
pub(super) fn show(ui: &mut Ui, typed: &mut String, focus: &mut bool) -> bool {
    let before = typed.chars().filter(char::is_ascii_digit).count();
    let digit = text::line(ui, "0", Type::Panel, f32::INFINITY).size();
    let height = form(ui.ctx()).pick(56.0, 60.0).max(digit.y + 2.0 * S3);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let boxes = places(row);
    let whole = boxes[0].union(boxes[DIGITS - 1]);

    let mut inside = ui.new_child(UiBuilder::new().max_rect(whole));
    inside.spacing_mut().interact_size.y = 0.0;
    // The boxes show the digits and the place, so the input's own are not drawn.
    inside.visuals_mut().text_cursor.stroke = Stroke::NONE;
    inside.visuals_mut().selection.bg_fill = Color32::TRANSPARENT;
    let edit = TextEdit::singleline(typed)
        .id_salt("nearby-digits")
        .font(text::font(ui, Type::Body))
        .text_color(Color32::TRANSPARENT)
        .char_limit(PASTE)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(whole.width());
    let response = inside.add_sized(whole.size(), edit);
    typed.retain(|c| c.is_ascii_digit());
    if typed.len().saturating_sub(before) >= DIGITS {
        typed.drain(..before);
    }
    typed.truncate(DIGITS);
    if let Some(mut state) = TextEdit::load_state(ui.ctx(), response.id) {
        let end = CCursorRange::one(CCursor::new(typed.len()));
        state.cursor.set_char_range(Some(end));
        state.store(ui.ctx(), response.id);
    }
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label("Nearby code");
    });
    let around = ui.interact(whole, response.id.with("around"), Sense::CLICK);
    if around.clicked() {
        response.request_focus();
    }
    let hint = "The nearby code on the host's screen. Without it the host sends nothing.";
    around.on_hover_text(hint);

    let enter = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let full = typed.len() == DIGITS;
    // Enter leaves an input. With digits still missing, stay in it.
    if response.has_focus() {
        *focus = false;
    } else if *focus || (enter && !full) {
        response.request_focus();
    }
    let next = response.has_focus().then_some(typed.len().min(DIGITS - 1));
    paint(ui, &boxes, typed, next);
    enter && full
}

/// Two groups of three boxes in the middle of `row`, narrower when it is.
fn places(row: Rect) -> [Rect; DIGITS] {
    let gaps = 4.0 * S2 + S5;
    let each = ((row.width() - gaps) / DIGITS as f32).clamp(1.0, WIDTH);
    let mut x = row.center().x - (each * DIGITS as f32 + gaps) / 2.0;
    std::array::from_fn(|index| {
        let place = Rect::from_min_size(pos2(x, row.top()), vec2(each, row.height()));
        x += each + if index == 2 { S5 } else { S2 };
        place
    })
}

/// Paints each box with its digit, and the keyboard's ring on the `next` one (FOC-01).
fn paint(ui: &Ui, boxes: &[Rect; DIGITS], typed: &str, next: Option<usize>) {
    let mut digits = typed.chars();
    for (index, place) in boxes.iter().enumerate() {
        ui.painter().rect_filled(*place, R_SM, RAISED);
        if let Some(digit) = digits.next() {
            let digit = text::line(ui, &digit.to_string(), Type::Panel, f32::INFINITY);
            text::paint(ui, *place, digit, Place::Middle, TEXT);
        }
        if next == Some(index) {
            let ring = Stroke::new(2.0, theme::LINK);
            ui.painter()
                .rect_stroke(*place, R_SM, ring, StrokeKind::Inside);
        }
    }
}

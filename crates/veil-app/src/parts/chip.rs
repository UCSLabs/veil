//! Chips and dots: small facts about now, such as the connection in use or a demo call.
//!
//! Invariants:
//! - A chip is the only capsule shape with words in it; buttons never look like one.
//! - A dot never carries a number, and whoever draws one also says it in words.

use eframe::egui::{Pos2, Response, Role, Sense, Ui, UiBuilder, WidgetInfo, vec2};

use super::hint;
use super::layout::{Lane, across, fill_for, focus_ring, form};
use super::text::{self, Place};
use crate::theme::{self, S2, S3, SURFACE, TEXT, Type};

/// What a dot or a chip is telling you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// Something new to read.
    New,
    /// Working as it should.
    Good,
    /// Needs a look: someone waiting, a relay in use, a demo call.
    Warn,
    /// Broken or blocked.
    Bad,
}

impl Meaning {
    pub fn colour(self) -> eframe::egui::Color32 {
        match self {
            Self::New => theme::LINK,
            Self::Good => theme::SPEAKING,
            Self::Warn => theme::WARN,
            Self::Bad => theme::DANGER_TEXT,
        }
    }
}

/// An 8 point dot at `centre`. Say the same thing in the owner's name.
pub fn paint_dot(ui: &Ui, centre: Pos2, meaning: Meaning) {
    ui.painter().circle_filled(centre, 4.0, meaning.colour());
}

/// A dot with a short label that can be pressed, such as Home's connection setup. The hint
/// holds the detail. `mirrored` is the screen's direction: a corner that places its chip from the
/// end of the line runs the other way, and the dot must still come before the words.
pub fn status(
    ui: &mut Ui,
    mirrored: bool,
    label: &str,
    meaning: Meaning,
    hint: &str,
) -> Response {
    let form = form(ui.ctx());
    let room = ui.available_width() - 2.0 * S3 - 8.0 - S2;
    let words = text::line(ui, label, Type::Secondary, room);
    let width = words.size().x + 2.0 * S3 + 8.0 + S2;
    let drawn = 36.0_f32.max(words.size().y + S2);
    let size = vec2(width, form.pick(drawn, drawn.max(44.0)));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let chip = eframe::egui::Rect::from_center_size(rect.center(), vec2(width, drawn));
    let fill = fill_for(&response, SURFACE, theme::RAISED, theme::RAISED_PRESSED);
    let radius = (drawn / 2.0) as u8;
    ui.painter().rect_filled(chip, radius, fill);
    let inside = ui.new_child(UiBuilder::new().max_rect(chip).layout(across(mirrored)));
    let mut lane = Lane::new(&inside, chip, S3);
    paint_dot(&inside, lane.start(8.0).center(), meaning);
    lane.start(S2);
    text::paint(&inside, lane.rest(), words, Place::Start, TEXT);
    focus_ring(ui, &response, chip, radius);
    hint::on(response, hint)
}

/// A small fixed chip that warns, such as "Demo" (VEIL-08). It cannot be pressed.
pub fn warning(ui: &mut Ui, label: &str, hint: &str) -> Response {
    let words = text::line(ui, label, Type::Small, ui.available_width() - 2.0 * S3);
    let size = vec2(
        words.size().x + 2.0 * S3,
        24.0_f32.max(words.size().y + 4.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    let radius = (rect.height() / 2.0) as u8;
    ui.painter().rect_filled(rect, radius, theme::WARN_TINT);
    text::paint(ui, rect, words, Place::Middle, theme::WARN);
    response.on_hover_text(hint)
}

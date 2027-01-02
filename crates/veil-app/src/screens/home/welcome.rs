//! The first run: a name is all Veil needs. Shown once, until you confirm the name with Continue
//! or Enter, or start the demo. On the desktop it starts with the computer's name for you, if it
//! has one, and the name you confirm is saved.
//!
//! Nothing is in the corners, as in the concept ("01 First run"): Settings, the connection setup
//! and a newer Veil come with Home, one press later.

use eframe::egui::{Rect, Sense, Ui, UiBuilder, vec2};

use super::name::{self, Typed};
use crate::parts::button::{Button, Size, centred_link};
use crate::parts::hint;
use crate::parts::layout::{Form, column, form, rtl};
use crate::parts::page::{self, Part};
use crate::parts::text::{self, Place};
use crate::theme::{MUTED, S1, S3, S6, S8, S12, Type};

/// What was done on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Done {
    pub typed: Typed,
    pub go_on: bool,
    pub demo: bool,
}

pub(super) fn draw(ui: &mut Ui, name: &mut String, focus: bool, error: Option<&str>) -> Done {
    let mut done = Done::default();
    page::start(ui, "welcome", page::COLUMN, |ui, part| match part {
        Part::Body => {
            super::logo(ui);
            ui.add_space(S6 - S3);
            text::centred_heading(ui, "Welcome to Veil", Type::Page);
            ui.add_space(S1 - S3);
            promise(ui);
        }
        Part::Actions => {
            let form = form(ui.ctx());
            let keys = |ui: &mut Ui| {
                let words = "No account. This device makes its own keys.";
                text::centred(ui, words, Type::Small, MUTED);
            };
            match form {
                Form::Desktop => ui.add_space(S8 - S3),
                Form::Phone => {
                    keys(ui);
                    ui.add_space(S3);
                }
            }
            caption(ui);
            done.typed = name::input(ui, name, focus, error);
            done.go_on = done.typed.entered;
            ui.add_space(S1);
            let go_on = Button::primary("Continue").size(Size::Screen).wide();
            done.go_on |= go_on.show(ui).clicked();
            // The phone has no way to show that a call is a demo yet, so it does not offer one.
            if form == Form::Desktop {
                keys(ui);
                ui.add_space(S12);
                let demo = centred_link(ui, "Try a demo call");
                let hint = "Try the interface with simulated people. Nothing is sent.";
                done.demo = hint::on(demo, hint).clicked();
            }
        }
    });
    done
}

/// What Veil is, in a line. On the desktop it may be a little wider than the column.
fn promise(ui: &mut Ui) {
    let room = form(ui.ctx()).pick(S12, 0.0);
    let width = ui.available_width();
    let from = ui.cursor().min.y;
    let middle = ui.max_rect().center().x;
    let area = Rect::from_min_size(
        eframe::egui::pos2(middle - width / 2.0 - room, from),
        vec2(width + 2.0 * room, ui.available_height()),
    );
    let mut line = ui.new_child(UiBuilder::new().max_rect(area).layout(column(rtl(ui))));
    let words = "Calls that stay between you and the people in them.";
    text::centred(&mut line, words, Type::Body, MUTED);
    let height = line.min_rect().height();
    ui.allocate_exact_size(vec2(width, height), Sense::hover());
}

/// The name of the input above it. Painted only: the input itself says it to a screen reader.
fn caption(ui: &mut Ui) {
    let width = ui.available_width();
    let words = text::line(ui, "Your name", Type::Small, width);
    let size = vec2(width, words.size().y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    text::paint(ui, rect, words, Place::Start, MUTED);
    ui.add_space(S1 - S3);
}

//! Your name on Home: shown with a pencil beside it, or an input while you change it.
//!
//! Invariant: both are the same height. Pressing a button below ends the editing, and the button
//! must not move between the press and the release.

use eframe::egui::{Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, vec2};

use crate::icons::Icon;
use crate::parts::field::Field;
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{Lane, across, form, rtl};
use crate::parts::text::{self, Place};
use crate::theme::{S1, S3, TEXT, Type};

/// Shows `name`. Returns true when the pencil was pressed.
pub(super) fn shown(ui: &mut Ui, name: &str) -> bool {
    let form = form(ui.ctx());
    let width = ui.available_width();
    // The pencil is beside the name, which stays in the middle of the column.
    let side = form.target() + S1;
    let words = text::line(ui, name.trim(), Type::Screen, width - 2.0 * side);
    let line = text::line(ui, "Ag", Type::Body, f32::INFINITY).size().y;
    let height = form
        .pick(44.0, 52.0)
        .max(line + 2.0 * S3)
        .max(words.size().y);
    let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, name.trim()));
    let size = vec2(words.size().x + 2.0 * side, height);
    let mut lane = Lane::new(ui, Rect::from_center_size(row.center(), size), 0.0);
    let pencil = lane.end(form.target());
    lane.end(S1);
    lane.start(side);
    let cut = words.elided;
    text::paint(ui, lane.rest(), words, Place::Middle, TEXT);
    if cut {
        response.on_hover_text(name.trim());
    }
    let mut end = ui.new_child(UiBuilder::new().max_rect(pencil).layout(across(rtl(ui))));
    IconButton::new(Icon::Edit, "Edit name")
        .hint("Edit name. It is the name other people see in your call.")
        .show(&mut end)
        .clicked()
}

/// What happened to the name's input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Typed {
    pub changed: bool,
    /// Enter was pressed, or the keyboard went elsewhere.
    pub left: bool,
    /// Enter was pressed.
    pub entered: bool,
}

/// The input for `name`, with what is wrong with it under it.
pub(super) fn input(ui: &mut Ui, name: &mut String, focus: bool, error: Option<&str>) -> Typed {
    let entered = Field::new(name, "Your name")
        .hint("How others see you")
        .limit(veil_call::app_msg::MAX_NAME_CHARS)
        .error(error)
        .show(ui);
    if focus {
        entered.response.request_focus();
    }
    Typed {
        changed: entered.response.changed(),
        left: entered.response.lost_focus(),
        entered: entered.submitted,
    }
}

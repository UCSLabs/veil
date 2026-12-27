//! Calendar modal dialogs and their shared controls.

use eframe::egui::{Response, Ui};

use crate::app::VeilApp;
use crate::parts::layout::column;
use crate::parts::menu;
use crate::parts::row::Row;
use crate::{calendar, parts};

use super::words;

mod details;
mod editor;
mod settings;

pub(super) use editor::{Editor, open_editor};

pub(super) fn show(app: &mut VeilApp, ui: &Ui) {
    if app.calendar_view.editor.is_some() {
        editor::show(app, ui);
    } else if app.calendar_view.settings.is_some() {
        settings::show(app, ui);
    } else if app.calendar_view.open.is_some() {
        details::show(app, ui);
    }
}

/// The menu of `anchor`: one of `options`, each with its words already in the language in use.
fn choose<T: Copy + PartialEq>(
    ui: &Ui,
    anchor: &Response,
    name: &str,
    value: &mut T,
    options: impl IntoIterator<Item = (T, String)>,
) {
    menu::menu(ui, anchor, name, menu::WIDTH, |ui| {
        for (option, label) in options {
            if Row::named(&label).tick(ui, *value == option).clicked() {
                *value = option;
                ui.close();
            }
        }
    });
}

/// A row for when a meeting reminds you, with `detail` under it on what it is for.
fn reminder_row(ui: &mut Ui, value: &mut Option<u32>, detail: &str) {
    let row = Row::new("Remind me")
        .detail(detail)
        .value(&words::reminder(*value))
        .hint(
            "Shows in Veil at most 5 minutes before. A calendar file keeps the time chosen in it.",
        )
        .nav(ui);
    let options = [None]
        .into_iter()
        .chain(calendar::REMINDERS.map(Some))
        .map(|option| (option, words::reminder(option)));
    choose(ui, &row, "Remind me", value, options);
}

/// Two columns of one width, `start` at the reading edge.
fn halves<A, B>(
    ui: &mut Ui,
    start: impl FnOnce(&mut Ui) -> A,
    end: impl FnOnce(&mut Ui) -> B,
) -> (A, B) {
    use eframe::egui::{Rect, Sense, UiBuilder, vec2};
    let width = ui.available_width();
    let row = Rect::from_min_size(ui.available_rect_before_wrap().min, vec2(width, 400.0));
    let (first, second) = parts::layout::halves(row);
    let layout = column(parts::layout::rtl());
    let place = |rect| UiBuilder::new().max_rect(rect).layout(layout);
    let mut left = ui.new_child(place(first).id_salt("first-half"));
    let a = start(&mut left);
    let mut right = ui.new_child(place(second).id_salt("second-half"));
    let b = end(&mut right);
    let height = left.min_rect().height().max(right.min_rect().height());
    ui.allocate_exact_size(vec2(width, height), Sense::hover());
    (a, b)
}

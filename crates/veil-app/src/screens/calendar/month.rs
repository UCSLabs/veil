//! A month of days to choose from: beside the grid, and in the date menu of a meeting.
//!
//! Invariants:
//! - The whole cell can be pressed, not only the shape in it.
//! - Today, the chosen day and a day with meetings are also in the day's spoken name or state.

use std::collections::HashSet;

use eframe::egui::{
    Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2,
};
use mailcraft_time::{Date, Weekday};

use super::{calendar_button, words};
use crate::i18n::tr;
use crate::parts::layout::{Lane, fill_for, focus_ring_inside, paint_chevron};
use crate::parts::text::{self, Place};
use crate::theme::{self, ACCENT, LINE, MUTED, ON_FILL, R_SM, S1, S2, TEXT, TILE, Type};

const STEP: f32 = 32.0;
const WEEK_NUMBER_W: f32 = 28.0;

/// What a month shows besides its days.
pub(super) struct Marks<'a> {
    /// The first and last day in view, or the one day chosen.
    pub chosen: Option<(Date, Date)>,
    pub today: Date,
    pub busy: Option<&'a HashSet<Date>>,
    pub week_start: Weekday,
    pub week_numbers: bool,
    /// The height of a week.
    pub row: f32,
}

pub(super) enum Pressed {
    Day(Date),
    /// Months forward, or back when negative.
    Step(i32),
}

/// The middle day gives the ISO week containing most of the row. For Friday, Saturday and
/// Sunday starts, the row's first day belongs to the preceding ISO week.
pub(super) fn week_number(row_start: Date) -> u8 {
    row_start.add_days(3).iso_week()
}

/// How many weeks `month` touches.
pub(super) fn weeks(month: Date, week_start: Weekday) -> i64 {
    let first = month.start_of_month().start_of_week(week_start);
    first.days_until(month.end_of_month()) / 7 + 1
}

/// An arrow in `rect` that moves to the time before or after.
pub(super) fn step(ui: &Ui, rect: Rect, name: &str, back: bool) -> Response {
    let name = tr(name);
    let response = calendar_button(ui, rect, ui.scope_id().with(("calendar-step", name)), name);
    let clear = Color32::TRANSPARENT;
    let fill = fill_for(&response, clear, theme::RAISED_HOVER, theme::RAISED_PRESSED);
    ui.painter().rect_filled(rect, R_SM, fill);
    paint_chevron(ui, rect.center(), back, MUTED);
    focus_ring_inside(ui, &response, rect, R_SM);
    crate::i18n::hover_text(response, name)
}

pub(super) fn show(ui: &mut Ui, month: Date, marks: &Marks<'_>) -> Option<Pressed> {
    let zoom = super::zoom(ui);
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut pressed = None;

    let (head, title) = ui.allocate_exact_size(vec2(width, STEP * zoom), Sense::hover());
    let mut lane = Lane::new(head, 0.0);
    let next = lane.end(STEP);
    let back = lane.end(STEP);
    lane.start(S2);
    let name = words::month_year(month);
    title.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &name));
    let words = text::line(ui, &name, Type::Bar, lane.rest().width());
    text::paint(ui, lane.rest(), words, Place::Start, TEXT);
    if step(ui, back, "Previous month", true).clicked() {
        pressed = Some(Pressed::Step(-1));
    }
    if step(ui, next, "Next month", false).clicked() {
        pressed = Some(Pressed::Step(1));
    }
    ui.add_space(S2);

    let numbers = if marks.week_numbers {
        WEEK_NUMBER_W
    } else {
        0.0
    };
    let cell_w = ((width - numbers) / 7.0).max(1.0);
    let (names, _) = ui.allocate_exact_size(vec2(width, 24.0 * zoom), Sense::hover());
    let mut lane = Lane::new(names, 0.0);
    lane.start(numbers);
    for i in 0..7u8 {
        let day = Weekday::from_index(i64::from(marks.week_start.index()) + i64::from(i));
        let initial: String = words::weekday_short(day).chars().take(1).collect();
        let initial = text::line(ui, &initial, Type::Section, cell_w);
        text::paint(ui, lane.start(cell_w), initial, Place::Middle, MUTED);
    }

    let first = month.start_of_week(marks.week_start);
    for week in 0..weeks(month, marks.week_start) {
        let start = first.add_days(week * 7);
        let size = vec2(width, marks.row * zoom);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        if let Some(day) = show_week(ui, row, start, month, marks, cell_w) {
            pressed = Some(Pressed::Day(day));
        }
    }
    pressed
}

/// One week of the month. Returns the day pressed.
fn show_week(
    ui: &Ui,
    row: Rect,
    start: Date,
    month: Date,
    marks: &Marks<'_>,
    cell_w: f32,
) -> Option<Date> {
    let mut lane = Lane::new(row, 0.0);
    if marks.week_numbers {
        let number = text::line(ui, &week_number(start).to_string(), Type::Small, cell_w);
        text::paint(ui, lane.start(WEEK_NUMBER_W), number, Place::Start, MUTED);
    }
    let cells: Vec<_> = (0..7)
        .map(|i| (start.add_days(i), lane.start(cell_w)))
        .collect();
    let one = marks.chosen.filter(|(from, to)| from == to).map(|c| c.0);
    // Several days in view are one band behind their numbers.
    if let (None, Some((from, to))) = (one, marks.chosen) {
        let band = cells
            .iter()
            .filter(|(day, _)| (from..=to).contains(day))
            .map(|(_, cell)| *cell)
            .reduce(Rect::union);
        if let Some(band) = band {
            let band = band.shrink2(vec2(0.0, S1 / 2.0));
            ui.painter().rect_filled(band, R_SM, TILE);
        }
    }
    let mut pressed = None;
    for (day, cell) in cells {
        let (is_today, chosen) = (day == marks.today, one == Some(day));
        let busy = marks.busy.is_some_and(|busy| busy.contains(&day));
        let mut name = words::day(day, marks.today);
        for (_, more) in [(is_today, tr("Today")), (busy, tr("Has meetings"))]
            .into_iter()
            .filter(|(on, _)| *on)
        {
            name.push_str(", ");
            name.push_str(more);
        }
        let id = ui.scope_id().with(("month-day", day));
        let response = ui.interact(cell, id, Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), chosen, name.as_str())
        });
        let side = row.height() - S2;
        let shape = Rect::from_center_size(cell.center(), vec2(side.min(cell_w - S1), side));
        let hovered = response.hovered();
        if chosen {
            ui.painter().rect_filled(shape, R_SM, ACCENT);
        } else if hovered {
            ui.painter().rect_filled(shape, R_SM, theme::RAISED_HOVER);
        }
        if is_today && !chosen {
            let line = Stroke::new(1.0, if hovered { MUTED } else { LINE });
            ui.painter()
                .rect_stroke(shape, R_SM, line, StrokeKind::Inside);
        }
        let ink = match (chosen, day.month == month.month) {
            (true, _) => ON_FILL,
            (false, true) => TEXT,
            (false, false) => MUTED,
        };
        let role = if chosen || is_today {
            Type::Button
        } else {
            Type::Secondary
        };
        let number = text::line(ui, &day.day.to_string(), role, cell_w);
        text::paint(ui, shape, number, Place::Middle, ink);
        if busy {
            let at = shape.center_bottom() - vec2(0.0, S1);
            ui.painter().circle_filled(at, 2.0, ink);
        }
        focus_ring_inside(ui, &response, shape, R_SM);
        if response.clicked() {
            pressed = Some(day);
        }
    }
    pressed
}

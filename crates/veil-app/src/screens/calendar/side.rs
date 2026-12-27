//! Beside the grid: a month to pick a day, and the next few meetings.

use eframe::egui::{self, Role, Sense, Stroke, Ui, WidgetInfo, vec2};
use mailcraft_time::DateTime;

use super::{blocks, days_in_view, go_to, month, open_details, reminder, words};
use crate::app::VeilApp;
use crate::calendar::{self, Due};
use crate::i18n::trf;
use crate::parts::layout::{Lane, focus_ring_inside};
use crate::parts::notice;
use crate::parts::text::{self, Place};
use crate::theme::{LINE, MUTED, R_XS, RAISED_HOVER, S1, S2, S4, S5, TEXT, Type};

const WEEK_H: f32 = 44.0;
const UPCOMING_H: f32 = 48.0;
const UPCOMING: usize = 3;
pub(super) const UPCOMING_DAYS: i64 = 14;

pub(super) fn show(app: &mut VeilApp, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("calendar-side")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            date_navigator(app, ui);
            ui.add_space(S2);
            let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter()
                .hline(rule.x_range(), rule.center().y, Stroke::new(1.0, LINE));
            ui.add_space(S4);
            let now = mailcraft_time::now();
            let due = reminder::calendar_capsule(app, ui, now);
            if due.is_some() {
                ui.add_space(S4);
            }
            if let Some(problem) = &app.calendar.problem {
                notice::error(ui, &words::said(problem));
                ui.add_space(S4);
            }
            if let Some(notice) = &app.calendar_view.notice {
                super::news(ui, &words::said(notice));
                ui.add_space(S4);
            }
            text::section(ui, "Coming up");
            upcoming(app, ui, calendar::zone().wall(now), due.as_ref());
        });
}

/// The month beside the grid: the days in view, today, and a dot under a day with a meeting.
/// A click on a day shows it.
fn date_navigator(app: &mut VeilApp, ui: &mut Ui) {
    let view = &mut app.calendar_view;
    let here = calendar::zone();
    let in_view = days_in_view(view.date, view.days, &app.calendar.settings);
    let (week_start, week_numbers) = (
        app.calendar.settings.week_start,
        app.calendar.settings.week_numbers,
    );
    let month = view.mini_month;
    let first_day = month.start_of_week(week_start);
    let busy = app
        .calendar
        .days_with_meetings(first_day, first_day.add_days(41), here);
    let marks = month::Marks {
        chosen: in_view.first().copied().zip(in_view.last().copied()),
        today: here.wall(mailcraft_time::now()).date,
        busy: Some(busy),
        week_start,
        week_numbers,
        row: WEEK_H,
    };
    match month::show(ui, month, &marks) {
        Some(month::Pressed::Step(by)) => {
            view.mini_month = month.add_months(by);
            ui.ctx().request_repaint();
        }
        Some(month::Pressed::Day(day)) => {
            go_to(view, day, &app.calendar.settings);
            view.mini_month = day.start_of_month();
            view.mini_for = day;
            ui.ctx().request_repaint();
        }
        // The navigator follows the grid when the grid moves to a month it does not show,
        // and leaves a month chosen with its arrows alone until then.
        None if view.mini_for != view.date => {
            view.mini_for = view.date;
            if !days_in_view(view.date, view.days, &app.calendar.settings)
                .iter()
                .any(|d| d.start_of_month() == month)
            {
                view.mini_month = view.date.start_of_month();
                ui.ctx().request_repaint();
            }
        }
        None => {}
    }
}

/// The next meetings, soonest first, each a line you can click to open it.
fn upcoming(app: &mut VeilApp, ui: &mut Ui, now: DateTime, due: Option<&Due>) {
    let twelve = app.calendar.settings.twelve_hour;
    let soon: Vec<_> = app
        .calendar
        .between(now.date, now.date.add_days(UPCOMING_DAYS))
        .into_iter()
        .filter(|s| {
            s.at.end > now && due.is_none_or(|due| (due.id, due.day) != (s.event.id, s.at.day))
        })
        .take(UPCOMING)
        .collect();
    if soon.is_empty() {
        if due.is_none() {
            text::muted(ui, "Nothing in the next two weeks.", Type::Small);
        }
        return;
    }
    let size = vec2(ui.available_width(), UPCOMING_H * super::zoom(ui));
    let mut selected = None;
    for shown in soon {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, R_XS, RAISED_HOVER);
        }
        let time = shown.at.start.time_short(twelve);
        let when = if shown.at.start.date == now.date {
            trf("Today {time}", &[("time", &time)])
        } else {
            words::at(&words::day_short(shown.at.start.date), &time)
        };
        let title = &shown.event.title;
        let label = format!("{title}, {when}, {}", words::host(shown.event));
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
        let mut lane = Lane::new(rect, S1);
        let mark = lane.start(S5);
        let words = text::line(ui, title, Type::Button, lane.rest().width());
        let when = text::line(ui, &when, Type::Small, lane.rest().width());
        let gap = (rect.height() - words.size().y - when.size().y) / 2.0;
        let mut top = lane.rest();
        top.min.y += gap;
        top.max.y = top.min.y + words.size().y;
        let mut below = lane.rest();
        below.max.y -= gap;
        below.min.y = below.max.y - when.size().y;
        let mut dot = Lane::new(mark, 0.0).start(S2).center();
        dot.y = top.center().y;
        ui.painter()
            .circle_filled(dot, 4.0, blocks::colour_of(shown.event));
        text::paint(ui, top, words, Place::Start, TEXT);
        text::paint(ui, below, when, Place::Start, MUTED);
        focus_ring_inside(ui, &resp, rect, R_XS);
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            crate::i18n::hover_text(resp.clone(), &label);
        }
        if resp.clicked() {
            selected = Some((shown.event.id, shown.at.day, shown.at.start.date));
        }
    }
    if let Some((id, day, date)) = selected {
        open_details(app, id, day);
        go_to(&mut app.calendar_view, date, &app.calendar.settings);
    }
}

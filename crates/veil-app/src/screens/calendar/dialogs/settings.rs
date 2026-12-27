//! The calendar display and reminder preferences dialog.

use eframe::egui::Ui;
use mailcraft_time::Weekday;

use super::{choose, reminder_row};
use crate::app::VeilApp;
use crate::calendar;
use crate::i18n::{tr, trf};
use crate::parts::button::{Button, pair};
use crate::parts::menu;
use crate::parts::notice;
use crate::parts::overlay::{self, overlay};
use crate::parts::row::{Row, inset_group};
use crate::parts::text;
use crate::screens::calendar::words;

pub(super) fn show(app: &mut VeilApp, ui: &Ui) {
    let mut save = false;
    let mut cancel = false;
    let problem = app.calendar_view.dialog_notice.as_deref();
    let Some(draft) = app.calendar_view.settings.as_mut() else {
        return;
    };
    let width = overlay::DIALOG;
    let open = overlay(
        ui,
        "calendar-settings",
        "Calendar settings",
        "Close",
        width,
        |ui| {
            text::section(ui, "Working hours");
            inset_group(ui, |ui| {
                let twelve = draft.twelve_hour;
                let last = draft.work_end.saturating_sub(1).min(23);
                hour_row(ui, "From", &mut draft.work_start, 0..=last, twelve);
                let first = draft.work_start.min(23) + 1;
                hour_row(ui, "To", &mut draft.work_end, first..=24, twelve);
                work_days_row(ui, &mut draft.work_days);
            });
            text::section(ui, "Display");
            inset_group(ui, |ui| {
                let row = Row::new("First day of the week")
                    .value(words::weekday(draft.week_start))
                    .nav(ui);
                let days = Weekday::ALL.map(|day| (day, words::weekday(day).to_owned()));
                choose(
                    ui,
                    &row,
                    "First day of the week",
                    &mut draft.week_start,
                    days,
                );
                let row = Row::new("Time scale")
                    .value(&words::length(i64::from(draft.time_scale)))
                    .hint("The time one step of the grid stands for.")
                    .nav(ui);
                let scales = calendar::TIME_SCALES.map(|n| (n, words::length(i64::from(n))));
                choose(ui, &row, "Time scale", &mut draft.time_scale, scales);
                Row::new("12-hour clock").switch(ui, &mut draft.twelve_hour);
                Row::new("Week numbers").switch(ui, &mut draft.week_numbers);
                Row::new("Working days only")
                    .hint("Week leaves out the other days.")
                    .switch(ui, &mut draft.work_week_only);
            });
            inset_group(ui, |ui| {
                reminder_row(ui, &mut draft.default_reminder, "New meetings");
            });
            if let Some(problem) = problem {
                notice::error(ui, &words::said(problem));
            }
            let (left, right) = pair(ui, Button::secondary("Cancel"), Button::primary("Save"));
            cancel = left.clicked();
            save = right.clicked();
        },
    );
    if save && let Some(settings) = app.calendar_view.settings.clone() {
        match app.calendar.set_settings(settings) {
            Ok(()) => {
                let view = &mut app.calendar_view;
                view.apply_week_preference(&app.calendar.settings);
                view.settings = None;
                view.dialog_notice = None;
                view.scrolled_for = None;
            }
            // Kept open with the choices made, to try again.
            Err(problem) => app.calendar_view.dialog_notice = Some(problem),
        }
    } else if cancel || !open {
        app.calendar_view.settings = None;
        app.calendar_view.dialog_notice = None;
    }
}

fn hour_row(
    ui: &mut Ui,
    name: &str,
    value: &mut u8,
    hours: std::ops::RangeInclusive<u8>,
    twelve: bool,
) {
    let label = |h: u8| {
        let time = mailcraft_time::time_short(h % 24, 0, twelve);
        if h == 24 {
            trf("{time} (next day)", &[("time", &time)])
        } else {
            time
        }
    };
    let row = Row::new(name).value(&label(*value)).nav(ui);
    choose(ui, &row, name, value, hours.map(|h| (h, label(h))));
}

fn work_days_row(ui: &mut Ui, days: &mut Vec<Weekday>) {
    let row = Row::new("Working days").value(&days_in_words(days)).nav(ui);
    menu::menu(ui, &row, "Working days", menu::WIDTH, |ui| {
        for day in Weekday::ALL {
            let mut on = days.contains(&day);
            if Row::named(words::weekday(day))
                .switch(ui, &mut on)
                .changed()
            {
                if on {
                    days.push(day);
                    days.sort();
                } else {
                    days.retain(|d| *d != day);
                }
            }
        }
    });
}

/// `Mon – Fri` for three or more days in a row, otherwise each of them.
pub(in crate::screens::calendar) fn days_in_words(days: &[Weekday]) -> String {
    let at: Vec<usize> = Weekday::ALL
        .iter()
        .enumerate()
        .filter(|(_, day)| days.contains(day))
        .map(|(i, _)| i)
        .collect();
    let short = |i: &usize| words::weekday_short(Weekday::ALL[*i]);
    match (at.first(), at.last()) {
        (Some(first), Some(last)) if at.len() > 2 && last - first + 1 == at.len() => {
            format!("{} – {}", short(first), short(last))
        }
        (Some(_), _) => at.iter().map(short).collect::<Vec<_>>().join(", "),
        _ => tr("None").to_owned(),
    }
}

//! What stands over the calendar: the way home, New meeting and Import, then the days in view
//! with the ways to move between them.

use eframe::egui::{Role, Sense, Ui, WidgetInfo, vec2};
use mailcraft_time::DateTime;

use super::{
    Days, Places, child, days_in_view, dialogs::open_editor, end, files, go_to, month, words,
};
use crate::app::VeilApp;
use crate::calendar;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::parts::button::{self, Button};
use crate::parts::icon_button::{IconButton, Place as Corner};
use crate::parts::layout::{Lane, across, bar, rtl};
use crate::parts::page;
use crate::parts::switch::segmented;
use crate::parts::text::{self, Place};
use crate::theme::{S2, S3, S5, TEXT, Type};

const ROW: f32 = 36.0;
const STEP: f32 = 32.0;
const VIEWS: f32 = 160.0;
/// Below this the title has a row of its own.
const ONE_ROW: f32 = 460.0;

/// The start of the next half hour after `now`.
pub(super) fn next_half_hour(now: DateTime) -> DateTime {
    let minutes = i64::from(now.minutes_of_day());
    let next = (minutes / 30 + 1) * 30;
    DateTime::at_midnight(now.date).add_minutes(next)
}

/// The page's own actions. Returns whether the way home was pressed.
pub(super) fn page_tools(app: &mut VeilApp, ui: &mut Ui, places: &Places) -> bool {
    let mut home = false;
    bar(
        &mut child(ui, places.top, "calendar-top"),
        places.top.height(),
        |ui| {
            home = page::back_link(ui, "Home").clicked();
            let mut corner = end(ui, places.top);
            let settings =
                IconButton::new(Icon::Settings, "Calendar settings").place(Corner::Corner);
            if settings.show(&mut corner).clicked() {
                app.calendar_view.settings = Some(app.calendar.settings.clone());
                app.calendar_view.dialog_notice = None;
            }
        },
    );
    let title = places.title;
    bar(
        &mut child(ui, title, "calendar-title"),
        title.height(),
        |ui| {
            text::heading(ui, "Calendar", Type::Page);
            let mut actions = end(ui, title);
            actions.spacing_mut().item_spacing.x = S5;
            let new = Button::primary("New meeting").icon(Icon::Plus).width(VIEWS);
            if new.show(&mut actions).clicked() {
                open_editor(app, next_half_hour(calendar::local_now()));
            }
            let import = button::link(&mut actions, "Import .ics");
            let hint = "Adds the meetings in a calendar file you were sent.";
            if crate::i18n::hover_text(import, tr(hint)).clicked() {
                files::start_import(&mut app.calendar_view);
            }
        },
    );
    home
}

/// The days in view and how to move between them.
pub(super) fn show(app: &mut VeilApp, ui: &mut Ui) {
    let view = &mut app.calendar_view;
    let settings = &app.calendar.settings;
    let today = calendar::today();
    let days = days_in_view(view.date, view.days, settings);
    let (Some(&from), Some(&to)) = (days.first(), days.last()) else {
        return;
    };

    let size = vec2(ui.available_width(), ROW * super::zoom(ui));
    let (row, title) = ui.allocate_exact_size(size, Sense::hover());
    let own_row = size.x < ONE_ROW;
    let controls = if own_row {
        ui.allocate_exact_size(size, Sense::hover()).0
    } else {
        row
    };
    let mut lane = Lane::new(controls, 0.0);
    let views = lane.end(VIEWS);
    lane.end(S3);
    let next = lane.end(STEP);
    let back = lane.end(STEP);
    lane.end(S2);
    let label = text::line(ui, tr("Today"), Type::Secondary, size.x);
    let away = !days.contains(&today);
    let now = lane.end(if away { label.size().x + 2.0 * S2 } else { 0.0 });

    let room = if own_row { row } else { lane.rest() };
    let name = words::range(from, to, today);
    title.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &name));
    let shown = text::line(ui, &name, Type::Dialog, room.width());
    if shown.elided {
        crate::i18n::hover_text(title, &name);
    }
    text::paint(ui, room, shown, Place::Start, TEXT);

    if away {
        let mut now = ui.new_child(
            eframe::egui::UiBuilder::new()
                .id_salt("calendar-today")
                .max_rect(now)
                .layout(across(rtl())),
        );
        let link = button::link(&mut now, "Today");
        if crate::i18n::hover_text(link, &words::day(today, today)).clicked() {
            go_to(view, today, settings);
        }
    }
    let (step, names) = if view.days == Days::Day {
        (1, ["Previous day", "Next day"])
    } else {
        (7, ["Previous week", "Next week"])
    };
    let square = vec2(STEP, STEP);
    for (rect, name, by) in [(back, names[0], -step), (next, names[1], step)] {
        let rect = eframe::egui::Rect::from_center_size(rect.center(), square);
        if month::step(ui, rect, name, by < 0).clicked() {
            view.date = view.date.add_days(by);
        }
    }
    let mut chosen = usize::from(view.days != Days::Day);
    let mut views = child(ui, views, "calendar-views");
    if segmented(&mut views, "Days in view", &["Day", "Week"], &mut chosen) {
        view.days = if chosen == 0 {
            Days::Day
        } else {
            Days::week(settings)
        };
    }
}

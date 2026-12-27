//! Calendar entry and today's meetings on Home, with a quiet reminder in the call header.

use std::time::Duration;

use eframe::egui::{self, Rect, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, vec2};
use mailcraft_model::Id;
use mailcraft_time::{Date, Timestamp, Zone};

use super::{begin, end, go_to, open_details, zoom};
use crate::app::{Screen, VeilApp};
use crate::calendar::{self, Due, Shown, Store};
use crate::i18n::{plural, tr, trf};
use crate::icons::Icon;
use crate::parts::button::{self, Button, Size};
use crate::parts::chip::{Meaning, paint_dot};
use crate::parts::field::Field;
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{Lane, across, bar, column, focus_ring_inside, rtl};
use crate::parts::notice;
use crate::parts::overlay::{self, overlay};
use crate::parts::text::{self, Place};
use crate::screens::home;
use crate::theme::{LINE, MUTED, R_XS, S1, S2, S3, S5, SURFACE, TEXT, TILE, Type};

const CAPSULE_H: f32 = 44.0;
const CHIP_H: f32 = 32.0;

/// Returns whether the Home name field should take focus.
pub(in crate::screens) fn home_today(app: &mut VeilApp, ui: &mut Ui, width: f32) -> bool {
    if !matches!(app.screen, Screen::Home) {
        return false;
    }
    ui.ctx().request_repaint_after(Duration::from_secs(15));
    let now = mailcraft_time::now();
    let here = calendar::zone();
    let due = app.calendar.due(now).into_iter().next();
    let mut selected = None;
    let mut focus_name = false;
    ui.add_space(S2);
    ui.allocate_ui_with_layout(vec2(width, 0.0), column(rtl()), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = S1;
        let today = here.wall(now).date;
        let any = !home_rows(&app.calendar, now, here, due.as_ref()).is_empty()
            || due.as_ref().is_some_and(|due| due.start.date == today);
        if home_heading(ui, any) {
            app.nearby.stop();
            app.screen = Screen::Calendar;
            return;
        }
        if let Some(due) = &due {
            focus_name = capsule(app, ui, now, due);
            if !matches!(app.screen, Screen::Home) {
                return;
            }
        }
        let twelve = app.calendar.settings.twelve_hour;
        for (shown, in_progress) in home_rows(&app.calendar, now, here, due.as_ref()) {
            let when = if in_progress {
                tr("Now").to_owned()
            } else {
                shown.at.start.time_short(twelve)
            };
            if home_row(ui, &shown.event.title, &when, twelve) {
                selected = Some((shown.event.id, shown.at.day, shown.at.start.date));
            }
        }
    });
    if let Some((id, day, date)) = selected {
        open_meeting(app, id, day, date);
    }
    focus_name
}

/// "Today" over the meetings, when there are any, and the way into the calendar. Returns
/// whether that was pressed.
fn home_heading(ui: &mut Ui, any: bool) -> bool {
    if !any {
        return button::centred_link(ui, "Calendar").clicked();
    }
    let mut pressed = false;
    bar(ui, 32.0 * zoom(ui), |ui| {
        let row = ui.max_rect();
        let mut corner = end(ui, row);
        pressed = button::link(&mut corner, "Calendar").clicked();
        let heading = tr("Today");
        let words = text::line(
            ui,
            &heading.to_uppercase(),
            Type::Section,
            row.width() / 2.0,
        );
        let id = ui.scope_id().with("home-today");
        ui.interact(row, id, Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Heading, true, heading));
        text::paint(ui, row, words, Place::Start, MUTED);
    });
    pressed
}

/// One of today's meetings: when, and its title. Returns whether it was pressed.
fn home_row(ui: &mut Ui, title: &str, when: &str, twelve: bool) -> bool {
    let size = vec2(ui.available_width(), 32.0 * zoom(ui));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let spoken = format!("{title}, {when}");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &spoken));
    let mut lane = Lane::new(rect, 0.0);
    let time = lane.start(if twelve { 80.0 } else { 56.0 } * zoom(ui));
    let when = text::line(ui, when, Type::Button, time.width() - S1);
    text::paint(ui, time, when, Place::Start, MUTED);
    let ink = if response.hovered() { TEXT } else { MUTED };
    let words = text::line(ui, title, Type::Secondary, lane.rest().width());
    let cut = words.elided;
    text::paint(ui, lane.rest(), words, Place::Start, ink);
    focus_ring_inside(ui, &response, rect, R_XS);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cut {
        crate::i18n::hover_text(response, title).clicked()
    } else {
        response.clicked()
    }
}

fn home_rows<'a>(
    calendar: &'a Store,
    now: Timestamp,
    here: Zone,
    due: Option<&Due>,
) -> Vec<(Shown<'a>, bool)> {
    calendar
        .remaining_today(now, here)
        .filter(|(meeting, _)| {
            due.is_none_or(|due| (due.id, due.day) != (meeting.event.id, meeting.at.day))
        })
        .take(3 - usize::from(due.is_some()))
        .collect()
}

fn open_meeting(app: &mut VeilApp, id: Id, day: Date, date: Date) {
    app.nearby.stop();
    go_to(&mut app.calendar_view, date, &app.calendar.settings);
    open_details(app, id, day);
    app.screen = Screen::Calendar;
}

pub(super) fn calendar_capsule(app: &mut VeilApp, ui: &mut Ui, now: Timestamp) -> Option<Due> {
    ui.ctx().request_repaint_after(Duration::from_secs(15));
    let due = app.calendar.due(now).into_iter().next()?;
    capsule(app, ui, now, &due);
    Some(due)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CapsuleAction {
    Start,
    Join,
}

impl CapsuleAction {
    fn for_meeting(due: &Due) -> Self {
        if due.hosting { Self::Start } else { Self::Join }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Join => "Join",
        }
    }
}

enum CapsuleClick {
    Dismiss,
    Action(CapsuleAction),
}

fn capsule(app: &mut VeilApp, ui: &mut Ui, now: Timestamp, due: &Due) -> bool {
    let mut focus_name = false;
    match capsule_frame(ui, now, due) {
        Some(CapsuleClick::Dismiss) => app.calendar.dismiss(due.id, due.day),
        Some(CapsuleClick::Action(CapsuleAction::Start)) => {
            begin(app, due.id, due.day, None);
            focus_name = matches!(app.screen, Screen::Home) && app.name.trim().is_empty();
        }
        Some(CapsuleClick::Action(CapsuleAction::Join)) => {
            app.calendar_view.quick_join = Some(QuickJoin {
                id: due.id,
                day: due.day,
                invite: String::new(),
                problem: None,
                ask_name: app.name.trim().is_empty(),
                focus: true,
            });
        }
        None => {}
    }
    focus_name
}

/// A meeting about to start: its title and how long until then, and the one thing to do. Its
/// button is quiet, so the page keeps one accent button (PRI-02).
fn capsule_frame(ui: &mut Ui, now: Timestamp, due: &Due) -> Option<CapsuleClick> {
    let mut clicked = None;
    let size = vec2(ui.available_width(), CAPSULE_H * zoom(ui));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let radius = rect.height() / 2.0;
    ui.painter().rect(
        rect,
        radius,
        SURFACE,
        Stroke::new(1.0, LINE),
        StrokeKind::Inside,
    );
    let mut lane = Lane::new(rect, S3);
    let mut actions = end(ui, lane.rest());
    actions.spacing_mut().item_spacing.x = S1;
    if IconButton::new(Icon::Close, "Dismiss meeting reminder")
        .show(&mut actions)
        .clicked()
    {
        clicked = Some(CapsuleClick::Dismiss);
    }
    let action = CapsuleAction::for_meeting(due);
    let button = Button::secondary(action.label()).size(Size::Compact);
    if button.show(&mut actions).clicked() {
        clicked = Some(CapsuleClick::Action(action));
    }
    lane.end(actions.min_rect().width() + S2);
    paint_dot(ui, lane.start(S2).center(), Meaning::New);
    lane.start(S2);
    let when = countdown(due.starts_at, now);
    let spoken = format!("{} · {when}", due.title);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
    let when = text::line(ui, &when, Type::Small, lane.rest().width());
    let room = lane.rest().width() - when.size().x - S2;
    let title = text::line(ui, &due.title, Type::Button, room);
    if title.elided {
        crate::i18n::hover_text(response, &spoken);
    }
    let place = lane.start(title.size().x);
    text::paint(ui, place, title, Place::Start, TEXT);
    lane.start(S2);
    text::paint(ui, lane.rest(), when, Place::Start, MUTED);
    clicked
}

/// Draws the capsule for a test of the calendar.
#[cfg(test)]
pub(super) fn draw_capsule(ui: &mut Ui, now: Timestamp, due: &Due) {
    let _ = capsule_frame(ui, now, due);
}

pub(super) struct QuickJoin {
    pub(super) id: Id,
    pub(super) day: Date,
    invite: String,
    problem: Option<String>,
    ask_name: bool,
    focus: bool,
}

/// Takes the host's fresh invitation directly from the reminder.
pub(in crate::screens) fn show_quick_join(app: &mut VeilApp, ctx: &egui::Context) {
    let Some(mut join) = app.calendar_view.quick_join.take() else {
        return;
    };
    let Some(title) = app.calendar.get(join.id).map(|event| event.title.clone()) else {
        return;
    };
    // Home and the calendar both call this with only the context, and a dialog needs no more.
    let root = Ui::new(
        ctx.clone(),
        egui::Id::unique("calendar-quick-join"),
        UiBuilder::new(),
    );
    let (open, submit) = quick_join_dialog(&root, &title, &mut app.name, &mut join);
    if !open {
        return;
    }
    if submit {
        if app.name.trim().is_empty() {
            join.ask_name = true;
            join.problem = Some(tr("Enter your name first.").to_owned());
        } else {
            match home::check_invite(&join.invite) {
                Ok(invite) => {
                    begin(app, join.id, join.day, Some(invite));
                    return;
                }
                Err(problem) => join.problem = Some(problem),
            }
        }
    }
    app.calendar_view.quick_join = Some(join);
}

fn quick_join_dialog(
    ui: &Ui,
    title: &str,
    name: &mut String,
    join: &mut QuickJoin,
) -> (bool, bool) {
    let mut submit = false;
    if name.trim().is_empty() {
        join.ask_name = true;
    }
    let width = overlay::DIALOG;
    let open = overlay(
        ui,
        "calendar-quick-join",
        "Join meeting",
        "Close",
        width,
        |ui| {
            text::name(ui, title, Type::Bar);
            let mut first = None;
            if join.ask_name {
                first = Some(name_field(ui, name));
            }
            let (field, entered) = invite_field(ui, &mut join.invite);
            if std::mem::take(&mut join.focus) {
                first.as_ref().unwrap_or(&field).request_focus();
            }
            if let Some(problem) = &join.problem {
                notice::error(ui, problem);
            }
            submit = join_button(ui, &join.invite) || (entered && !join.invite.trim().is_empty());
        },
    );
    (open, submit)
}

/// Asks for the name others see, when there is none yet.
pub(super) fn name_field(ui: &mut Ui, name: &mut String) -> egui::Response {
    Field::new(name, "Your name")
        .hint("Your name")
        .limit(veil_call::app_msg::MAX_NAME_CHARS)
        .show(ui)
        .response
}

/// Takes the host's link. Returns the input, and whether Enter was pressed in it.
pub(super) fn invite_field(ui: &mut Ui, invite: &mut String) -> (egui::Response, bool) {
    let entered = Field::new(invite, "Invite link from the host")
        .hint("Paste an invite link")
        .show(ui);
    let hint = tr("The host sends it when the meeting starts.");
    let response = crate::i18n::hover_text(entered.response, hint);
    (response, entered.submitted)
}

pub(super) fn join_button(ui: &mut Ui, invite: &str) -> bool {
    Button::primary("Join")
        .icon(Icon::Link)
        .size(Size::Screen)
        .wide()
        .enabled(!invite.trim().is_empty())
        .hint("Paste the invite link you were sent.")
        .show(ui)
        .clicked()
}

/// A quiet chip in a call's header for the next meeting (VEIL-04).
pub(in crate::screens) fn call_chip(app: &mut VeilApp, ui: &mut Ui) {
    if ui.available_width() < 105.0 {
        return;
    }
    let now = mailcraft_time::now();
    // Starting a scheduled call dismisses its own reminder after pre-join.
    ui.ctx().request_repaint_after(Duration::from_secs(15));
    let Some(due) = app.calendar.due(now).into_iter().next() else {
        return;
    };
    let label = format!("{} · {}", due.title, countdown(due.starts_at, now));
    if chip(ui, &label) {
        app.calendar.dismiss(due.id, due.day);
    }
}

/// Draws the chip. Returns whether its cross was pressed.
fn chip(ui: &mut Ui, label: &str) -> bool {
    // The calendar's icon, the gaps and the cross.
    let around = S3 + S5 + CHIP_H;
    let room = (ui.available_width().min(268.0) - around).max(1.0);
    let words = text::line(ui, label, Type::Small, room);
    let size = vec2(words.size().x + around, CHIP_H.max(words.size().y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    ui.painter().rect(
        rect,
        rect.height() / 2.0,
        TILE,
        Stroke::new(1.0, LINE),
        StrokeKind::Inside,
    );
    let mut lane = Lane::new(rect, 0.0);
    lane.start(S3);
    let icon = Rect::from_center_size(lane.start(S3).center(), vec2(S3, S3));
    Icon::Calendar.paint(ui.painter(), icon.center(), S3, MUTED);
    lane.start(S2);
    let cross = lane.end(CHIP_H);
    if words.elided {
        crate::i18n::hover_text(response, label);
    }
    text::paint(ui, lane.rest(), words, Place::Start, MUTED);
    let mut corner = ui.new_child(
        UiBuilder::new()
            .id_salt("calendar-chip")
            .max_rect(cross)
            .layout(across(rtl())),
    );
    IconButton::new(Icon::Close, "Dismiss meeting reminder")
        .show(&mut corner)
        .clicked()
}

/// How long until the start, or since it.
fn countdown(starts_at: Timestamp, now: Timestamp) -> String {
    let seconds = starts_at - now;
    if seconds == 0 {
        return tr("Starting now").to_owned();
    }
    if seconds < 0 {
        let minutes_ago = -seconds / 60;
        return if minutes_ago == 0 {
            tr("Just started").to_owned()
        } else {
            trf("Started {n} min ago", &[("n", &minutes_ago.to_string())])
        };
    }
    let minutes = (seconds + 59) / 60;
    match minutes {
        1..=59 => trf("in {n} min", &[("n", &minutes.to_string())]),
        60..=1439 => trf("in {n} h", &[("n", &((minutes + 30) / 60).to_string())]),
        _ => {
            let days = (seconds + 43_200) / 86_400;
            plural(
                "in {n} day|in {n} days",
                usize::try_from(days).unwrap_or(usize::MAX),
            )
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

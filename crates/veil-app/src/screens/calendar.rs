//! The Calendar page (CAL-01, drawn for UI-01): a month to pick a day and what is coming up,
//! beside the day or the week by the hour.
//!
//! Purpose: plan a call, send it to the people in it and start it on time. Clicking an empty
//! time opens a new meeting there; clicking a meeting opens it, with Start for one you host and
//! a place to paste the host's link for one you were sent.
//!
//! Invariants:
//! - What a meeting holds is a plan only (`calendar.rs`): starting it makes a fresh invite
//!   through the usual pre-join, and joining one checks the pasted link as Home does.
//! - The page is calm (PRI-04): no rail, badge or standing banner, and New meeting is its one
//!   accent button. Whose meeting it is and whether it is over are said in words too.
//! - Everything is placed from the reading edge, so Hebrew turns the grid round.
//! - Bounded work per frame: at most 200 blocks are laid out in a day.

use std::collections::HashMap;

use eframe::egui::{self, Rect, Sense, TextStyle, Ui, UiBuilder, vec2};
use mailcraft_model::Id;
use mailcraft_time::Date;
use veil_security::short_invite::InviteLink;

use crate::app::{Screen, VeilApp};
use crate::calendar::{self, Settings};
use crate::parts::layout::{Lane, across, column, rtl};
use crate::parts::text;
use crate::theme::{self, S2, S4, S5, S6, S8, S12, S16, Type};

mod blocks;
mod dialogs;
mod files;
mod grid;
mod header;
mod month;
mod reminder;
mod side;
mod words;

use dialogs::Editor;
pub(super) use reminder::{call_chip, home_today, show_quick_join};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod drawn_tests;

const DAY_MINUTES: i64 = 24 * 60;
/// The widest the month, the gap and the grid are drawn before the side margins grow.
const CONTENT: f32 = 1152.0;

/// Which days the grid shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Days {
    #[default]
    Day,
    WorkWeek,
    Week,
}

impl Days {
    fn week(settings: &Settings) -> Self {
        if settings.work_week_only {
            Self::WorkWeek
        } else {
            Self::Week
        }
    }
}

/// What the Calendar page remembers while you go between pages.
pub struct View {
    date: Date,
    days: Days,
    mini_month: Date,
    /// The grid date the mini month last followed, so a month arrow is not undone until the
    /// grid moves.
    mini_for: Date,
    editor: Option<Editor>,
    /// The meeting open in its dialog, and the day of the occurrence clicked.
    open: Option<(Id, Date)>,
    /// A link pasted to join a meeting you were sent.
    invite: String,
    confirm_delete: bool,
    settings: Option<Settings>,
    notice: Option<String>,
    /// What the open dialog's last action came to, shown in that dialog.
    dialog_notice: Option<String>,
    /// Pre-join did not open for want of a name: the meeting dialog asks for one.
    ask_name: bool,
    quick_join: Option<reminder::QuickJoin>,
    /// A reminder is dismissed only after pre-join starts the call.
    pub(crate) pending_call: Option<(Id, Date)>,
    importing: bool,
    saving: Option<files::Export>,
    /// The hours were scrolled to the working day for this scale.
    scrolled_for: Option<u8>,
}

impl Default for View {
    fn default() -> Self {
        let today = calendar::today();
        Self {
            date: today,
            days: Days::default(),
            mini_month: today.start_of_month(),
            mini_for: today,
            editor: None,
            open: None,
            invite: String::new(),
            confirm_delete: false,
            settings: None,
            notice: None,
            dialog_notice: None,
            ask_name: false,
            quick_join: None,
            pending_call: None,
            importing: false,
            saving: None,
            scrolled_for: None,
        }
    }
}

impl View {
    pub(crate) fn clear_transient(&mut self) {
        self.quick_join = None;
    }

    fn shift_days(&mut self, moved: &HashMap<Id, i64>) {
        let quick_join = self
            .quick_join
            .as_mut()
            .map(|join| (join.id, &mut join.day));
        let held = self.open.iter_mut().chain(&mut self.pending_call);
        for (id, day) in held.map(|(id, day)| (*id, day)).chain(quick_join) {
            *day = day.add_days(moved.get(&id).copied().unwrap_or(0));
        }
    }

    fn apply_week_preference(&mut self, settings: &Settings) {
        if self.days == Days::Day {
            return;
        }
        self.days = Days::week(settings);
        let days = days_in_view(self.date, self.days, settings);
        if !days.contains(&self.date)
            && let Some(&first) = days.first()
        {
            self.date = first;
        }
    }
}

/// How much larger than usual the person asked for text to be, for heights that hold a line.
fn zoom(ui: &Ui) -> f32 {
    (TextStyle::Body.resolve(ui.style()).size / Type::Body.size()).max(1.0)
}

/// A column in `rect`, from the reading edge.
fn child(ui: &mut Ui, rect: Rect, id: &str) -> Ui {
    let place = UiBuilder::new().id_salt(id).max_rect(rect);
    ui.new_child(place.layout(column(rtl())))
}

/// A row in `rect` that fills from its far end.
fn end(ui: &mut Ui, rect: Rect) -> Ui {
    let place = UiBuilder::new().id_salt("calendar-end").max_rect(rect);
    ui.new_child(place.layout(across(!rtl())))
}

/// News of something that went well or could not be done, read out when it appears.
fn news(ui: &mut Ui, message: &str) {
    let response = text::muted(ui, message, Type::Small);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// Where the pieces of the page are, in a window of any size.
struct Places {
    /// The way home and the settings.
    top: Rect,
    title: Rect,
    side: Rect,
    main: Rect,
}

impl Places {
    fn new(page: Rect) -> Self {
        let margin = ((page.width() - CONTENT) / 2.0).clamp(S6, S16);
        let mut body = page.shrink2(vec2(margin, 0.0));
        let mut top = Lane::new(page, 0.0);
        top.start(S5);
        top.end(S6);
        let mut top = top.rest();
        top.min.y = page.top() + S4;
        top.max.y = top.min.y + 40.0;
        let mut title = body;
        title.min.y = top.max.y + S2;
        title.max.y = title.min.y + 44.0;
        body.min.y = title.max.y + S6;
        body.max.y = (page.bottom() - S6).max(body.min.y);
        let (side, gap) = if body.width() < 960.0 {
            (252.0, S8)
        } else {
            (336.0, S12)
        };
        let mut lane = Lane::new(body, 0.0);
        let side = lane.start(side);
        lane.start(gap);
        Self {
            top,
            title,
            side,
            main: lane.rest(),
        }
    }
}

fn calendar_button(ui: &Ui, rect: Rect, id: egui::Id, label: &str) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    response
}

/// The days the grid shows for `view`: one, the working days of the week, or all seven.
fn days_in_view(date: Date, days: Days, settings: &Settings) -> Vec<Date> {
    let first = date.start_of_week(settings.week_start);
    let week = (0..7).map(|i| first.add_days(i));
    match days {
        Days::Day => vec![date],
        Days::Week => week.collect(),
        Days::WorkWeek => {
            let work: Vec<Date> = week
                .filter(|d| settings.work_days.contains(&d.weekday()))
                .collect();
            if work.is_empty() {
                (0..5).map(|i| first.add_days(i)).collect()
            } else {
                work
            }
        }
    }
}

/// The Calendar page.
pub fn show(app: &mut VeilApp, ui: &mut Ui) {
    let home = egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE))
        .show(ui, |ui| page(app, ui))
        .inner;
    if home {
        app.go_home();
        return;
    }
    dialogs::show(app, ui);
    show_quick_join(app, ui.ctx());
}

/// Draws the page. Returns whether the way home was pressed.
fn page(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let places = Places::new(ui.max_rect());
    if header::page_tools(app, ui, &places) {
        return true;
    }
    side::show(app, &mut child(ui, places.side, "calendar-side"));
    let mut main = child(ui, places.main, "calendar-main");
    let ui = &mut main;
    header::show(app, ui);
    let days = days_in_view(
        app.calendar_view.date,
        app.calendar_view.days,
        &app.calendar.settings,
    );
    let (Some(&from), Some(&to)) = (days.first(), days.last()) else {
        return false;
    };
    let shown = app.calendar.between(from, to);
    match grid::show(
        &mut app.calendar_view,
        &app.calendar.settings,
        ui,
        &days,
        &shown,
    ) {
        Some(grid::Selection::Meeting(id, day)) => open_details(app, id, day),
        Some(grid::Selection::Slot(start)) => dialogs::open_editor(app, start),
        None => {}
    }
    false
}

/// Keeps meetings at their instant when the system zone changes while Veil is open, and whatever
/// is open on the same occurrence.
pub fn follow_zone(app: &mut VeilApp) {
    let moved = app.calendar.follow_zone(calendar::zone());
    if !moved.is_empty() {
        app.calendar_view.shift_days(&moved);
    }
}

pub fn poll_files(app: &mut VeilApp, ctx: &egui::Context) {
    let view = &app.calendar_view;
    // A draft or invite can refer to an older snapshot. Let the existing save check handle
    // conflicts in open dialogs, then resume read-only refresh when the dialog closes.
    if !cfg!(target_os = "android")
        && view.editor.is_none()
        && view.settings.is_none()
        && view.open.is_none()
        && view.quick_join.is_none()
        && view.pending_call.is_none()
        && let Some(after) = app.calendar.poll_disk()
    {
        ctx.request_repaint_after(after);
    }
    files::poll_import(app, ctx);
    files::poll_export(&mut app.calendar_view, ctx);
}

/// Shows `day` in the grid. A view that would leave it out (a weekend in the work week)
/// becomes the day view, so the chosen day is always on screen.
fn go_to(view: &mut View, day: Date, settings: &Settings) {
    view.date = day;
    if !days_in_view(day, view.days, settings).contains(&day) {
        view.days = Days::Day;
    }
}

/// Opens the details of meeting `id` on `day`. Another meeting's pasted link, delete
/// confirmation and messages do not carry over to it.
fn open_details(app: &mut VeilApp, id: Id, day: Date) {
    let view = &mut app.calendar_view;
    if view.open != Some((id, day)) {
        view.invite.clear();
        view.confirm_delete = false;
        view.dialog_notice = None;
        view.ask_name = false;
    }
    view.open = Some((id, day));
}

/// Opens pre-join for a scheduled call. The call consumes its reminder after starting.
fn begin(app: &mut VeilApp, id: Id, day: Date, invite: Option<InviteLink>) {
    let host = invite.is_none();
    if !host {
        app.joining = invite;
    }
    app.demo = false;
    super::home::start(app, host);
    if let Some(problem) = app.home_error.take() {
        if !host {
            app.joining = None;
        }
        if matches!(app.screen, Screen::Home) {
            app.home_error = Some(problem);
            return;
        }
        app.nearby.stop();
        open_details(app, id, day);
        let date = app
            .calendar
            .get(id)
            .map_or(day, |event| calendar::occurrence_times(event, day).0.date);
        go_to(&mut app.calendar_view, date, &app.calendar.settings);
        app.calendar_view.ask_name = app.name.trim().is_empty();
        app.calendar_view.dialog_notice = Some(problem);
        app.screen = crate::app::Screen::Calendar;
        return;
    }
    let view = &mut app.calendar_view;
    view.pending_call = Some((id, day));
    view.open = None;
    view.invite.clear();
    view.ask_name = false;
    view.dialog_notice = None;
}

/// For `dev_start.rs` (`dev-ui` builds only): the page in Week view with a dialog open, so
/// screenshots need no clicks. `new` fills in an example meeting; `meeting` opens the next one.
#[cfg(feature = "dev-ui")]
pub fn dev_open(app: &mut VeilApp, open: &str) {
    app.calendar_view.days = Days::week(&app.calendar.settings);
    match open {
        "new" => {
            dialogs::open_editor(
                app,
                header::next_half_hour(calendar::local_now()).add_minutes(24 * 60),
            );
            if let Some(editor) = app.calendar_view.editor.as_mut() {
                editor.title = String::from("Roadmap review");
                editor.minutes = 60;
                editor.people = String::from("Jeremy, Ada, Grace");
                editor.notes = String::from("Go through CAL-01 and what ships in 0.2.0.");
            }
        }
        "meeting" => {
            let now = calendar::local_now();
            let next = app
                .calendar
                .between(now.date, now.date.add_days(side::UPCOMING_DAYS))
                .into_iter()
                .find(|s| s.at.end > now);
            if let Some(next) = next {
                open_details(app, next.event.id, next.at.day);
            }
        }
        "settings" => {
            app.calendar_view.settings = Some(app.calendar.settings.clone());
            app.calendar_view.dialog_notice = None;
        }
        _ => {}
    }
}

//! Review, start, join or share the selected occurrence.

use eframe::egui::{Frame, Margin, Sense, Ui, vec2};

use super::{editor::edit, reminder_row};
use crate::app::VeilApp;
use crate::calendar;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::parts::button::{Button, Size, danger_link, pair};
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{Lane, column, rtl};
use crate::parts::overlay::{self, overlay};
use crate::parts::row::inset_group;
use crate::parts::text;
use crate::screens::calendar::{begin, blocks, end, files::save_ics, news, reminder, words};
use crate::screens::home;
use crate::theme::{MUTED, R_MD, S1, S4, S5, TEXT, TILE, Type};

pub(super) fn show(app: &mut VeilApp, ui: &Ui) {
    let Some((id, day)) = app.calendar_view.open else {
        return;
    };
    let Some(event) = app.calendar.get(id).cloned() else {
        app.calendar_view.open = None;
        return;
    };
    let twelve = app.calendar.settings.twelve_hour;
    let (start, finish) = calendar::occurrence_times(&event, day);
    let hosting = calendar::hosting(&event);
    #[derive(PartialEq)]
    enum Act {
        None,
        Start,
        Join,
        Edit,
        Copy,
        Save,
        Delete,
    }
    let mut act = Act::None;
    let mut remind = event.reminder_minutes;
    let view = &mut app.calendar_view;
    let name = &mut app.name;
    let series = event.recurrence.is_some();
    let delete = if series {
        "Delete series"
    } else {
        "Delete meeting"
    };
    let width = overlay::DIALOG;
    let open = overlay(ui, "calendar-details", "Meeting", "Close", width, |ui| {
        if title(ui, &event.title, hosting && !view.confirm_delete) {
            act = Act::Edit;
        }
        let when = words::when(start, finish, event.all_day, twelve, calendar::today());
        fact(ui, Some(Icon::Calendar), &when, blocks::colour_of(&event));
        if view.confirm_delete {
            let question = if series {
                "Every occurrence goes from your calendar."
            } else {
                "It goes from your calendar."
            };
            text::muted(ui, question, Type::Secondary);
            let (keep, remove) = pair(ui, Button::secondary("Cancel"), Button::danger(delete));
            if keep.clicked() {
                view.confirm_delete = false;
            }
            if remove.clicked() {
                act = Act::Delete;
            }
            return;
        }
        let who = words::host_and_people(&event);
        fact(ui, None, &who, blocks::colour_of(&event));
        if !event.description.trim().is_empty() {
            notes(ui, event.description.trim());
        }
        if !hosting {
            inset_group(ui, |ui| reminder_row(ui, &mut remind, ""));
        } else if event.reminder_minutes.is_some() {
            let when = words::reminder(event.reminder_minutes);
            text::muted(
                ui,
                &trf("Reminder: {when}", &[("when", &when)]),
                Type::Small,
            );
        }
        if view.ask_name {
            reminder::name_field(ui, name);
        }
        ui.add_space(S1);
        if hosting {
            let start = Button::primary("Start call")
                .icon(Icon::Video)
                .size(Size::Screen)
                .wide()
                .hint("Opens the pre-join screen. Veil makes a fresh invite link there for you to send.");
            if start.show(ui).clicked() {
                act = Act::Start;
            }
        } else {
            let (_, entered) = reminder::invite_field(ui, &mut view.invite);
            let ready = !view.invite.trim().is_empty();
            if reminder::join_button(ui, &view.invite) || (entered && ready) {
                act = Act::Join;
            }
        }
        let copy = Button::secondary("Copy invitation").icon(Icon::Copy).hint(
            "Copies the meeting as text to paste into a chat or email. It holds no invite link.",
        );
        let save = Button::secondary("Save .ics")
            .hint("Saves a calendar file to send to the people in the meeting.");
        let (copy, save) = pair(ui, copy, save);
        if copy.clicked() {
            act = Act::Copy;
        }
        if save.clicked() {
            act = Act::Save;
        }
        if let Some(notice) = &view.dialog_notice {
            news(ui, &words::said(notice));
        }
        if danger_link(ui, delete).clicked() {
            act = Act::Delete;
        }
    });
    if !open {
        let view = &mut app.calendar_view;
        view.open = None;
        view.confirm_delete = false;
        view.dialog_notice = None;
        view.ask_name = false;
        return;
    }
    if remind != event.reminder_minutes {
        app.calendar_view.dialog_notice = match app.calendar.set_received_reminder(id, remind) {
            Ok(()) => Some(tr("Reminder saved.").to_owned()),
            Err(problem) => Some(problem),
        };
        return;
    }
    let said = match act {
        Act::None => return,
        Act::Start => {
            begin(app, id, day, None);
            return;
        }
        Act::Join => match home::check_invite(&app.calendar_view.invite) {
            Ok(invite) => {
                begin(app, id, day, Some(invite));
                return;
            }
            Err(problem) => problem,
        },
        Act::Edit => {
            edit(app, id);
            return;
        }
        Act::Copy => match app.calendar.invitation(id, day) {
            Some(text) => {
                ui.ctx().copy_text(text);
                tr("Invitation copied.").to_owned()
            }
            None => String::from("That meeting is no longer in your calendar."),
        },
        Act::Save => match app.calendar.export(id) {
            Some(ics) => match save_ics(&mut app.calendar_view, (id, day), &event.title, ics) {
                Ok(()) => return,
                Err(problem) => problem.to_owned(),
            },
            None => String::from("That meeting is no longer in your calendar."),
        },
        Act::Delete if !app.calendar_view.confirm_delete => {
            app.calendar_view.confirm_delete = true;
            return;
        }
        Act::Delete => match app.calendar.remove(id) {
            Ok(()) => {
                app.calendar_view.open = None;
                app.calendar_view.confirm_delete = false;
                return;
            }
            Err(problem) => {
                app.calendar_view.confirm_delete = false;
                problem
            }
        },
    };
    app.calendar_view.dialog_notice = Some(said);
}

/// The meeting's own title, with the way to change it. Returns whether that was pressed.
fn title(ui: &mut Ui, title: &str, can_edit: bool) -> bool {
    let width = ui.available_width();
    let edit = if can_edit { 40.0 } else { 0.0 };
    let words = text::wrapped(ui, title, Type::Panel, width - edit);
    let size = vec2(width, words.size().y.max(32.0));
    let (row, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| {
        eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Heading, true, title)
    });
    let mut lane = Lane::new(row, 0.0);
    let corner = lane.end(edit);
    text::paint(ui, lane.rest(), words, text::Place::Start, TEXT);
    let edit = IconButton::new(Icon::Edit, "Edit meeting");
    can_edit && edit.show(&mut end(ui, corner)).clicked()
}

/// A line about the meeting, after an icon or the mark of whose it is.
fn fact(ui: &mut Ui, icon: Option<Icon>, line: &str, mark: eframe::egui::Color32) {
    let indent = S5 + S1;
    let width = ui.available_width();
    let words = text::wrapped(ui, line, Type::Body, width - indent);
    let first = text::line(ui, line, Type::Body, width).size().y;
    let (row, response) = ui.allocate_exact_size(vec2(width, words.size().y), Sense::hover());
    response
        .widget_info(|| eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Label, true, line));
    let mut lane = Lane::new(row, 0.0);
    let mut at = lane.start(S4).center();
    at.y = row.top() + first / 2.0;
    match icon {
        Some(icon) => {
            icon.paint(ui.painter(), at, S4, MUTED);
        }
        None => {
            ui.painter().circle_filled(at, 4.0, mark);
        }
    }
    lane.start(indent - S4);
    text::paint(ui, lane.rest(), words, text::Place::Start, TEXT);
}

/// What the host wrote, as it is.
fn notes(ui: &mut Ui, notes: &str) {
    Frame::new()
        .fill(TILE)
        .corner_radius(R_MD)
        .inner_margin(Margin::same(S4 as i8))
        .show(ui, |ui| {
            ui.with_layout(column(rtl()), |ui| {
                ui.set_width(ui.available_width());
                text::name(ui, notes, Type::Secondary);
            });
        });
}

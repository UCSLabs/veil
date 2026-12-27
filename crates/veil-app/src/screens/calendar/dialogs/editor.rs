//! The new and edit meeting form.

use eframe::egui::{Align2, Frame, Margin, TextEdit, Ui};
use mailcraft_model::{Event, Id};
use mailcraft_time::{Date, DateTime, Weekday};

use super::{choose, halves, reminder_row};
use crate::app::VeilApp;
use crate::calendar::{self, Draft};
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::parts::button::{self, Button, pair};
use crate::parts::field::Field;
use crate::parts::layout::{focus_ring_inside, rtl};
use crate::parts::menu;
use crate::parts::notice;
use crate::parts::overlay::{self, overlay};
use crate::parts::row::{Row, inset_group};
use crate::parts::text;
use crate::screens::calendar::{go_to, month, open_details, words};
use crate::theme::{MUTED, R_SM, RAISED, S1, S2, S3, TEXT, Type};

/// A meeting being written or changed.
pub(in crate::screens::calendar) struct Editor {
    id: Option<Id>,
    pub(in crate::screens::calendar) title: String,
    date: String,
    time: String,
    pub(in crate::screens::calendar) minutes: i64,
    pub(in crate::screens::calendar) people: String,
    pub(in crate::screens::calendar) notes: String,
    /// Notes are folded away until there are some or they are asked for.
    notes_open: bool,
    reminder: Option<u32>,
    problem: Option<String>,
    focus_title: bool,
    original: Option<Event>,
    dirty: bool,
    confirm_discard: bool,
    month: Date,
}

pub(in crate::screens::calendar) fn open_editor(app: &mut VeilApp, start: DateTime) {
    app.calendar_view.open = None;
    app.calendar_view.editor = Some(Editor {
        id: None,
        title: String::new(),
        date: start.date.iso(),
        time: start.time_short(app.calendar.settings.twelve_hour),
        minutes: 30,
        people: String::new(),
        notes: String::new(),
        notes_open: false,
        reminder: app.calendar.settings.default_reminder,
        problem: None,
        focus_title: true,
        original: None,
        dirty: false,
        confirm_discard: false,
        month: start.date.start_of_month(),
    });
}

pub(super) fn edit(app: &mut VeilApp, id: Id) {
    let Some(event) = app
        .calendar
        .get(id)
        .filter(|event| calendar::hosting(event))
    else {
        return;
    };
    let (start, _) = calendar::occurrence_times(event, event.start.date);
    let editor = Editor {
        id: Some(id),
        title: event.title.clone(),
        date: start.date.iso(),
        time: start.time_short(app.calendar.settings.twelve_hour),
        minutes: app
            .calendar
            .duration_minutes(event)
            .clamp(5, calendar::MAX_MINUTES),
        people: calendar::people(event).join(", "),
        notes: event.description.clone(),
        notes_open: false,
        reminder: event.reminder_minutes,
        problem: None,
        focus_title: false,
        original: Some(event.clone()),
        dirty: false,
        confirm_discard: false,
        month: start.date.start_of_month(),
    };
    app.calendar_view.open = None;
    app.calendar_view.editor = Some(editor);
}

pub(super) fn show(app: &mut VeilApp, ui: &Ui) {
    let title = if app
        .calendar_view
        .editor
        .as_ref()
        .is_some_and(|e| e.id.is_some())
    {
        "Edit meeting"
    } else {
        "New meeting"
    };
    let twelve = app.calendar.settings.twelve_hour;
    let week_start = app.calendar.settings.week_start;
    let mut save = false;
    let mut cancel = false;
    let mut discard = false;
    let Some(editor) = app.calendar_view.editor.as_mut() else {
        return;
    };
    let width = overlay::DIALOG;
    let open = overlay(ui, "calendar-editor", title, "Close", width, |ui| {
        if editor.confirm_discard {
            text::label(ui, "Discard your changes to this meeting?", Type::Body);
            let keep = Button::primary("Keep editing").wide().show(ui);
            if keep.clicked() {
                editor.confirm_discard = false;
            }
            discard = button::danger_link(ui, "Discard changes").clicked();
            return;
        }
        form(ui, editor, week_start, twelve);
        if let Some(problem) = &editor.problem {
            notice::error(ui, &words::said(problem));
        }
        ui.add_space(S2);
        let (left, right) = pair(ui, Button::secondary("Cancel"), Button::primary("Save"));
        cancel = left.clicked();
        save = right.clicked();
    });
    if discard || ((cancel || !open) && !editor.dirty) {
        app.calendar_view.editor = None;
        return;
    }
    if cancel || !open {
        editor.confirm_discard = !editor.confirm_discard;
        ui.ctx().request_repaint();
        return;
    }
    if !save {
        return;
    }
    let Some(editor) = app.calendar_view.editor.as_mut() else {
        return;
    };
    let Some(start) = parse_start(&editor.date, &editor.time) else {
        editor.problem = Some(if twelve {
            tr("Choose a date and enter a time such as 9:30 AM.").to_owned()
        } else {
            tr("Choose a date and enter a time such as 09:30.").to_owned()
        });
        return;
    };
    let draft = Draft {
        title: editor.title.clone(),
        start,
        minutes: editor.minutes,
        people: calendar::parse_people(&editor.people),
        notes: editor.notes.clone(),
        reminder: editor.reminder,
    };
    let id = editor.id;
    if let Some(id) = id
        && app.calendar.get(id) != editor.original.as_ref()
    {
        let changed = "This meeting changed elsewhere. Copy any edits you want to keep, then reopen the meeting.";
        editor.problem = Some(tr(changed).to_owned());
        return;
    }
    match app.calendar.put(id, &draft, &app.name) {
        Ok(id) => {
            app.calendar_view.editor = None;
            go_to(&mut app.calendar_view, start.date, &app.calendar.settings);
            if let Some(event) = app.calendar.get(id) {
                open_details(app, id, event.start.date);
            }
        }
        Err(problem) => {
            if let Some(editor) = app.calendar_view.editor.as_mut() {
                editor.problem = Some(problem);
            }
        }
    }
}

/// The fields. Whatever changes marks the draft, so closing it asks first.
fn form(ui: &mut Ui, editor: &mut Editor, week_start: Weekday, twelve: bool) {
    let title = labelled(ui, "Title", |ui| {
        Field::new(&mut editor.title, "Title")
            .hint("Add a title")
            .limit(calendar::MAX_TITLE)
            .show(ui)
            .response
    });
    editor.dirty |= title.changed();
    if std::mem::take(&mut editor.focus_title) {
        title.request_focus();
    }
    let (date, time) = (&mut editor.date, &mut editor.time);
    let month = &mut editor.month;
    let (date_changed, time_changed) = halves(
        ui,
        |ui| labelled(ui, "Date", |ui| date_picker(ui, date, month, week_start)),
        |ui| {
            labelled(ui, "Start", |ui| {
                Field::new(time, "Start")
                    .hint(&mailcraft_time::time_short(9, 30, twelve))
                    .show(ui)
                    .response
                    .changed()
            })
        },
    );
    editor.dirty |= date_changed || time_changed;
    let old_options = (editor.minutes, editor.reminder);
    inset_group(ui, |ui| {
        let length = words::length(editor.minutes);
        let ends = parse_start(&editor.date, &editor.time).map(|start| {
            let end = start.add_minutes(editor.minutes);
            let time = end.time_short(twelve);
            if end.date == start.date {
                trf("Ends {time}", &[("time", &time)])
            } else {
                let end = words::at(&words::day_short(end.date), &time);
                trf("Ends {time}", &[("time", &end)])
            }
        });
        let row = Row::new("Length")
            .value(&length)
            .detail(ends.as_deref().unwrap_or_default())
            .nav(ui);
        let lengths = calendar::LENGTHS.map(|minutes| (minutes, words::length(minutes)));
        choose(ui, &row, "Length", &mut editor.minutes, lengths);
        reminder_row(ui, &mut editor.reminder, "");
    });
    editor.dirty |= old_options != (editor.minutes, editor.reminder);
    editor.dirty |= labelled(ui, "People", |ui| {
        Field::new(&mut editor.people, "People")
            .hint("Names, separated by commas")
            .show(ui)
            .response
            .changed()
    });
    editor.notes_open |= !editor.notes.is_empty();
    if editor.notes_open {
        editor.dirty |= labelled(ui, "Notes", |ui| notes_box(ui, &mut editor.notes));
    } else if button::link(ui, "Add notes").clicked() {
        editor.notes_open = true;
        ui.ctx().request_repaint();
    }
}

/// A small name over an input, closer to it than to the one before.
fn labelled<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = S1;
    text::muted(ui, name, Type::Small);
    let added = add(ui);
    ui.spacing_mut().item_spacing.y = gap;
    ui.add_space(gap - S1);
    added
}

/// The notes, over several lines, drawn as a `Field` is. Returns whether they changed.
fn notes_box(ui: &mut Ui, notes: &mut String) -> bool {
    let align = if rtl() {
        Align2::RIGHT_TOP
    } else {
        Align2::LEFT_TOP
    };
    let hint = tr("Agenda, links, anything people need");
    let shown = Frame::new()
        .fill(RAISED)
        .corner_radius(R_SM)
        .inner_margin(Margin::same(S3 as i8))
        .show(ui, |ui| {
            let font = text::font(ui, Type::Body);
            let hint_words = crate::i18n::rich_widget(ui, hint, |hint| {
                hint.font(text::font(ui, Type::Body)).color(MUTED)
            });
            let edit = TextEdit::multiline(notes)
                .id_salt("calendar-notes")
                .font(font)
                .text_color(TEXT)
                .hint_text(hint_words)
                .char_limit(calendar::MAX_NOTES)
                .desired_rows(3)
                .desired_width(ui.available_width())
                .align(align)
                .frame(Frame::NONE)
                .margin(Margin::ZERO);
            let response = ui.add(edit);
            crate::i18n::set_text_edit_hint(ui, &response, hint);
            response
        });
    ui.ctx()
        .accesskit_node_builder(shown.inner.id, |node| node.set_label(tr("Notes")));
    focus_ring_inside(ui, &shown.inner, shown.response.rect, R_SM);
    shown.inner.changed()
}

/// The date as a button that opens a month to choose from. Returns whether it changed.
fn date_picker(ui: &mut Ui, date: &mut String, shown: &mut Date, week_start: Weekday) -> bool {
    let selected = Date::parse_iso(date);
    let today = calendar::today();
    let label = selected.map_or_else(|| date.clone(), words::date);
    let button = Button::secondary(&label)
        .icon(Icon::Calendar)
        .hint("Choose a date")
        .wide()
        .show(ui);
    menu::menu(ui, &button, "Date", menu::WIDTH, |ui| {
        let mut changed = false;
        let marks = month::Marks {
            chosen: selected.map(|day| (day, day)),
            today,
            busy: None,
            week_start,
            week_numbers: false,
            row: 36.0,
        };
        match month::show(ui, *shown, &marks) {
            Some(month::Pressed::Day(day)) => {
                *date = day.iso();
                *shown = day.start_of_month();
                changed = true;
                ui.close();
            }
            Some(month::Pressed::Step(by)) => *shown = shown.add_months(by),
            None => {}
        }
        ui.add_space(S2);
        if Field::new(date, "Date (YYYY-MM-DD)")
            .show(ui)
            .response
            .changed()
        {
            changed = true;
            if let Some(day) = Date::parse_iso(date) {
                *shown = day.start_of_month();
            }
        }
        changed
    })
    .unwrap_or(false)
}

fn parse_start(date: &str, time: &str) -> Option<DateTime> {
    let date = Date::parse_iso(date.trim())?;
    let (hour, minute, _) = mailcraft_time::parse_time(time.trim())?;
    DateTime::new(date, hour, minute, 0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_start_is_read_from_the_date_and_time_fields() {
        let date = Date::new(2026, 12, 7).unwrap();
        assert_eq!(
            parse_start("2026-12-07", "09:30"),
            DateTime::new(date, 9, 30, 0)
        );
        assert_eq!(
            parse_start(" 2026-12-07 ", " 9:30 pm "),
            DateTime::new(date, 21, 30, 0),
            "space around a field and a 12-hour time are accepted"
        );
        assert_eq!(
            parse_start("2026-12-07", "09:30:45"),
            DateTime::new(date, 9, 30, 0),
            "a meeting starts on the minute"
        );
    }

    #[test]
    fn a_malformed_date_or_time_is_refused() {
        for (date, time) in [
            ("2026-13-07", "09:30"),
            ("2026-02-30", "09:30"),
            ("", "09:30"),
            ("2026-12-07", "25:00"),
            ("2026-12-07", "24:00"),
            ("2026-12-07", "09:60"),
            ("2026-12-07", ""),
            ("2026-12-07", "09:30x"),
        ] {
            assert_eq!(parse_start(date, time), None, "{date:?} {time:?}");
        }
    }
}

//! The Calendar page.

use super::{Folder, Page};
use crate::app::Screen;

#[test]
fn the_calendar_starts_empty_and_goes_back_home() {
    let folder = Folder::new("calendar");
    let mut page = Page::desktop_in(&folder);
    assert_eq!(
        page.app.calendar.len(),
        0,
        "never this person's own meetings"
    );
    page.click("Calendar");
    assert!(matches!(page.app.screen, Screen::Calendar));
}

/// Opens the calendar and books a meeting on the day in view from its New meeting button.
fn with_a_meeting(folder: &Folder) -> Page {
    let mut page = Page::desktop_in(folder);
    page.click("Calendar");
    page.click("New meeting");
    // The title has the keyboard from the start.
    page.type_text("Weekly sync");
    page.click("Save");
    assert_eq!(page.app.calendar.len(), 1);
    page
}

#[test]
fn a_meeting_is_made_opened_and_deleted() {
    let folder = Folder::new("calendar-meeting");
    let mut page = with_a_meeting(&folder);
    // Saving opens the meeting.
    page.expect("Start call");
    page.expect("Copy invitation");
    page.click("Delete meeting");
    page.expect("It goes from your calendar.");
    page.click("Delete meeting");
    assert_eq!(page.app.calendar.len(), 0);
}

#[test]
fn an_unsaved_meeting_is_not_lost_by_closing() {
    let folder = Folder::new("calendar-unsaved");
    let mut page = Page::desktop_in(&folder);
    page.click("Calendar");
    page.click("New meeting");
    page.type_text("Weekly sync");
    page.click("Cancel");
    page.expect("Discard your changes to this meeting?");
    page.click("Keep editing");
    page.expect("Save");
    page.click("Cancel");
    page.click("Discard changes");
    page.expect_none("Discard changes");
    assert_eq!(page.app.calendar.len(), 0);
}

#[test]
fn a_setting_is_kept_only_when_it_is_saved() {
    let folder = Folder::new("calendar-settings");
    let mut page = Page::desktop_in(&folder);
    page.click("Calendar");
    let before = page.app.calendar.settings.twelve_hour;
    for (button, wanted) in [("Cancel", before), ("Save", !before)] {
        page.click("Calendar settings");
        page.click("12-hour clock");
        page.click(button);
        assert_eq!(page.app.calendar.settings.twelve_hour, wanted, "{button}");
    }
}

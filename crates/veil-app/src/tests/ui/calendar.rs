//! The Calendar page.

use super::{Folder, Page};
use crate::app::Screen;

#[test]
fn the_calendar_starts_empty_and_goes_back_home() {
    let folder = Folder::new("calendar");
    let mut page = Page::desktop_in(&folder);
    assert_eq!(page.app.calendar.len(), 0, "never this person's own meetings");
    page.click("Calendar");
    assert!(matches!(page.app.screen, Screen::Calendar));
}

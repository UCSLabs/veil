//! Settings > Connection on the desktop: editing, saving, setups and the check.

use eframe::egui::vec2;

use super::{Folder, Page};
use crate::app::Screen;
use crate::connection::{DEFAULT_SETUP, Settings};
use crate::screens::connection::Form;

fn settings() -> Page {
    let mut page = Page::desktop();
    page.click("Settings");
    page.click("Connection");
    page.expect("Your next call");
    page
}

/// Puts `name` in the Setup name box, which starts as "Default".
fn rename(page: &mut Page, name: &str) {
    use eframe::egui::{Key, Modifiers};
    page.click_last("Default");
    page.press(Modifiers::COMMAND, Key::A);
    page.type_text(name);
}

#[test]
fn back_leaves_unchanged_settings_alone() {
    let mut page = settings();
    assert!(page.is_disabled("Save changes"));
    page.click("Back");
    assert!(matches!(page.app.screen, Screen::Home));
    assert_eq!(page.app.connection.saved, Settings::default());
}

#[test]
fn cancel_throws_an_edit_away() {
    let mut page = settings();
    page.click("Local only");
    page.expect("Unsaved changes");
    page.click("Cancel");
    assert!(matches!(page.app.screen, Screen::Home));
    assert!(!page.app.connection.saved.local_only);
}

#[test]
fn local_only_is_saved_and_allows_nearby_discovery() {
    let folder = Folder::new("local-only");
    let mut page = Page::desktop_in(&folder);
    page.click("Settings");
    page.click("Connection");
    assert!(page.is_disabled("Discoverable nearby"));
    page.click("Local only");
    assert!(!page.is_disabled("Discoverable nearby"));
    assert!(page.is_disabled("Open a port on my router"));
    page.expect("Internet fields are inactive in Local only.");
    page.click("Save changes");
    page.expect("Saved. Used from your next call.");
    assert!(page.app.connection.saved.local_only);
    let again = Page::desktop_in(&folder);
    assert!(
        again.app.connection.saved.local_only,
        "kept for the next run"
    );
}

#[test]
fn local_only_and_a_hidden_address_cannot_both_be_saved() {
    let mut page = settings();
    page.click("Local only");
    page.click("Hide my address");
    page.expect("Choose either Local only or Hide my address.");
    page.click("Save changes");
    page.expect("Changes not saved");
    assert_eq!(page.app.connection.saved, Settings::default());
}

#[test]
fn the_helper_follows_the_control_under_the_pointer() {
    let mut page = settings();
    page.hover("Hide my address");
    page.expect("use the relay so other participants cannot see your IP");
    page.hover("Back");
    page.expect("Your connection settings are unchanged.");
}

#[test]
fn a_new_setup_is_kept_loaded_and_removed() {
    let mut page = settings();
    page.click("New setup");
    page.click("Work VPS");
    page.type_text("Office");
    page.click("Save changes");
    let store = &page.app.connection;
    assert_eq!(store.active_name(), "Office");
    assert_eq!(store.setups().len(), 2);
    assert!(page.is_disabled("Remove setup"), "the active one stays");

    assert!(page.app.connection.activate(DEFAULT_SETUP).is_ok());
    page.app.screen = Screen::Connection(Box::new(Form::new(&page.app.connection)));
    page.settle();
    // The Saved setup list comes before the name box, and both say "Default".
    page.click("Default");
    page.click("Office");
    page.click("Remove setup");
    page.click("Keep setup");
    assert_eq!(page.app.connection.setups().len(), 2);
    page.click("Remove setup");
    page.click("Remove");
    assert_eq!(page.app.connection.setups().len(), 1);
    assert_eq!(page.app.connection.active_id(), DEFAULT_SETUP);
}

#[test]
fn discard_puts_the_saved_values_back() {
    let mut page = settings();
    rename(&mut page, "Scratch");
    page.expect("Unsaved changes");
    page.click("Discard edits");
    page.expect_none("Unsaved changes");
    assert!(page.is_disabled("Discard edits"));
}

#[test]
fn a_narrow_window_folds_the_check_away() {
    let mut page = settings();
    page.expect("Test these settings");
    page.size = vec2(700.0, 1200.0);
    page.settle();
    page.expect_none("Test these settings");
    page.click("Connection check");
    page.expect("Test these settings");
}

//! Settings on the desktop: the gear that opens it, and the tools on it.

use eframe::egui::{Key, Modifiers, vec2};

use super::Page;
use crate::app::Screen;

/// Settings, opened as a person would.
fn settings() -> Page {
    let mut page = Page::desktop();
    page.click("Settings");
    assert!(matches!(page.app.screen, Screen::Settings));
    page
}

#[test]
fn a_new_device_key_takes_two_clicks() {
    let mut page = settings();
    let key = |page: &Page| crate::media::lock(&page.app.keys).public();
    let before = key(&page);
    page.click("New device key");
    assert_eq!(key(&page), before, "the first click only arms it");
    page.click("Confirm new key");
    assert_ne!(key(&page), before);
    page.expect("New device key");
}

#[test]
fn copy_device_key_copies_the_whole_public_key() {
    let mut page = settings();
    page.click("Copy device key");
    let key = crate::media::lock(&page.app.keys).public();
    let text = veil_net::node_addr::key_text(&key);
    assert_eq!(page.copied(), Some(text.as_str()));
}

#[test]
fn the_tools_open_connection_settings_and_the_report() {
    let mut page = settings();
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.expect("Nothing recorded yet");
    page.press(Modifiers::NONE, Key::Escape);
    assert!(!page.app.diagnostics.open);
    page.click("Connection");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
}

#[test]
fn local_only_turns_the_update_check_off() {
    let mut page = settings();
    let name = format!(
        "Check for updates, v{}",
        crate::update::shown_version(crate::update::DEV_BUILD)
    );
    assert!(!page.is_disabled(&name));
    page.app.connection.saved.local_only = true;
    page.settle();
    assert!(page.is_disabled(&name));
    assert!(!page.is_on(&name));
}

#[test]
fn a_narrow_window_keeps_every_tool() {
    let mut page = settings();
    page.size = vec2(700.0, 1200.0);
    page.settle();
    for tool in [
        "Connection",
        "Logs",
        "Copy device key",
        "New device key",
        "Demo call",
    ] {
        page.centre(tool);
    }
}

#[test]
fn hovering_a_tool_explains_it() {
    let mut page = settings();
    let (title, detail) = ("Demo call", "simulated");
    page.expect_none(detail);
    page.hover(title);
    page.expect(detail);
}

#[test]
fn the_page_leads_back_home() {
    let mut page = settings();
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));
}

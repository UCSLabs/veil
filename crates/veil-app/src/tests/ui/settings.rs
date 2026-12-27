//! Settings, on the desktop and the phone: the gear that opens it, and the rows on it.

use eframe::egui::{Key, Modifiers, vec2};

use super::{Folder, Page};
use crate::app::Screen;

/// Settings, opened as a person would, in a window that shows all of it.
fn opened(mut page: Page) -> Page {
    page.size.y = 1500.0;
    page.settle();
    page.click("Settings");
    assert!(matches!(page.app.screen, Screen::Settings));
    page
}

fn settings() -> Page {
    opened(Page::desktop())
}

#[test]
fn a_new_device_key_takes_two_clicks() {
    let mut page = settings();
    let key = |page: &Page| crate::media::lock(&page.app.keys).public();
    let before = key(&page);
    page.click("New device key");
    assert_eq!(key(&page), before, "the first click only arms it");
    page.expect("people who verified you see a new device");
    page.click("Confirm new key");
    assert_ne!(key(&page), before);
    page.expect("New device key");
}

#[test]
fn leaving_settings_disarms_the_new_key() {
    let mut page = settings();
    page.click("New device key");
    page.click("Home");
    page.click("Settings");
    page.expect_none("Confirm new key");
    page.expect("New device key");
}

#[test]
fn copy_device_key_copies_the_whole_public_key_and_shows_none_of_it() {
    for mut page in [settings(), opened(Page::phone())] {
        page.click("Copy device key");
        let key = crate::media::lock(&page.app.keys).public();
        let text = veil_net::node_addr::key_text(&key);
        assert_eq!(page.copied(), Some(text.as_str()));
        page.expect("Copied");
        page.expect_none(&text);
    }
}

#[test]
fn the_tools_open_connection_settings_and_the_report() {
    let mut page = settings();
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.expect("Nothing recorded yet");
    page.press(Modifiers::NONE, Key::Escape);
    assert!(!page.app.diagnostics.open);
    page.click("Connection, Default · Internet + local");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
}

#[test]
fn a_setup_named_with_one_of_veils_own_words_keeps_its_name() {
    let mut page = settings();
    let store = &mut page.app.connection;
    let settings = crate::connection::Settings::default();
    assert!(store.save_setup(None, "Home", settings).is_ok());
    let connection = |ui: &eframe::egui::Ui| crate::screens::connection::in_use(ui, store);
    crate::i18n::set_current(crate::i18n::Lang::He);
    let mut shown = String::new();
    let _ = page
        .ctx
        .run_ui(Default::default(), |ui| shown = connection(ui));
    crate::i18n::set_current(crate::i18n::Lang::En);
    assert!(shown.starts_with("Home · "), "{shown}");
}

#[test]
fn local_only_turns_the_update_check_off_and_says_so() {
    let mut page = settings();
    let name = "Check for updates";
    let off = "Check for updates, Off while Local only is on.";
    assert!(!page.is_disabled(name));
    page.app.connection.saved.local_only = true;
    page.settle();
    assert!(page.is_disabled(off));
    assert!(!page.is_on(off));
}

#[test]
fn the_sound_switches_are_the_ones_calls_use() {
    let mut page = settings();
    let before = (
        page.app.media.noise_suppression(),
        page.app.media.cancel_echo(),
        page.app.media.auto_gain(),
        page.app.lobby_alerts,
    );
    for name in [
        "Noise suppression",
        "Cancel echo",
        "Auto volume",
        "Lobby alerts",
    ] {
        page.click(name);
    }
    assert_eq!(page.app.media.noise_suppression(), !before.0);
    assert_eq!(page.app.media.cancel_echo(), !before.1);
    assert_eq!(page.app.media.auto_gain(), !before.2);
    assert_eq!(page.app.lobby_alerts, !before.3);
}

#[test]
fn a_language_is_chosen_from_the_list() {
    let folder = Folder::new("settings-language");
    let mut page = opened(Page::desktop_in(&folder));
    page.app.language = Some(String::from("en"));
    page.settle();
    page.click("Language, English");
    page.click("System default");
    assert_eq!(page.app.language, None);
    crate::i18n::set_current(crate::i18n::Lang::En);
}

#[test]
fn a_narrow_window_keeps_every_tool() {
    let mut page = settings();
    page.size = vec2(420.0, 1500.0);
    page.settle();
    for tool in [
        "Connection, Default · Internet + local",
        "Logs, Open folder",
        "Copy device key",
        "New device key",
        "Demo call",
    ] {
        page.centre(tool);
    }
}

#[test]
fn the_phone_has_its_rows_in_reach_and_none_that_cannot_work_there() {
    let page = opened(Page::phone());
    for row in [
        "Connection, Default",
        "Connection report",
        "Lobby alerts",
        "Noise suppression",
        "Copy device key",
    ] {
        let bounds = page.node(row).and_then(|node| node.bounds());
        assert!(bounds.is_some_and(|b| b.y1 - b.y0 >= 44.0), "{row}");
        assert!(bounds.is_some_and(|b| b.x1 <= 412.0), "{row}");
    }
    for desktop in ["Logs", "Check for updates", "New device key"] {
        page.expect_none(desktop);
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
fn the_smallest_window_shows_every_setting_without_scrolling() {
    let mut page = settings();
    page.size = vec2(880.0, 600.0);
    page.settle();
    let at = |name: &str| page.rect(name);
    assert!(at("Copy device key").left() > at("Lobby alerts").right());
    for last in ["Auto volume", "Check for updates"] {
        assert!(at(last).bottom() <= 600.0, "{last}");
    }
}

#[test]
fn the_page_leads_back_home() {
    let mut page = settings();
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));
}

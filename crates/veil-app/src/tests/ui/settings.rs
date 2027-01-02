//! Settings, on the desktop and the phone: the gear that opens it, and the rows on it.

use eframe::egui::{Key, Modifiers, PointerButton, vec2};

use super::Page;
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
fn going_to_connection_disarms_the_new_key_too() {
    let mut page = settings();
    page.click("New device key");
    page.click("Connection, Default · Internet + local");
    page.click("Settings");
    page.expect("New device key");
    page.expect_none("Confirm new key");
}

#[test]
fn the_new_keys_second_press_is_where_the_first_was() {
    let mut page = settings();
    let key = |page: &Page| crate::media::lock(&page.app.keys).public();
    let before = key(&page);
    focus(&mut page, "New device key");
    page.press(Modifiers::NONE, Key::Enter);
    assert_eq!(page.focused().as_deref(), Some("Confirm new key"));
    page.press(Modifiers::NONE, Key::Enter);
    assert_ne!(key(&page), before);
}

#[test]
fn the_reports_actions_stay_in_view_with_both_sources() {
    let mut page = settings();
    page.size = vec2(880.0, 600.0);
    page.app.diagnostics.call = Some(crate::diagnostics::tests::example());
    page.app.diagnostics.check = Some(crate::diagnostics::tests::example());
    page.settle();
    page.click("Connection report");
    let copy = page.rect("Copy report");
    assert!(copy.bottom() <= 600.0 - 24.0 - 24.0, "{copy:?}");
    let title = page.heading("Connection report");
    assert!(title.top() >= 0.0 && title.bottom() < copy.top(), "{title:?}");
    // Not cut off by the dialog's own scrolling: a press near its lower edge works.
    page.click_at(
        copy.center_bottom() - vec2(0.0, 2.0),
        PointerButton::Primary,
    );
    assert!(page.copied().is_some());
}

#[test]
fn the_reports_text_is_open_again_when_its_source_changes() {
    let mut page = settings();
    page.app.diagnostics.call = Some(crate::diagnostics::tests::example());
    page.app.diagnostics.check = Some(crate::diagnostics::tests::example());
    page.size.y = 2_400.0;
    page.settle();
    page.click("Connection report");
    // The row, and the text under it while it is open.
    let parts = |page: &Page| page.places("Report text").len();
    assert_eq!(parts(&page), 2);
    page.click("Report text");
    assert_eq!(parts(&page), 1);
    page.click("Connection report, Check");
    assert_eq!(parts(&page), 2);
}

#[test]
fn homes_error_waits_there_while_settings_are_open() {
    let mut page = Page::desktop();
    page.app.home_error = Some(String::from("This invite link does not work."));
    page.settle();
    page.click("Settings");
    page.expect_none("This invite link does not work.");
    page.click("Home");
    page.expect("This invite link does not work.");
}

#[test]
fn a_tools_problem_is_shown_here_and_not_on_home() {
    let mut page = settings();
    page.click("Home");
    page.app.log_opener.pretend_failed("Cannot open the log folder.");
    page.settle();
    page.expect_none("Cannot open the log folder.");
    page.click("Settings");
    page.expect("Cannot open the log folder.");
    page.click("Home");
    page.expect_none("Cannot open the log folder.");
}

#[test]
fn the_demo_call_asks_for_a_name_here() {
    let mut page = settings();
    page.app.name.clear();
    page.click("Demo call");
    page.expect("Enter your name on Home first.");
    assert!(matches!(page.app.screen, Screen::Settings));
    assert!(!page.app.demo && page.app.home_error.is_none());
    page.app.name = String::from("Ana");
    page.click("Demo call");
    assert!(page.app.demo && page.app.settings_error.is_none());
    assert!(!matches!(page.app.screen, Screen::Settings));
}

#[test]
fn the_keyboard_opens_the_new_keys_explanation() {
    let mut page = settings();
    page.expect_none("people who verified you see a new device");
    focus(&mut page, "New device key");
    page.expect("people who verified you see a new device");
}

/// Moves the keyboard to `name`.
fn focus(page: &mut Page, name: &str) {
    for _ in 0..60 {
        if page.focused().as_deref() == Some(name) {
            return;
        }
        page.press(Modifiers::NONE, Key::Tab);
    }
    panic!("the keyboard does not reach {name}");
}

#[test]
fn a_new_source_opens_the_report_at_its_top() {
    let mut page = settings();
    page.size = vec2(880.0, 600.0);
    page.app.diagnostics.call = Some(crate::diagnostics::tests::example());
    page.app.diagnostics.check = Some(crate::diagnostics::tests::example());
    page.settle();
    page.click("Connection report");
    // Where the row stands. Once scrolled away it may not be on the page at all.
    let at = |page: &Page| {
        let row = page.node("IP addresses and ports");
        row.and_then(|node| node.bounds()).map(|bounds| bounds.y0)
    };
    let top = at(&page);
    assert!(top.is_some());
    for _ in 0..5 {
        page.scroll_at(eframe::egui::pos2(440.0, 300.0));
    }
    assert_ne!(at(&page), top, "the rows scrolled");
    page.click("Connection report, Check");
    assert_eq!(at(&page), top);
}

#[test]
fn the_pointers_explanation_goes_before_the_keyboards() {
    let mut page = settings();
    let (noise, echo) = ("from your microphone", "hearing themselves");
    focus(&mut page, "Noise suppression");
    page.expect(noise);
    // In the very frame that the pointer arrives, though the keyboard's part is drawn first.
    let at = page.centre("Cancel echo");
    page.frame(vec![eframe::egui::Event::PointerMoved(at)]);
    page.expect_none(noise);
    page.hover("Cancel echo");
    page.expect(echo);
    page.expect_none(noise);
    page.frame(vec![eframe::egui::Event::PointerGone]);
    page.settle();
    page.expect(noise);
    page.expect_none(echo);
}

#[test]
fn the_phones_settings_lead_to_connection_and_back() {
    let mut page = opened(Page::phone());
    page.click("Connection, Default");
    page.expect("Connection check");
    page.click("Settings");
    page.expect("Copy device key");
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
fn local_only_turns_the_update_check_off_and_says_so() {
    let mut page = settings();
    let name = "Check for updates, GitHub sees your IP address.";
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
    for last in ["Auto volume", "Check for updates, GitHub sees your IP address."] {
        assert!(at(last).bottom() <= 600.0, "{last}");
    }
}

#[test]
fn the_page_leads_back_home() {
    let mut page = settings();
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn opening_settings_stops_a_search_for_nearby_calls() {
    for mut page in [Page::desktop(), Page::phone()] {
        page.app.nearby.pretend_searching();
        assert!(page.app.nearby.listening());
        crate::screens::settings::open(&mut page.app);
        assert!(!page.app.nearby.listening());
    }
}

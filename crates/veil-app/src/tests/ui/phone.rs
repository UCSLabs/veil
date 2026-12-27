//! The phone's Home, pre-join and end screens.

use std::time::Duration;

use eframe::egui::PointerButton;
use veil_media::{Blur, Filter};

use super::Page;
use super::home::invite_link;
use crate::app::Screen;
use crate::data_use::DataUse;

fn pre_join(host: bool) -> Page {
    let mut page = Page::phone();
    page.app.screen = Screen::PreJoin { host };
    page.settle();
    page
}

#[test]
fn home_asks_for_a_name_before_a_call() {
    let mut page = Page::phone();
    page.expect("VEIL");
    page.app.name.clear();
    page.click("Start a call");
    page.expect("Enter your name first.");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn join_wakes_up_once_there_is_a_link() {
    let mut page = Page::phone();
    assert!(page.is_disabled("Join"));
    page.app.invite = String::from("veil:nonsense");
    page.settle();
    page.click("Join");
    page.expect("Check the invitation:");
    page.app.invite = invite_link();
    page.settle();
    page.click("Join");
    assert!(page.app.joining.is_some());
    page.expect("Join a call");
}

#[test]
fn the_connection_chip_names_the_route_and_opens_the_report() {
    let mut page = Page::phone();
    page.click("Online");
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.app.diagnostics.open = false;
    page.app.connection.saved.local_only = true;
    page.settle();
    page.click("Local only");
    page.click("Connection settings");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
}

#[test]
fn pre_join_mirrors_the_camera_and_goes_back() {
    let mut page = pre_join(true);
    page.expect("Start call");
    let before = page.app.media.mirror();
    page.click(if before { "Mirrored" } else { "Mirror" });
    assert_eq!(page.app.media.mirror(), !before);
    page.expect(if before { "Mirror" } else { "Mirrored" });
    page.click("Back");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn pre_join_sets_data_use_from_one_menu() {
    let mut page = pre_join(false);
    page.click("Auto data");
    page.click(DataUse::AudioOnly.label());
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    page.expect("Audio only");
}

#[test]
fn pre_join_picks_a_filter_and_blur() {
    let mut page = pre_join(false);
    page.click("None");
    page.click("Cool");
    assert_eq!(page.app.media.filter(), Filter::Cool);
    page.click("Off");
    page.click("Light");
    assert_eq!(page.app.media.blur(), Blur::Light);
    page.expect_none("Black & white");
}

#[test]
fn conflicting_settings_block_the_join_and_say_why() {
    let mut page = Page::phone();
    page.app.connection.saved.local_only = true;
    page.app.connection.saved.hide_address = true;
    page.app.screen = Screen::PreJoin { host: false };
    page.settle();
    page.expect_none("Join now");
    let why = page.app.connection.config().conflict();
    page.expect(why.expect("a conflict"));
}

#[test]
fn the_end_screen_says_why_and_leads_home() {
    let mut page = Page::phone();
    page.app.screen = Screen::Ended {
        title: "Team call".into(),
        lasted: Duration::from_secs(3_725),
        reason: "The host removed you".into(),
    };
    page.settle();
    page.expect("Call ended");
    page.expect("The host removed you");
    page.expect("Team call · 1:02:05");
    page.click("Back to home");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn a_tap_outside_a_menu_closes_it() {
    let mut page = Page::phone();
    page.click("Online");
    page.expect("Connection settings");
    page.click_at(eframe::egui::pos2(30.0, 700.0), PointerButton::Primary);
    page.expect_none("Connection settings");
}

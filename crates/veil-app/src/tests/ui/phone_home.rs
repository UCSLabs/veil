//! The phone's Home: your name, the link and the connection chip.

use eframe::egui::PointerButton;

use super::Page;
use super::home::invite_link;
use crate::app::Screen;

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
fn a_tap_outside_a_menu_closes_it() {
    let mut page = Page::phone();
    page.click("Online");
    page.expect("Connection settings");
    page.click_at(eframe::egui::pos2(30.0, 700.0), PointerButton::Primary);
    page.expect_none("Connection settings");
}

//! The phone's Home: your name, the link and the connection chip.

use eframe::egui::PointerButton;

use super::Page;
use super::home::invite_link;
use crate::app::Screen;

#[test]
fn home_asks_for_a_name_before_a_call() {
    let mut page = Page::phone();
    page.expect("Jo");
    page.click("Edit name");
    page.app.name.clear();
    page.settle();
    page.click("New call");
    page.expect("Enter your name first.");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn the_first_run_leads_to_home() {
    let mut page = Page::phone();
    page.app.name.clear();
    page.settle();
    page.expect("Welcome to Veil");
    page.click("Continue");
    page.expect("Enter your name first.");
    page.type_text("Sam");
    page.click("Continue");
    page.centre("New call");
}

#[test]
fn join_wakes_up_once_there_is_a_link() {
    let mut page = Page::phone();
    // Until then the button in the field pastes one.
    page.centre("Paste");
    page.expect_none("Join");
    page.app.invite = String::from("veil:nonsense");
    page.settle();
    page.click("Join");
    page.expect("This invite link does not work");
    page.app.invite = invite_link();
    page.settle();
    page.click("Join");
    assert!(page.app.joining.is_some());
    page.expect("Join a call");
}

#[test]
fn pasting_after_a_refusal_brings_join_back() {
    let mut page = Page::phone();
    page.app.invite = String::from("veil:nonsense");
    page.settle();
    page.click("Join");
    page.expect("This invite link does not work");
    // The clipboard may hold the same link, and there is none at all in a test.
    page.click("Paste");
    page.expect_none("This invite link does not work");
    page.click("Join");
    page.expect("This invite link does not work");
}

#[test]
fn the_connection_chip_names_the_route_and_opens_the_report() {
    let mut page = Page::phone();
    page.click("Default · Internet + local");
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.app.diagnostics.open = false;
    page.app.connection.saved.local_only = true;
    page.settle();
    page.click("Default · Local only");
    page.click("Manage connections");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
}

#[test]
fn a_tap_outside_the_sheet_closes_it() {
    let mut page = Page::phone();
    page.click("Default · Internet + local");
    page.expect("Manage connections");
    page.click_at(eframe::egui::pos2(30.0, 300.0), PointerButton::Primary);
    page.expect_none("Manage connections");
}

#[test]
fn every_control_is_large_enough_to_touch() {
    let page = Page::phone();
    let controls = [
        "Settings",
        "Default · Internet + local",
        "Edit name",
        "New call",
    ];
    for name in controls {
        let bounds = page.node(name).and_then(|node| node.bounds());
        let bounds = bounds.unwrap_or_else(|| panic!("no control named {name:?}"));
        assert!(bounds.x1 - bounds.x0 >= 44.0, "{name}: {bounds:?}");
        assert!(bounds.y1 - bounds.y0 >= 44.0, "{name}: {bounds:?}");
    }
}

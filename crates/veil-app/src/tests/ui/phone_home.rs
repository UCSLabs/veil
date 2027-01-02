//! The phone's Home: your name, the link and the connection chip.

use eframe::egui::{PointerButton, pos2, vec2};

use super::Page;
use super::home::invite_link;
use crate::app::Screen;
use crate::connection::Settings;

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
    page.click_at(pos2(30.0, 300.0), PointerButton::Primary);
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

#[test]
fn the_link_of_the_last_call_does_not_block_a_new_one() {
    let mut page = Page::phone();
    page.expect_none("Paste another link");
    page.app.invite = invite_link();
    page.settle();
    page.centre("Join");
    page.click("Paste another link");
    assert!(page.app.joining.is_none(), "it pastes and does not join");
    assert!(matches!(page.app.screen, Screen::Home));
    // Only Android has a clipboard to paste from, so the new link is put there by hand.
    page.app.invite = invite_link();
    page.settle();
    page.click("Join");
    assert!(page.app.joining.is_some());
    assert!(matches!(page.app.screen, Screen::PreJoin { host: false }));
}

#[test]
fn the_name_is_typed_above_the_keyboard_on_a_small_phone() {
    let mut page = Page::phone();
    page.size = vec2(360.0, 640.0);
    page.settle();
    page.click("Edit name");
    // What a keyboard leaves. `centre` fails for anything outside it.
    page.size.y = 640.0 - 260.0;
    page.settle();
    page.centre("Your name");
    page.click("New call");
    assert!(matches!(page.app.screen, Screen::PreJoin { host: true }));
}

#[test]
fn nothing_scrolls_under_the_corners() {
    for mut page in [Page::phone(), Page::desktop()] {
        page.size.y = 420.0;
        page.settle();
        let corner = page.rect("Settings");
        let name = |page: &Page| page.node("Edit name").and_then(|node| node.bounds());
        let before = name(&page).expect("the pencil").y0;
        page.scroll_at(pos2(page.size.x / 2.0, corner.bottom() + 20.0));
        let after = name(&page).expect("the pencil").y0;
        assert!(after < before, "the page scrolls: {before} to {after}");
        assert_eq!(page.rect("Settings"), corner);
        page.click("Settings");
        assert!(matches!(page.app.screen, Screen::Settings));
    }
}

#[test]
fn a_long_setup_name_does_not_hide_that_something_is_wrong() {
    for mut page in [Page::phone(), Page::desktop()] {
        let name = "The quite remarkably long office name xx";
        let store = &mut page.app.connection;
        assert!(store.save_setup(None, name, Settings::default()).is_ok());
        store.problem = Some("Nothing was saved.".into());
        page.settle();
        // What is left of the chip's line once it is cut to its room.
        let chip = |line: &&String| line.starts_with("Check settings");
        let chip = page.visible.iter().find(chip);
        assert!(chip.is_some_and(|line| line.ends_with('…')), "{chip:?}");
    }
}

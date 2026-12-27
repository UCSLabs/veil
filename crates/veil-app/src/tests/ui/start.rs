//! The desktop pre-join screen: the title, the dock, the host's questions and the demo.

use eframe::egui::{Key, Modifiers, vec2};

use super::Page;
use crate::app::Screen;
use crate::model::CallStatus;

fn pre_join(host: bool) -> Page {
    let mut page = Page::desktop();
    page.app.screen = Screen::PreJoin { host };
    page.settle();
    page
}

#[test]
fn the_demo_goes_from_home_to_a_simulated_call() {
    let mut page = Page::desktop();
    page.click("Demo call");
    page.expect("Try a demo call");
    page.expect("Other people are simulated.");
    page.click("Start call");
    let view = page.view();
    assert!(view.call.demo && view.call.is_host);
    let you = view.call.you().expect("you");
    assert!(you.muted && !you.camera, "as chosen before joining");
    page.expect("Demo: other people are simulated.");
}

#[test]
fn back_and_escape_return_home() {
    let mut page = pre_join(false);
    page.expect("The host lets you in.");
    page.click("Back");
    assert!(matches!(page.app.screen, Screen::Home));

    let mut page = pre_join(false);
    page.press(Modifiers::NONE, Key::Escape);
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn escape_closes_the_report_before_it_leaves_the_page() {
    let mut page = pre_join(false);
    page.app.diagnostics.open();
    page.settle();
    page.press(Modifiers::NONE, Key::Escape);
    assert!(!page.app.diagnostics.open);
    assert!(matches!(page.app.screen, Screen::PreJoin { .. }));
}

#[test]
fn a_host_is_asked_once_about_the_router() {
    for (answer, opens) in [("Allow", true), ("Not now", false)] {
        let mut page = pre_join(true);
        page.size = vec2(1280.0, 1300.0);
        page.settle();
        page.expect("Open a port on your router?");
        page.click(answer);
        let saved = &page.app.connection.saved;
        assert!(saved.asked_open_port);
        assert_eq!(saved.open_port, opens, "{answer}");
        page.expect_none("Open a port on your router?");
    }
}

#[test]
fn a_local_only_host_is_not_asked_about_the_router() {
    let mut page = Page::desktop();
    page.app.connection.saved.local_only = true;
    page.app.screen = Screen::PreJoin { host: true };
    page.settle();
    page.expect("You let people in from the lobby.");
    page.expect_none("Open a port on your router?");
}

#[test]
fn a_guest_sees_none_of_the_hosts_choices() {
    let page = pre_join(false);
    page.expect_none("Persistent call");
    page.expect_none("Open a port on your router?");
}

#[test]
fn the_persistent_call_switch_is_kept_for_the_call() {
    let mut page = pre_join(true);
    assert!(!page.is_on("Persistent call"));
    page.click("Persistent call");
    assert!(page.is_on("Persistent call") && page.app.persistent_call);
}

#[test]
fn joining_with_no_link_goes_home_and_says_so() {
    let mut page = pre_join(false);
    page.click("Join now");
    assert!(matches!(page.app.screen, Screen::Home));
    page.expect("Paste the invite link you were sent.");
}

#[test]
fn a_narrow_window_moves_start_under_the_dock() {
    let mut page = pre_join(false);
    let wide = page.centre("Join now").y - page.centre("Effects").y;
    assert!(wide.abs() < 2.0, "one row");
    page.size = vec2(480.0, 900.0);
    page.settle();
    assert!(page.centre("Join now").y > page.centre("Effects").y + 40.0);
}

#[test]
fn leaving_the_demo_says_you_left() {
    let mut page = Page::desktop();
    page.app.demo = true;
    page.app.go_call(true);
    page.settle();
    page.click("Leave");
    page.expect("You left the call");
    page.expect("Weekly sync");
}

#[test]
fn a_demo_call_is_live_at_once() {
    let mut page = Page::desktop();
    page.app.demo = true;
    page.app.go_call(false);
    assert_eq!(page.view().call.status, CallStatus::Live);
    assert!(!page.view().call.is_host);
}

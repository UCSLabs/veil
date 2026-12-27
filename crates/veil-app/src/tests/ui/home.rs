//! Home and the screen after a call: starting, joining, the tools and the ways back.

use std::time::Duration;

use eframe::egui::{Key, Modifiers, vec2};
use veil_security::Identity;
use veil_security::invite::Invite;

use super::{Page, live};
use crate::app::Screen;
use crate::connection::Settings;
use crate::model::CallStatus;

/// A full invite link that works for the next hour.
pub fn invite_link() -> String {
    let host = Identity::generate();
    let expires = crate::screens::invite::now_unix() + 3_600;
    Invite::new(
        &host,
        vec!["192.0.2.7:7710".into()],
        None,
        expires,
        &mut getrandom::rand_core::UnwrapErr(getrandom::SysRng),
    )
    .expect("invite")
    .to_link(&host)
    .expect("link")
}

#[test]
fn a_call_needs_a_name_first() {
    let mut page = Page::desktop();
    page.app.name = String::from("  ");
    page.click("New call");
    page.expect("Enter your name first.");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn joining_without_a_link_says_what_to_paste() {
    let mut page = Page::desktop();
    page.click("Join");
    page.expect("Paste the invite link you were sent.");
    assert!(page.app.joining.is_none());
}

#[test]
fn a_broken_link_is_refused_where_it_was_pasted() {
    let mut page = Page::desktop();
    page.app.invite = String::from("veil:not-an-invite");
    page.click("Join");
    page.expect("This invite link does not work");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn a_good_link_opens_pre_join_as_a_guest() {
    let mut page = Page::desktop();
    page.app.invite = format!("  {} ", invite_link());
    page.click("Join");
    assert!(page.app.joining.is_some() && !page.app.demo);
    assert!(matches!(page.app.screen, Screen::PreJoin { host: false }));
    page.expect("Join a call");
}

#[test]
fn a_new_device_key_takes_two_clicks() {
    let mut page = Page::desktop();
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
    let mut page = Page::desktop();
    page.click("Copy device key");
    let key = crate::media::lock(&page.app.keys).public();
    let text = veil_net::node_addr::key_text(&key);
    assert_eq!(page.copied(), Some(text.as_str()));
}

#[test]
fn the_tools_open_connection_settings_and_the_report() {
    let mut page = Page::desktop();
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
    let mut page = Page::desktop();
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
    let mut page = Page::desktop();
    page.size = vec2(700.0, 1200.0);
    page.settle();
    page.expect_none("Manage connections");
    page.click("Your setup");
    for tool in [
        "New call",
        "Connection",
        "Logs",
        "Copy device key",
        "New device key",
        "Demo call",
        "Manage connections",
    ] {
        page.centre(tool);
    }
}

#[test]
fn hovering_a_tool_explains_it_beside_the_form() {
    let mut page = Page::desktop();
    let (title, detail) = ("Demo call", "simulated");
    page.hover(title);
    page.expect(detail);
}

#[test]
fn home_switches_to_another_saved_setup() {
    let mut page = Page::desktop();
    let default = page.app.connection.active_id();
    let work = Settings {
        local_only: true,
        ..Settings::default()
    };
    let store = &mut page.app.connection;
    assert!(store.save_setup(None, "Work", work).is_ok());
    let work = store.active_id();
    assert!(store.activate(default).is_ok());
    page.settle();
    page.expect("Internet + local");
    page.click("Default");
    page.click("Work");
    assert_eq!(page.app.connection.active_id(), work);
    page.expect("Local only");
}

#[test]
fn manage_connections_opens_the_settings() {
    let mut page = Page::desktop();
    page.click("Manage connections");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
}

#[test]
fn when_the_host_ends_the_call_you_see_why_and_how_long() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.started -= Duration::from_secs(65);
    call.status = CallStatus::Ended("The host ended the call".into());
    page.show_call(call);
    page.expect("The host ended the call");
    // The seconds come from the real clock (`clock` has its own test).
    page.expect("Team call · 01:");
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.press(Modifiers::NONE, Key::Escape);
    page.click("Back to home");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn the_report_shortcut_works_on_any_screen() {
    let mut page = Page::desktop();
    page.press(
        crate::shortcuts::REPORT.modifiers,
        crate::shortcuts::REPORT.logical_key,
    );
    assert!(page.app.diagnostics.open);
}

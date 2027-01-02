//! Home on the desktop: starting, joining and your setup.

use eframe::egui::{Key, Modifiers, vec2};
use veil_security::Identity;
use veil_security::invite::Invite;

use super::{Folder, Page};
use crate::app::{Screen, VeilApp};
use crate::connection::Settings;

/// A full invite link that works for the next hour.
pub fn invite_link() -> String {
    link_until(crate::screens::invite::now_unix() + 3_600)
}

/// A full invite link that works until `expires`.
fn link_until(expires: u64) -> String {
    let host = Identity::generate();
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
    page.click("Edit name");
    page.app.name = String::from("  ");
    page.settle();
    page.click("New call");
    page.expect("Enter your name first.");
    assert!(matches!(page.app.screen, Screen::Home));
    // The name has the keyboard again.
    page.type_text("Sam");
    page.expect_none("Enter your name first.");
    assert!(page.app.name.contains("Sam"));
}

#[test]
fn without_a_name_the_first_run_asks_for_one() {
    let mut page = Page::desktop();
    page.app.name.clear();
    page.settle();
    page.expect("Welcome to Veil");
    page.expect_none("New call");
    page.click("Continue");
    page.expect("Enter your name first.");
    // The name has the keyboard already, and typing takes the message away.
    page.type_text("Sam");
    page.expect_none("Enter your name first.");
    page.expect("Welcome to Veil");
    page.press(Modifiers::NONE, Key::Enter);
    page.expect("New call");
    assert_eq!(page.app.name, "Sam");
}

/// What `folder` holds when Veil next starts: the name, and whether it was confirmed.
fn next_start(folder: &Folder) -> (String, bool) {
    let app = VeilApp::open(&Default::default(), Some(folder.0.clone()), None, false);
    (app.name.clone(), app.named)
}

#[test]
fn the_computers_name_for_you_is_asked_about_once() {
    let folder = Folder::new("home-first-run");
    let computers = ["USERNAME", "USER"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|name| !name.trim().is_empty())
        .expect("this computer has a name for you");
    let mut page = Page::first_start_in(&folder);
    page.expect("Welcome to Veil");
    assert_eq!(page.app.name, computers);
    page.expect(&computers);
    page.expect_none("New call");
    page.click("Continue");
    page.expect("New call");
    drop(page);
    assert_eq!(next_start(&folder), (computers, true));
}

#[test]
fn clearing_the_name_to_retype_it_keeps_the_confirmed_one() {
    let folder = Folder::new("home-cleared-name");
    let mut page = Page::first_start_in(&folder);
    page.app.name = String::from("Sam");
    page.click("Continue");
    drop(page);
    let mut page = Page::first_start_in(&folder);
    page.click("Edit name");
    page.app.name.clear();
    page.settle();
    drop(page);
    assert_eq!(next_start(&folder), (String::from("Sam"), true));
}

#[test]
fn a_name_that_was_not_confirmed_is_asked_about_again() {
    let folder = Folder::new("home-not-confirmed");
    let mut page = Page::first_start_in(&folder);
    page.type_text("e");
    drop(page);
    assert!(!next_start(&folder).1);
}

#[test]
fn starting_the_demo_confirms_the_name() {
    let mut page = Page::desktop();
    page.app.named = false;
    page.settle();
    page.click("Try a demo call");
    assert!(page.app.demo && page.app.named);
}

#[test]
fn a_demo_needs_a_name_too() {
    let mut page = Page::desktop();
    page.app.name.clear();
    page.settle();
    page.click("Try a demo call");
    page.expect("Enter your name first.");
    page.type_text("Sam");
    page.click("Try a demo call");
    assert!(page.app.demo);
    assert!(matches!(page.app.screen, Screen::PreJoin { host: true }));
}

#[test]
fn the_pencil_changes_the_name() {
    let mut page = Page::desktop();
    page.expect("Jo");
    page.click("Edit name");
    page.type_text("e");
    page.press(Modifiers::NONE, Key::Enter);
    assert_eq!(page.app.name, "Joe");
    page.expect("Joe");
    // One press both ends the editing and starts the call.
    page.click("Edit name");
    page.click("New call");
    assert!(matches!(page.app.screen, Screen::PreJoin { host: true }));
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
    // Another link takes the message away.
    page.app.invite = invite_link();
    page.settle();
    page.expect_none("This invite link does not work");
}

#[test]
fn an_expired_link_says_what_to_do() {
    let mut page = Page::desktop();
    page.app.invite = link_until(crate::screens::invite::now_unix() - 60);
    page.click("Join");
    page.expect("This link has expired. Ask for a new one.");
    assert!(page.app.joining.is_none());
}

#[test]
fn another_problem_is_shown_too() {
    let mut page = Page::desktop();
    page.app.home_error = Some(String::from("Cannot open the port"));
    page.settle();
    page.expect("Cannot open the port");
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
fn a_narrow_window_keeps_every_way_on() {
    let folder = Folder::new("home-narrow");
    let mut page = Page::desktop_in(&folder);
    page.size = vec2(700.0, 1200.0);
    page.settle();
    page.expect_none("Manage connections");
    for control in ["New call", "Join", "Settings"] {
        page.centre(control);
    }
    page.click("Default · Internet + local");
    page.centre("Manage connections");
}

#[test]
fn every_way_on_is_in_view_in_a_small_and_a_large_window() {
    let folder = Folder::new("home-wide");
    let mut page = Page::desktop_in(&folder);
    for size in [vec2(880.0, 600.0), vec2(1920.0, 1040.0)] {
        page.size = size;
        page.settle();
        page.centre("New call");
        page.centre("Find nearby calls");
        // The setup ends the column (LAY-01), in the middle of it.
        let chip = page.rect("Default · Internet + local");
        assert!(chip.top() > page.rect("Find nearby calls").bottom());
        assert!((chip.center().x - page.rect("New call").center().x).abs() < 1.0);
    }
}

#[test]
fn hovering_a_control_explains_it() {
    let mut page = Page::desktop();
    let (title, detail) = ("New call", "People you invite wait in the lobby");
    page.expect_none(detail);
    page.hover(title);
    page.expect(detail);
}

#[test]
fn home_switches_to_another_saved_setup() {
    let folder = Folder::new("home-setups");
    let mut page = Page::desktop_in(&folder);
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
    page.click("Default · Internet + local");
    assert!(page.is_on("Default, Always here"));
    page.click("Work, Local only");
    assert_eq!(page.app.connection.active_id(), work);
    page.expect("Work · Local only");
    page.expect_none("Manage connections");
}

#[test]
fn choosing_the_setup_in_use_tries_a_failed_save_again() {
    let folder = Folder::new("home-save-again");
    let mut page = Page::desktop_in(&folder);
    page.app.connection.problem = Some(String::from("Your settings could not be saved."));
    page.settle();
    page.click("Check settings · Default · Internet + local");
    page.click("Default, Always here");
    assert_eq!(page.app.connection.problem, None);
    page.expect_none("Check settings");
    page.centre("Default · Internet + local");
}

#[test]
fn manage_connections_opens_the_settings() {
    let folder = Folder::new("home-manage");
    let mut page = Page::desktop_in(&folder);
    page.click("Default · Internet + local");
    page.click("Manage connections");
    assert!(matches!(page.app.screen, Screen::Connection(_)));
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

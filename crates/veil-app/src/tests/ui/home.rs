//! Home on the desktop: starting, joining and your setup.

use eframe::egui::vec2;
use veil_security::Identity;
use veil_security::invite::Invite;

use super::Page;
use crate::app::Screen;
use crate::connection::Settings;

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
fn a_narrow_window_keeps_every_way_on() {
    let mut page = Page::desktop();
    page.size = vec2(700.0, 1200.0);
    page.settle();
    page.expect_none("Manage connections");
    page.click("Your setup");
    for control in ["New call", "Join", "Settings", "Manage connections"] {
        page.centre(control);
    }
}

#[test]
fn hovering_a_control_explains_it_beside_the_form() {
    let mut page = Page::desktop();
    let (title, detail) = ("New call", "People you invite wait in the lobby");
    page.expect_none(detail);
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
    page.expect("Default");
    page.click("Your setup");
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
fn the_report_shortcut_works_on_any_screen() {
    let mut page = Page::desktop();
    page.press(
        crate::shortcuts::REPORT.modifiers,
        crate::shortcuts::REPORT.logical_key,
    );
    assert!(page.app.diagnostics.open);
}

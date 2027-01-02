//! Nearby calls on Home. A real search opens a socket, so no test here starts one: the calls
//! and the invitation are put in as if a search had found them.

use eframe::egui::{Key, Modifiers};
use veil_net::nearby::Found;
use veil_security::PublicId;
use veil_security::short_invite::InviteLink;

use super::Page;
use super::home::invite_link;
use crate::app::Screen;

const FORMS: [fn() -> Page; 2] = [Page::desktop, Page::phone];
const NOT_VERIFIED: &str = "You have not verified this host";

fn found() -> Found {
    Found {
        key: PublicId([0xa1; 32]),
        addr: "192.0.2.7:7710".parse().expect("address"),
    }
}

/// Home as it is once the host has sent its invitation. Gives the host's key too.
fn answered(open: fn() -> Page) -> (Page, PublicId) {
    let mut page = open();
    let link = InviteLink::parse(&invite_link(), crate::screens::invite::now_unix());
    let Ok(InviteLink::Full(invite)) = link else {
        panic!("not a full invite");
    };
    let host = invite.host;
    page.app.nearby.pretend_answer(found(), invite);
    page.settle();
    (page, host)
}

#[test]
fn nothing_searches_until_you_ask() {
    for open in FORMS {
        let page = open();
        page.centre("Find nearby calls");
        page.expect_none("Searching");
        page.expect_none("Nearby calls are unverified");
    }
}

#[test]
fn a_found_call_asks_for_the_hosts_code() {
    for open in FORMS {
        let mut page = open();
        page.app.nearby.pretend_found(&[found()]);
        page.settle();
        page.expect("Nearby calls are unverified. The host still admits you.");
        page.click("Call a1a1a1a1");
        page.expect("Type the code on the host's screen.");
        assert!(page.is_disabled("Get invite"));
        // No click first: the boxes have the keyboard.
        page.type_text("12x3 45");
        assert!(page.is_disabled("Get invite"), "five digits are not a code");
        page.type_text("6");
        assert!(!page.is_disabled("Get invite"));
        page.press(Modifiers::NONE, Key::Backspace);
        assert!(page.is_disabled("Get invite"));
        page.click("Cancel");
        page.expect_none("Get invite");
        page.click("Stop");
        page.centre("Find nearby calls");
    }
}

#[test]
fn an_unverified_host_is_named_as_such_before_anything_is_joined() {
    for open in FORMS {
        let (mut page, _) = answered(open);
        page.expect(NOT_VERIFIED);
        page.expect("Anyone on this network can announce a call.");
        page.expect("Call a1a1a1a1");
        assert!(page.app.joining.is_none(), "only an answer joins");
        page.press(Modifiers::NONE, Key::Escape);
        page.expect_none(NOT_VERIFIED);
        assert!(page.app.joining.is_none() && matches!(page.app.screen, Screen::Home));

        let (mut page, _) = answered(open);
        page.click("Continue");
        assert!(page.app.joining.is_some());
        assert!(matches!(page.app.screen, Screen::PreJoin { host: false }));
    }
}

#[test]
fn a_host_you_verified_before_is_named_as_such() {
    let (mut page, host) = answered(Page::desktop);
    page.expect(NOT_VERIFIED);
    crate::media::lock(&page.app.keys).set_verified(host, true);
    page.settle();
    page.expect("Verified host");
    page.expect_none(NOT_VERIFIED);
}

//! Joining and invites on the desktop and the phone: the waits, the links, the QR code and how
//! guests reach a host.

use eframe::egui::pos2;

use super::{Page, hosting, live, on_phone};
use crate::model::{Action, CallStatus, Reachable, RouterPort, WayIn};

#[test]
fn each_state_before_live_says_what_you_are_waiting_for() {
    for (status, text) in [
        (CallStatus::Connecting, "Reaching the host."),
        (CallStatus::Lobby, "Waiting for the host to let you in."),
        (CallStatus::Reconnecting, "Reconnecting to the host"),
        (CallStatus::Live, "Connecting to the others"),
    ] {
        let mut page = Page::desktop();
        let mut call = live(false, &[]);
        call.status = status;
        page.show_call(call);
        page.expect(text);
    }
}

#[test]
fn a_host_alone_gets_the_invite_on_the_stage() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.nearby_code = String::from("123 456");
    page.show_call(call);
    page.expect("Waiting for others to join");
    page.expect("Nearby code 123 456");
    page.click("Copy link");
    assert_eq!(page.copied(), Some("veil:short"));
    page.expect("Invite link copied. It lets one person in.");
}

#[test]
fn copying_before_the_link_is_ready_copies_nothing() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.invite.clear();
    page.show_call(call);
    page.click("Copy link");
    assert_eq!(page.copied(), None);
    page.expect("The invite link is not ready yet.");
}

#[test]
fn a_used_link_is_announced_once() {
    let mut page = Page::desktop();
    let mut call = live(true, &["Ana"]);
    call.invites_used = 1;
    page.show_call(call);
    page.expect(crate::screens::invite::USED);
    assert_eq!(page.view().call.invites_told, 1);
}

#[test]
fn the_invite_card_warns_when_guests_outside_cannot_join() {
    let guide = || Some(String::from("Forward port 7710."));
    for (way_in, text) in [
        (WayIn::Checking, "Checking how guests can reach you"),
        (
            WayIn::NoneFound(guide()),
            "Guests outside your network can't join yet. Your router did not open a port.",
        ),
        (WayIn::NoneFound(None), "Veil is not set to open a port"),
        (
            WayIn::Ipv6Only {
                confirmed: true,
                guide: guide(),
            },
            "Only guests with IPv6 can join.",
        ),
        (
            WayIn::Ipv6Only {
                confirmed: false,
                guide: None,
            },
            "Only guests with IPv6 may join.",
        ),
    ] {
        let mut page = Page::desktop();
        let mut call = live(true, &[]);
        call.way_in = way_in;
        page.show_call(call);
        page.expect(text);
    }
}

#[test]
fn a_reachable_host_gets_no_warning() {
    for way_in in [WayIn::Confirmed, WayIn::NotNeeded] {
        let mut page = Page::desktop();
        let mut call = live(true, &[]);
        call.way_in = way_in;
        page.show_call(call);
        page.expect_none("Only guests");
        page.expect_none("can't join yet");
    }
}

#[test]
fn the_qr_code_holds_the_full_invite_and_closes() {
    let mut page = Page::desktop();
    page.show_call(live(true, &[]));
    page.click("QR code");
    // The dialog may be shorter than its column; this puts the button in view.
    page.scroll_at(pos2(640.0, 500.0));
    page.click("Copy invite");
    assert_eq!(page.copied(), Some("veil:full-invite"));
    page.click("Close (Esc)");
    page.expect_none("Copy invite");
}

#[test]
fn a_qr_code_before_the_invite_is_ready_says_so() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.invite_full.clear();
    page.show_call(call);
    page.click("QR code");
    page.expect("The full invitation is not ready yet.");
}

#[test]
fn the_invite_can_last_until_the_call_ends() {
    let mut page = hosting(live(true, &["Ana"]));
    page.click("Keep until the call ends");
    assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
    page.expect("One person per link, until the call ends.");
    page.click("Full link");
    assert_eq!(page.copied(), Some("veil:full-invite"));
}

#[test]
fn the_people_panel_says_how_the_router_and_server_are() {
    let mut call = live(true, &["Ana"]);
    call.server_down = true;
    call.router = RouterPort::Open("203.0.113.4:7710".into());
    call.reach = Reachable::No("blocked".into());
    call.members_apart = true;
    let mut page = hosting(call);
    for line in [
        "Server not answering",
        "Router port open",
        "Not reachable from the internet",
        "Guests may not see each other",
    ] {
        page.expect(line);
    }
    let call = &mut page.view().call;
    (call.server_down, call.members_apart) = (false, false);
    call.router = RouterPort::Failed("by hand".into());
    call.reach = Reachable::Yes("from a node".into());
    page.settle();
    page.expect("Router did not open a port");
    page.expect("Reachable from the internet");
    page.expect_none("Server not answering");
    page.hover("Router did not open a port");
    page.expect("by hand");
}

#[test]
fn guests_apart_is_said_once() {
    let mut call = live(true, &["Ana"]);
    call.members_apart = true;
    call.router = RouterPort::GuestsApart("203.0.113.4:7710".into());
    let page = hosting(call);
    let lines = page
        .painted
        .iter()
        .filter(|t| *t == "Guests may not see each other");
    assert_eq!(lines.count(), 1);
}

#[test]
fn the_title_says_where_the_call_stands() {
    for (status, text) in [
        (CallStatus::Connecting, "Reaching the host"),
        (CallStatus::Lobby, "Waiting for the host"),
        (CallStatus::Reconnecting, "Reconnecting…"),
    ] {
        let mut call = live(false, &[]);
        call.status = status;
        on_phone(call).expect(text);
    }
}

#[test]
fn a_host_alone_can_copy_or_show_the_invite() {
    let mut call = live(true, &[]);
    call.nearby_code = String::from("123 456");
    let mut page = on_phone(call);
    page.expect("Your call is ready");
    page.expect("Nearby code 123 456");
    page.click("Copy invite");
    assert_eq!(page.copied(), Some("veil:full-invite"));
    page.view().call.invite_full.clear();
    page.settle();
    page.expect("Preparing invite…");
}

#[test]
fn the_host_opens_the_invite_sheet_from_the_menu() {
    let mut page = on_phone(live(true, &["Ana"]));
    page.click("Call options");
    page.click("Invite someone");
    assert!(page.view().mobile_invite);
    page.expect("QR code");
    page.click("Done");
    assert!(!page.view().mobile_invite);
}

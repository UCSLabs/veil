//! Joining and invites on the desktop and the phone: the waits, the links, the QR code and how
//! guests reach a host.

use eframe::egui::{self, vec2};

use super::{Page, hosting, live, name_of, on_phone, waiting};
use crate::model::{Action, CallStatus, Reachable, RouterPort, WayIn};

#[test]
fn each_state_before_live_says_what_you_are_waiting_for() {
    for (status, text) in [
        (CallStatus::Connecting, "Connecting to the host"),
        (CallStatus::Lobby, "Waiting for the host to let you in"),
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
    // As long as a real one, so that not all of it fits on the card.
    call.invite = String::from("veil:7Hq2k4Fz91LdTheSecretPart");
    page.show_call(call);
    page.expect("Waiting for others to join");
    page.expect("Nearby code 123 456");
    page.expect("Each link lets one person in. A new one is made after each use.");
    page.hover("Copy invite link");
    page.expect("You still decide who gets in");
    page.expect_none("TheSecretPart");
    page.click("Copy invite link");
    assert_eq!(page.copied(), Some("veil:7Hq2k4Fz91LdTheSecretPart"));
    page.expect("Invite link copied. It lets one person in.");
}

#[test]
fn copying_before_the_link_is_ready_copies_nothing() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.invite.clear();
    page.show_call(call);
    page.expect("Preparing invite…");
    page.click("Copy invite link");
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
    // In view as soon as it opens: nothing is scrolled first.
    page.click("Copy full link");
    assert_eq!(page.copied(), Some("veil:full-invite"));
    page.expect("Full invite link copied. It lets one person in.");
    page.click("Close (Esc)");
    page.expect_none("Scan with a phone");
}

#[test]
fn the_qr_dialog_fits_a_small_window() {
    // As long as a real one, so the code is as large as its room, and as long as one may be.
    for (height, half) in [(640.0, 200), (450.0, 200), (400.0, 200), (400.0, 1000), (340.0, 200)] {
        let mut page = Page::desktop();
        page.size = vec2(1024.0, height);
        let mut call = live(true, &[]);
        call.invite_full = format!("veil:{}", "a1".repeat(half));
        let full = call.invite_full.clone();
        page.show_call(call);
        // The card behind it may have to scroll here, so its link is not pressed.
        crate::invite_qr::open(&page.ctx);
        page.settle();
        // In view, not only found by scrolling to it.
        let copy = page.rect("Copy full link");
        assert!(copy.bottom() <= height - 24.0, "{copy:?} in {height}");
        page.click("Copy full link");
        assert_eq!(page.copied(), Some(full.as_str()));
        // Pressing Escape is the same as closing it.
        page.press(egui::Modifiers::NONE, egui::Key::Escape);
        page.expect_none("Scan with a phone");
    }
}

#[test]
fn the_card_keeps_the_link_and_its_warning_in_view_in_a_small_window() {
    let mut page = Page::desktop();
    page.size = vec2(1024.0, 640.0);
    let mut call = live(true, &[]);
    call.way_in = WayIn::NoneFound(None);
    page.show_call(call);
    let link = page.centre("Copy invite link");
    let warning = page
        .nodes
        .iter()
        .find(|node| name_of(node).is_some_and(|name| name.contains("can't join yet")))
        .and_then(|node| node.bounds())
        .expect("the warning");
    assert!(
        warning.y0 > f64::from(link.y) && warning.y1 < 540.0,
        "{warning:?}"
    );
    // The rest is a scroll away.
    page.scroll_at(link);
    page.click("Until the call ends, Still one person per link");
    assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
}

#[test]
fn only_the_start_of_a_long_link_is_on_the_stage() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.invite = format!("veil:{}", "a1".repeat(60));
    page.show_call(call);
    page.expect("veil:a1a1a1a1a1…");
    page.expect_none(&"a1".repeat(20));
}

#[test]
fn the_card_works_from_the_keyboard() {
    let mut page = Page::desktop();
    page.show_call(live(true, &[]));
    let mut names = Vec::new();
    for _ in 0..60 {
        page.press(egui::Modifiers::NONE, egui::Key::Tab);
        let focus = page.ctx.memory(|memory| memory.focused());
        let node = focus
            .and_then(|id| page.ctx.read_response(id))
            .map(|r| r.rect.center());
        names.push(node);
    }
    let order: Vec<_> = [
        "Copy invite link",
        "QR code",
        "Full link",
        "Until the call ends, Still one person per link",
    ]
    .map(|name| {
        let at = page.centre(name);
        let near = |p: &Option<egui::Pos2>| p.is_some_and(|p| p.distance(at) < 2.0);
        names
            .iter()
            .position(near)
            .unwrap_or_else(|| panic!("{name} is never focused"))
    })
    .to_vec();
    assert!(order.is_sorted(), "{order:?}");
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
    page.click("Until the call ends");
    assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
    page.expect("One person · until the call ends");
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
        (CallStatus::Connecting, "Connecting to the host…"),
        (CallStatus::Lobby, "Waiting for the host to let you in"),
        (CallStatus::Reconnecting, "Reconnecting to the host…"),
        (CallStatus::Live, "Connecting to the others…"),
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
    page.expect("Waiting for others to join");
    page.expect("Each link lets one person in.");
    page.expect("Nearby code 123 456");
    page.click("Copy link");
    assert_eq!(page.copied(), Some("veil:short"));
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

#[test]
fn back_closes_the_invite_sheet_and_copy_stays_in_reach() {
    let mut page = on_phone(live(true, &[]));
    page.size = vec2(360.0, 420.0);
    page.settle();
    page.click("QR code");
    let copy = page.rect("Copy link");
    assert!(copy.bottom() <= 420.0 && copy.height() >= 44.0, "{copy:?}");
    page.expect("Until the call ends");
    assert!(crate::parts::overlay::take_back(&page.ctx));
    page.settle();
    assert!(!page.view().mobile_invite);
}

#[test]
fn the_phones_sheet_has_the_code_the_switch_the_warning_and_copy() {
    for height in [1100.0, 640.0] {
        let mut call = live(true, &[]);
        call.way_in = WayIn::NoneFound(None);
        let mut page = on_phone(call);
        page.size = vec2(360.0, height);
        page.settle();
        page.click("QR code");
        assert!(page.view().mobile_invite);
        page.expect("Scan with a phone, then paste into Veil.");
        page.expect("can't join yet");
        page.click("Until the call ends");
        assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
        page.click("Copy link");
        assert_eq!(page.copied(), Some("veil:short"));
        page.click("Copy full link");
        assert_eq!(page.copied(), Some("veil:full-invite"));
        page.view().call.invite = String::from("veil:full-invite");
        page.settle();
        page.expect_none("Copy full link");
    }
}

#[test]
fn the_phones_warning_and_copy_stay_in_view_on_a_low_screen() {
    let mut call = live(true, &[]);
    call.way_in = WayIn::NoneFound(None);
    let mut page = on_phone(call);
    page.view().mobile_invite = true;
    for scale in [1.0, 1.4] {
        page.size = vec2(640.0, 360.0);
        page.larger_text(scale);
        let copy = page.rect("Copy link");
        let warning = page
            .nodes
            .iter()
            .find(|node| name_of(node).is_some_and(|name| name.contains("can't join yet")))
            .and_then(|node| node.bounds())
            .expect("the warning");
        assert!(
            warning.y0 > 0.0 && warning.y1 <= f64::from(copy.top()) && copy.bottom() <= 360.0,
            "{warning:?} {copy:?}"
        );
    }
}

#[test]
fn the_phones_sheet_lets_someone_in_before_it_copies() {
    let mut page = on_phone(live(true, &["Ana"]));
    page.view().mobile_invite = true;
    page.settle();
    let accent = |page: &Page| {
        let copy = page.rect("Copy link");
        let drawn = page.drawn.iter();
        let mut accents = drawn.filter(|(_, fill)| *fill == crate::theme::ACCENT);
        accents.any(|(at, _)| at.intersects(copy))
    };
    assert!(accent(&page));
    page.view().call.lobby.push(waiting(8, "Priya"));
    page.settle();
    assert!(!accent(&page));
}

#[test]
fn the_phone_copies_nothing_before_the_short_link_is_ready() {
    let mut call = live(true, &[]);
    call.invite.clear();
    let mut page = on_phone(call);
    page.click("Copy link");
    assert_eq!(page.copied(), None);
    page.expect("The invite link is not ready yet.");
}

#[test]
fn the_phone_says_it_when_a_hosts_call_is_starting() {
    let mut call = live(true, &[]);
    call.status = CallStatus::Connecting;
    let page = on_phone(call);
    page.expect("Starting the call…");
    page.expect_none("Waiting for others to join");
}

#[test]
fn a_host_with_one_link_gets_the_qr_code_alone() {
    let one_link = |others: &[&str]| {
        let mut call = live(true, others);
        call.invite = call.invite_full.clone();
        call
    };
    let mut page = Page::desktop();
    page.show_call(one_link(&[]));
    page.expect_none("Full link");
    page.click("QR code");
    page.expect("Scan with a phone");
    // And in the People panel, where it is a button as wide as the panel.
    let mut page = hosting(one_link(&["Ana"]));
    page.expect_none("Full link");
    assert!(page.rect("QR code").width() > 200.0);
    page.click("QR code");
    page.expect("Scan with a phone");
}

#[test]
fn the_phones_invite_buttons_are_large_enough_to_touch() {
    let page = on_phone(live(true, &[]));
    for name in ["Copy link", "QR code"] {
        let node = page.nodes.iter().find(|node| name_of(node) == Some(name));
        let at = node.and_then(|node| node.bounds()).expect(name);
        assert!(at.x1 - at.x0 >= 44.0 && at.y1 - at.y0 >= 44.0, "{at:?}");
    }
}

#[test]
fn letting_someone_in_comes_before_copying_the_link() {
    for phone in [false, true] {
        let mut page = if phone {
            on_phone(live(true, &[]))
        } else {
            Page::desktop()
        };
        page.show_call(live(true, &[]));
        assert_eq!(page.accents(), 1, "copy");
        let copy = page.rect(if phone { "Copy link" } else { "Copy invite link" });
        page.view().call.lobby.push(waiting(8, "Priya"));
        page.settle();
        let accent = |(at, fill): &(egui::Rect, egui::Color32)| {
            *fill == crate::theme::ACCENT && at.intersects(copy)
        };
        assert!(!page.drawn.iter().any(accent));
        assert_eq!(page.accents(), 1, "Admit");
    }
}

#[test]
fn the_qr_dialog_offers_no_copy_before_there_is_a_link() {
    let mut page = Page::desktop();
    let mut call = live(true, &[]);
    call.invite_full.clear();
    page.show_call(call);
    crate::invite_qr::open(&page.ctx);
    page.settle();
    page.expect("The full invitation is not ready yet.");
    page.expect_none("Copy full link");
}

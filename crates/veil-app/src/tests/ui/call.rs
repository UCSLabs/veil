//! The call screen itself: banners, the top bar, views, notices, stats and leaving.

use std::time::{Duration, Instant};

use eframe::egui::pos2;

use super::{Page, live};
use crate::app::Screen;
use crate::model::{Action, CallStatus, WayIn};
use crate::screens::call::View;
use crate::screens::panels::Panel;
use crate::shortcuts;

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
fn a_live_call_with_people_needs_no_banner() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana Silva", "Bo"]));
    page.expect("Team call");
    page.expect("Ana Silva");
    page.expect_none("Connecting to the others");
    page.expect_none("Demo:");
}

#[test]
fn the_top_bar_opens_and_closes_the_panels() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana", "Bo"]));
    page.click("Encrypted");
    assert_eq!(page.view().panel, Some(Panel::Security));
    page.click("3");
    assert_eq!(page.view().panel, Some(Panel::People));
    page.click("3");
    assert_eq!(page.view().panel, None);
}

#[test]
fn focus_view_puts_one_person_on_stage_and_group_brings_everyone_back() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana", "Bo", "Cy"]);
    call.participants[2].speaking = true;
    page.show_call(call);
    page.click("Focus: the person speaking fills the stage");
    assert!(page.view().view == View::Focus);
    assert_eq!(page.view().focus.map(|f| f.id), Some(2), "Bo is speaking");
    page.click("Group: see everyone at once");
    assert!(page.view().view == View::Group);
}

#[test]
fn stats_need_a_real_call() {
    let mut page = Page::desktop();
    page.show_call(crate::demo::call("Jo", true, Instant::now()));
    page.press(shortcuts::STATS.modifiers, shortcuts::STATS.logical_key);
    page.expect("Stats need a real call");
    page.press(shortcuts::STATS.modifiers, shortcuts::STATS.logical_key);
    page.expect_none("Stats need a real call");
}

#[test]
fn stats_show_unmeasured_numbers_as_a_dash() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana"]));
    page.view().stats = true;
    page.settle();
    page.expect("RTT");
    page.expect("Direct");
    page.expect("muted");
    assert!(page.painted.iter().any(|cell| cell == "-"));
    assert!(!page.painted.iter().any(|cell| cell == "0 ms"));
}

#[test]
fn raise_and_lower_your_hand() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana"]));
    page.click("Raise");
    page.click("Lower");
    assert_eq!(page.asked(), [Action::Hand(true), Action::Hand(false)]);
}

#[test]
fn a_mute_from_the_host_names_who_did_it() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.mute_asked = Some("Ana".into());
    page.show_call(call);
    page.expect("Ana muted you. Unmute when you are ready.");
    assert!(page.view().call.mute_asked.is_none(), "said once");
}

#[test]
fn a_notice_goes_after_three_seconds() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana"]));
    page.view().notify("Something happened");
    page.settle();
    page.expect("Something happened");
    page.view().notice = Some(("Old news".into(), Instant::now() - Duration::from_secs(4)));
    page.settle();
    page.expect_none("Old news");
    assert!(page.view().notice.is_none());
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
fn leave_ends_your_side_and_clears_their_pictures() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana"]));
    let picture = crate::convert::Rgba {
        width: 2,
        height: 2,
        pixels: vec![255; 16],
    };
    page.app.upload_remote(vec![(1, picture)]);
    page.settle();
    assert_eq!(page.app.remote_video(1).map(|(_, size)| size), Some([2, 2]));
    page.click("Leave");
    assert!(matches!(page.app.screen, Screen::Ended { .. }));
    assert!(page.app.remote.is_empty());
    page.expect("You left the call");
}

#[test]
fn a_share_that_ended_drops_only_its_own_picture() {
    let mut page = Page::desktop();
    let picture = || crate::convert::Rgba {
        width: 2,
        height: 2,
        pixels: vec![9; 16],
    };
    let screen = crate::engine::screen_key;
    page.app.upload_remote(vec![
        (1, picture()),
        (screen(1), picture()),
        (screen(2), picture()),
    ]);
    page.app.keep_screens(&[2]);
    let mut left: Vec<u32> = page.app.remote.keys().copied().collect();
    left.sort_unstable();
    let mut wanted = vec![1, screen(2)];
    wanted.sort_unstable();
    assert_eq!(left, wanted);
}

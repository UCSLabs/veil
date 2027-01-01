//! The call screen itself: the header, the bar, views, notices, stats and reminders. How it fits
//! a small window, a phone, and long names is in `call/fit.rs`.

mod fit;

use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers};

use super::{Page, live, waiting};
use crate::model::{Action, CallStatus};
use crate::screens::call::View;
use crate::screens::panels::Panel;
use crate::shortcuts;

#[test]
fn a_live_call_with_people_needs_no_banner() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana Silva", "Bo"]));
    page.expect("Team call");
    page.expect("Ana Silva");
    page.expect_none("Connecting to the others");
    page.expect_none("Demo");
}

#[test]
fn a_demo_call_says_so_in_the_header() {
    for mut page in [Page::desktop(), Page::phone()] {
        page.show_call(crate::demo::call("Jo", true, Instant::now()));
        page.expect("Demo");
        page.hover("Demo");
        page.expect("Other people are simulated.");
    }
}

#[test]
fn the_lock_and_the_bar_open_and_close_the_panels() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana", "Bo"]));
    page.click("Encrypted");
    assert_eq!(page.view().panel, Some(Panel::Security));
    page.click("People");
    assert_eq!(page.view().panel, Some(Panel::People));
    page.click("People");
    assert_eq!(page.view().panel, None);
}

#[test]
fn the_lock_says_encrypted_only_once_the_keys_are_in_use() {
    for mut page in [Page::desktop(), Page::phone()] {
        for status in [CallStatus::Connecting, CallStatus::Lobby] {
            let mut call = live(false, &[]);
            call.status = status;
            page.show_call(call);
            page.expect_none("Encrypted");
            page.click("Security");
            assert_eq!(page.view().panel, Some(Panel::Security));
        }
        page.show_call(live(false, &["Ana"]));
        page.expect("Encrypted");
    }
}

#[test]
fn focus_view_puts_one_person_on_stage_and_group_brings_everyone_back() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana", "Bo", "Cy"]);
    call.participants[2].speaking = true;
    page.show_call(call);
    page.click("More");
    page.click("Layout, Focus");
    assert!(page.view().view == View::Focus);
    assert_eq!(page.view().focus.map(|f| f.id), Some(2), "Bo is speaking");
    page.click("Layout, Group");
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
    page.expect("Round trip");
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
fn a_long_wait_brings_up_a_reminder() {
    let mut call = live(true, &["Ana"]);
    let mut guest = waiting(8, "Priya");
    guest.since = Instant::now() - Duration::from_secs(31);
    call.lobby.push(guest);
    let mut page = Page::desktop();
    page.show_call(call);
    page.expect("Priya has waited 00:31.");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.expect_none("Still waiting");
}

#[test]
fn a_reminder_closed_with_escape_does_not_return() {
    let mut call = live(true, &["Ana"]);
    let mut guest = waiting(8, "Priya");
    guest.since = Instant::now() - Duration::from_secs(31);
    call.lobby.push(guest);
    let mut page = Page::desktop();
    page.show_call(call);
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Still waiting");
    assert!(page.asked().is_empty());
    assert_eq!(page.view().call.lobby.len(), 1, "still in the lobby");
}

/// Someone in the lobby who has only just arrived.
fn call_with_waiting(names: &[&str]) -> crate::model::Call {
    let mut call = live(true, &["Ana"]);
    for (i, name) in names.iter().enumerate() {
        call.lobby.push(waiting(8 + i as u32, name));
    }
    call
}

#[test]
fn someone_waiting_is_named_on_the_stage_and_let_in_from_there() {
    for (mut page, people) in [
        (Page::desktop(), "People, someone waiting"),
        (Page::phone(), "People and lobby, someone waiting"),
    ] {
        page.show_call(call_with_waiting(&["Priya"]));
        page.expect("Priya is waiting");
        assert!(page.node(people).is_some(), "the bar has its dot");
        page.click("Admit");
        assert_eq!(page.asked(), [Action::Admit(8)]);
        page.expect_none("Priya is waiting");
    }
}

#[test]
fn several_waiting_or_someone_removed_earlier_are_answered_in_people() {
    let mut removed = call_with_waiting(&["Priya"]);
    removed.handover.removed_earlier.push(8);
    for (call, line) in [
        (call_with_waiting(&["Priya", "Tom"]), "2 waiting"),
        (removed, "Priya is waiting"),
    ] {
        let mut page = Page::desktop();
        page.show_call(call);
        page.expect(line);
        page.expect_none("Admit");
        page.click("View");
        assert_eq!(page.view().panel, Some(Panel::People));
        assert!(page.asked().is_empty(), "nobody was let in");
    }
}

#[test]
fn a_guest_cannot_let_anyone_in_from_the_stage() {
    let mut call = call_with_waiting(&["Priya"]);
    call.is_host = false;
    call.participants[0].is_host = false;
    let mut page = Page::desktop();
    page.show_call(call);
    page.expect_none("Admit");
}

#[test]
fn reconnecting_keeps_the_call_on_screen_and_says_so() {
    for mut page in [Page::desktop(), Page::phone()] {
        let mut call = live(false, &["Ana"]);
        call.status = CallStatus::Reconnecting;
        page.show_call(call);
        page.expect("Reconnecting to the host…");
        page.expect("Ana");
        page.expect("Encrypted");
        // The phone's panel covers the stage, so it says it as well.
        page.view().panel = Some(Panel::Chat);
        page.settle();
        page.expect("Reconnecting to the host…");
    }
}

#[test]
fn everyone_on_the_stage_has_a_spoken_name_with_their_marks() {
    for mut page in [Page::desktop(), Page::phone()] {
        for view in [View::Group, View::Focus] {
            let mut call = live(false, &["Ana", "Bo"]);
            for person in &mut call.participants {
                person.muted = false;
            }
            call.participants[1].muted = true;
            call.participants[1].hand_raised = true;
            page.show_call(call);
            page.view().view = view;
            page.settle();
            // The desktop reads your own microphone, which is off here.
            let you = ["Jo (You)", "Jo (You), muted"];
            assert!(you.iter().any(|name| page.node(name).is_some()));
            for name in ["Ana, muted, hand raised", "Bo"] {
                assert!(page.node(name).is_some(), "{name} has no name");
            }
        }
    }
}

#[test]
fn the_phone_shows_stats_in_a_sheet_that_done_closes() {
    let mut page = Page::phone();
    page.show_call(live(false, &["Ana"]));
    page.view().stats = true;
    page.settle();
    page.expect("Call stats");
    page.expect("Round trip");
    page.expect("Direct");
    page.click("Done");
    assert!(!page.view().stats);
}

#[test]
fn the_bars_tooltips_explain_a_dot_and_name_a_shortcut() {
    let mut page = Page::desktop();
    let mut call = live(true, &["Ana"]);
    call.unread = 1;
    page.show_call(call);
    page.hover("Chat, unread");
    page.expect("Chat, unread");
    assert!(page.painted.iter().any(|line| line == "Chat, unread"));
    page.click("More");
    page.hover("Connection report");
    let tip = shortcuts::label(&page.ctx, "Connection report", &shortcuts::REPORT);
    page.expect(&tip);
}

#[test]
fn the_phones_small_tiles_show_who_is_muted() {
    let mut drawn = Vec::new();
    for muted in [false, true] {
        let mut page = Page::phone();
        let mut call = live(false, &["Ana", "Bo", "Cy"]);
        for person in &mut call.participants {
            person.muted = false;
        }
        call.participants[3].muted = muted;
        page.show_call(call);
        page.view().view = View::Focus;
        page.settle();
        let tile = page.rect(if muted { "Cy, muted" } else { "Cy" });
        assert!(tile.height() <= 90.0, "too small for a name");
        drawn.push(page.drawn.iter().filter(|(at, _)| tile.contains_rect(*at)).count());
    }
    assert!(drawn[1] > drawn[0], "{drawn:?}");
}

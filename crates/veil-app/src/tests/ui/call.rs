//! The call screen itself: banners, the top bar, views, notices, stats and reminders.

use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers};

use super::{Page, live, waiting};
use crate::model::Action;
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

//! Leaving, handing over, and the screen after a call, on the desktop and the phone.

use std::time::Duration;

use eframe::egui::{Key, Modifiers, PointerButton, pos2};

use super::{Page, hosting, live};
use crate::app::Screen;
use crate::model::handover::{Bar, Stage, Successor};
use crate::model::{Action, CallStatus};
use crate::screens::ended::Ended;

/// You host a persistent call that `choices` could take over.
fn persistent(choices: Vec<Successor>) -> Page {
    let mut page = Page::desktop();
    let mut call = live(true, &["Ana", "Bo"]);
    call.handover.persistent = true;
    call.handover.choices = choices;
    page.show_call(call);
    page
}

fn successor(id: u32, name: &str, bar: Bar) -> Successor {
    Successor {
        id,
        name: name.into(),
        bar,
    }
}

#[test]
fn a_persistent_host_picks_who_takes_over() {
    let mut page = persistent(vec![
        successor(1, "Ana", Bar::Good),
        successor(2, "Bo", Bar::Poor),
    ]);
    page.click("Leave");
    page.expect("Pick who hosts next, so the call goes on.");
    page.expect("End call for everyone");
    assert!(page.is_on("Automatic (best connection)"));
    page.click("Bo, Poor");
    page.click("Hand over and leave");
    assert_eq!(page.asked(), [Action::HandOver(Some(2))]);
    page.view().call.handover.stage = Stage::Handing("Bo".into());
    page.settle();
    page.expect("Handing over to Bo…");
    page.click("Close");
    assert!(page.view().leave_dialog.is_some(), "it cannot be stopped");
}

#[test]
fn ending_it_for_everyone_is_asked_twice() {
    let mut page = persistent(vec![successor(1, "Ana", Bar::Good)]);
    page.click("Leave");
    page.click("End call for everyone");
    page.expect("End the call for everyone?");
    assert!(page.asked().is_empty());
    page.click("Back");
    page.expect("Pick who hosts next, so the call goes on.");
    page.click("End call for everyone");
    page.click("End call");
    assert_eq!(page.asked(), [Action::EndCall]);
    assert!(page.view().leave_dialog.is_none());
}

#[test]
fn escape_closes_the_leave_dialog_and_changes_nothing() {
    let mut page = persistent(vec![successor(1, "Ana", Bar::Good)]);
    page.click("Leave");
    page.press(Modifiers::NONE, Key::Escape);
    assert!(page.view().leave_dialog.is_none() && page.asked().is_empty());
    assert!(matches!(page.app.screen, Screen::Call(_)));
}

#[test]
fn with_nobody_to_take_over_the_host_ends_the_call_or_stays() {
    let mut page = persistent(Vec::new());
    page.click("Leave");
    page.expect("No one can take over.");
    page.click("Cancel");
    assert!(page.view().leave_dialog.is_none() && page.asked().is_empty());
    page.click("Leave");
    page.click("End call");
    assert_eq!(page.asked(), [Action::EndCall]);
}

#[test]
fn no_two_buttons_of_a_question_on_the_phone_sound_the_same() {
    let mut call = live(true, &["Ana"]);
    call.handover.persistent = true;
    let mut page = Page::phone();
    page.show_call(call);
    page.view().leave_dialog = Some(Default::default());
    page.settle();
    page.expect("No one can take over.");
    assert_eq!((page.places("Cancel").len(), page.places("Stay").len()), (1, 1));

    let mut call = live(false, &["Ana"]);
    call.handover.relay_ask = Some("Ana".into());
    page.show_call(call);
    assert_eq!(page.places("Leave call").len(), 1);
    page.click("Leave call");
    assert_eq!(page.asked(), [Action::RelayChange(false)]);
}

#[test]
fn ending_it_for_everyone_says_so_afterwards() {
    let mut page = Page::desktop();
    let mut call = live(true, &["Ana"]);
    call.status = CallStatus::Ended("You ended the call for everyone.".into());
    page.show_call(call);
    page.expect("You ended the call");
    page.expect_none("You left the call");
}

#[test]
fn a_failed_handover_leaves_you_the_host() {
    let mut page = persistent(vec![successor(1, "Ana", Bar::Ok)]);
    page.click("Leave");
    page.view().call.handover.stage = Stage::Failed;
    page.settle();
    page.expect("Could not hand over.");
    page.click("Stay");
    assert!(page.view().leave_dialog.is_none());
    assert!(matches!(page.app.screen, Screen::Call(_)));
    assert_eq!(page.asked(), [Action::StayHost]);
    page.click("Leave");
    page.expect("Pick who hosts next, so the call goes on.");
}

#[test]
fn a_member_offers_to_host_unless_their_address_is_hidden() {
    let mut call = live(false, &["Ana"]);
    call.handover.persistent = true;
    let mut page = hosting(call);
    page.click("Available to host");
    assert_eq!(page.asked(), [Action::AvailableToHost(true)]);
    page.view().call.handover.hide_address = true;
    page.settle();
    let why = "Available to host, Turn off Hide my address to host.";
    assert!(page.is_disabled(why));
    assert!(!page.is_on(why));
}

#[test]
fn a_new_relay_is_asked_about_and_closing_means_leave() {
    for stay in [true, false] {
        let mut page = Page::desktop();
        let mut call = live(false, &["Ana"]);
        call.handover.relay_ask = Some("Ana".into());
        page.show_call(call);
        page.expect("Ana will be able to see your IP address.");
        if stay {
            page.click("Stay");
        } else {
            page.press(Modifiers::NONE, Key::Escape);
        }
        assert_eq!(page.asked(), [Action::RelayChange(stay)]);
    }
}

#[test]
fn a_press_beside_the_relay_question_answers_nothing() {
    for mut page in [Page::desktop(), Page::phone()] {
        let mut call = live(false, &["Ana"]);
        call.handover.relay_ask = Some("Ana".into());
        page.show_call(call);
        page.expect("Your relay changes");
        page.click_at(pos2(6.0, 6.0), PointerButton::Primary);
        page.expect("Your relay changes");
        assert!(page.asked().is_empty());
        page.click("Stay");
        assert_eq!(page.asked(), [Action::RelayChange(true)]);
    }
}

#[test]
fn the_phone_says_who_hosts_now() {
    let mut page = Page::phone();
    let mut call = live(false, &["Ana"]);
    call.handover.notice = Some(String::from("Ana is now the host."));
    page.show_call(call);
    page.expect("Ana is now the host.");
}

#[test]
fn a_call_that_ends_while_the_window_is_hidden_is_left_at_once() {
    let mut page = Page::phone();
    page.show_call(live(false, &["Ana"]));
    let ctx = page.ctx.clone();
    page.app.end_if_over(&ctx);
    assert!(matches!(page.app.screen, Screen::Call(_)), "it goes on");
    crate::mobile::leave::ask(&ctx);
    page.view().call.status = CallStatus::Ended("The host ended the call.".into());
    page.app.end_if_over(&ctx);
    assert!(matches!(page.app.screen, Screen::Ended(_)));
    // The question about that call must not meet the next one.
    page.show_call(live(false, &["Bo"]));
    page.expect_none("Leave this call?");
}

#[test]
fn a_handover_notice_is_shown_once() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.handover.notice = Some(String::from("Ana is now the host."));
    page.show_call(call);
    page.expect("Ana is now the host.");
    assert!(page.view().call.handover.notice.is_none());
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
fn when_the_host_ends_the_call_you_see_why_and_how_long() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.started -= Duration::from_secs(65);
    call.status = CallStatus::Ended("The host ended the call".into());
    page.show_call(call);
    page.expect("The host ended the call");
    page.expect("Team call · 01:05");
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.press(Modifiers::NONE, Key::Escape);
    page.click("Back to home");
    assert!(matches!(page.app.screen, Screen::Home));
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
fn leave_on_the_phone_ends_the_call() {
    let mut page = Page::phone();
    page.show_call(live(false, &["Ana"]));
    page.click("Leave");
    assert!(matches!(page.app.screen, Screen::Ended { .. }));
    page.expect("You left the call");
}

#[test]
fn the_phones_end_screen_says_why_and_leads_home() {
    let mut page = Page::phone();
    page.app.screen = Screen::Ended(Ended {
        title: "Team call".into(),
        lasted: Duration::from_secs(3_725),
        reason: "The host removed you from the call.".into(),
    });
    page.settle();
    page.expect("You were removed");
    page.expect("The host removed you from the call.");
    let (why, facts) = ("You were removed", "Team call · 1:02:05");
    assert!(page.centre(why).y < page.centre(facts).y, "why comes first");
    page.click("Back to home");
    assert!(matches!(page.app.screen, Screen::Home));
}

/// Android's back gesture asks first (`app.rs` sets the flag).
fn back_in_a_call() -> Page {
    let mut page = Page::phone();
    page.show_call(live(false, &["Ana"]));
    crate::mobile::leave::ask(&page.ctx);
    page.settle();
    page.expect("Leave this call?");
    page
}

#[test]
fn back_on_the_phone_asks_before_it_leaves() {
    for stay in ["Stay in call", "Cancel"] {
        let mut page = back_in_a_call();
        page.click(stay);
        page.expect_none("Leave this call?");
        assert!(matches!(page.app.screen, Screen::Call(_)), "{stay}");
    }
    let mut page = back_in_a_call();
    page.click("Leave call");
    page.expect("You left the call");
}

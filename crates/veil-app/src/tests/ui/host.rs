//! What a host decides: the lobby, the invite's life, removing people and handing over.

use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers};

use super::{Page, live, waiting};
use crate::app::Screen;
use crate::model::handover::{Bar, Stage, Successor};
use crate::model::{Action, Call, Reachable, RouterPort};
use crate::screens::panels::Panel;

fn hosting(call: Call) -> Page {
    let mut page = Page::desktop();
    page.show_call(call);
    page.view().panel = Some(Panel::People);
    page.settle();
    page
}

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
fn admit_and_decline_act_on_the_person_beside_them() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    let mut page = hosting(call);
    page.expect("Waiting in the lobby (1)");
    page.expect("New device");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.expect("Admitted. A new key epoch started.");
    page.view().call.lobby.push(waiting(9, "Sam"));
    page.settle();
    page.click("Decline");
    assert_eq!(page.asked(), [Action::Decline(9)]);
    page.expect_none("Waiting in the lobby");
}

#[test]
fn someone_removed_earlier_takes_two_clicks_to_admit() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    call.handover.removed_earlier = vec![8];
    let mut page = hosting(call);
    page.expect("Removed earlier");
    page.click("Admit");
    assert!(page.asked().is_empty());
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
}

#[test]
fn a_guest_sees_no_lobby_and_no_remove() {
    let mut call = live(false, &["Ana", "Bo"]);
    call.lobby.push(waiting(8, "Priya"));
    let page = hosting(call);
    page.expect_none("Priya");
    page.expect_none("Remove Bo");
    page.expect_none("Lobby");
}

#[test]
fn a_moderator_can_remove_a_guest_but_not_the_host() {
    let mut call = live(false, &["Ana", "Bo"]);
    call.you_moderate = true;
    let mut page = hosting(call);
    page.expect_none("Remove Ana");
    page.click("Remove Bo");
    assert_eq!(page.asked(), [Action::Remove(2)]);
}

#[test]
fn turning_the_lobby_off_asks_and_cancel_keeps_it_on() {
    let mut page = hosting(live(true, &["Ana"]));
    page.click("Lobby");
    page.expect("Turn off the lobby?");
    page.click("Cancel");
    assert!(page.view().call.lobby_on && page.asked().is_empty());
    page.click("Lobby");
    page.click("Turn off");
    assert_eq!(page.asked(), [Action::Lobby(false)]);
    assert!(page.is_disabled("Alerts"), "alerts are for the lobby");
    page.click("Lobby");
    assert_eq!(page.asked(), [Action::Lobby(true)], "on needs no question");
}

#[test]
fn lobby_alerts_are_kept_for_the_app() {
    let mut page = hosting(live(true, &["Ana"]));
    assert!(page.app.lobby_alerts);
    page.click("Alerts");
    assert!(!page.app.lobby_alerts);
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
fn a_long_wait_brings_up_a_reminder() {
    let mut call = live(true, &["Ana"]);
    let mut guest = waiting(8, "Priya");
    guest.since = Instant::now() - Duration::from_secs(31);
    call.lobby.push(guest);
    let mut page = Page::desktop();
    page.show_call(call);
    // The seconds come from the real clock (`clock` has its own test).
    page.expect("Priya has waited 00:");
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

#[test]
fn a_persistent_host_picks_who_takes_over() {
    let mut page = persistent(vec![
        successor(1, "Ana", Bar::Good),
        successor(2, "Bo", Bar::Poor),
    ]);
    page.click("Leave");
    page.expect("Hand over hosting");
    page.click("Bo  ·  Poor");
    page.click("Hand over and leave");
    assert_eq!(page.asked(), [Action::HandOver(Some(2))]);
    page.view().call.handover.stage = Stage::Handing("Bo".into());
    page.settle();
    page.expect("Handing over to Bo…");
    page.click("Close (Esc)");
    assert!(page.view().leave_dialog.is_some(), "it cannot be stopped");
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
fn a_failed_handover_leaves_you_the_host() {
    let mut page = persistent(vec![successor(1, "Ana", Bar::Ok)]);
    page.click("Leave");
    page.view().call.handover.stage = Stage::Failed;
    page.settle();
    page.expect("Could not hand over.");
    page.click("Stay");
    assert!(page.view().leave_dialog.is_none());
    assert!(matches!(page.app.screen, Screen::Call(_)));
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
    assert!(page.is_disabled("Available to host"));
    assert!(!page.is_on("Available to host"));
}

#[test]
fn a_new_relay_is_asked_about_and_closing_means_leave() {
    for (button, stay) in [("Stay", true), ("Close (Esc)", false)] {
        let mut page = Page::desktop();
        let mut call = live(false, &["Ana"]);
        call.handover.relay_ask = Some("Ana".into());
        page.show_call(call);
        page.expect("Your relay changes to Ana's computer.");
        page.click(button);
        assert_eq!(page.asked(), [Action::RelayChange(stay)], "{button}");
    }
}

#[test]
fn a_handover_notice_is_shown_once() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.handover.notice = Some("Ana is now the host.".into());
    page.show_call(call);
    page.expect("Ana is now the host.");
    assert!(page.view().call.handover.notice.is_none());
}

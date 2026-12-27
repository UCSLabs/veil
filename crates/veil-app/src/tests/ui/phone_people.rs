//! The phone's People and Chat, from the call bar.

use std::time::Instant;

use super::{live, on_phone, waiting};
use crate::model::Action;

#[test]
fn people_waiting_are_one_tap_from_admit() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    let mut page = on_phone(call);
    page.click("1 waiting");
    page.expect("Waiting (1)");
    page.expect("New device");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.view().call.lobby.push(waiting(9, "Sam"));
    page.settle();
    page.click("Decline");
    assert_eq!(page.asked(), [Action::Decline(9)]);
    page.click("Remove Ana");
    assert_eq!(page.asked(), [Action::Remove(1)]);
}

#[test]
fn turning_the_lobby_off_asks_in_a_sheet() {
    let mut page = on_phone(live(true, &["Ana"]));
    page.click("People and lobby");
    page.click("Lobby");
    page.expect("Turn off the lobby?");
    page.click("Cancel");
    assert!(page.view().call.lobby_on);
    page.click("Lobby");
    page.click("Turn off");
    assert_eq!(page.asked(), [Action::Lobby(false)]);
    page.click("Keep links working");
    assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
}

#[test]
fn a_guest_can_only_copy_the_invite() {
    let mut page = on_phone(live(false, &["Ana", "Bo"]));
    page.click("People and lobby");
    page.expect("In this call (3)");
    page.expect("Host");
    page.expect_none("Lobby");
    page.expect_none("Remove Bo");
    page.click("Copy invite link");
    assert_eq!(page.copied(), Some("veil:short"));
}

#[test]
fn chat_opens_from_the_bar_and_marks_messages_read() {
    let mut call = live(false, &["Ana"]);
    call.receive("Ana".into(), Some(3), "Morning".into(), Instant::now());
    let mut page = on_phone(call);
    page.click("Chat");
    page.expect("Morning");
    assert_eq!(page.view().call.unread, 0);
    page.click("Chat");
    assert_eq!(page.view().panel, None);
}

//! The People panel: the lobby, admitting and removing.

use super::{hosting, live, waiting};
use crate::model::Action;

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

//! The phone's call screen: the bar, its menu, People, sheets and the empty stage.

use std::time::Instant;

use eframe::egui::{Key, Modifiers, PointerButton, pos2};

use super::{Page, live, waiting};
use crate::app::Screen;
use crate::data_use::DataUse;
use crate::model::verify_ask::{Stage, VerifyAsk};
use crate::model::{Action, Call, CallStatus};
use crate::screens::call::View;
use crate::screens::panels::Panel;

fn on_phone(call: Call) -> Page {
    let mut page = Page::phone();
    page.show_call(call);
    page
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
fn a_handover_notice_is_shown_once_on_the_phone() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.view().call.handover.notice = Some("Choose again.".into());
    page.settle();
    page.expect("Choose again.");
    assert_eq!(page.view().call.handover.notice, None);
}

#[test]
fn a_notice_shows_over_an_open_panel_on_the_phone() {
    for panel in [Panel::People, Panel::Chat, Panel::Security] {
        let mut page = on_phone(live(false, &["Ana"]));
        page.view().panel = Some(panel);
        page.view().call.handover.notice = Some("Choose again.".into());
        page.settle();
        page.expect("Choose again.");
    }
}

#[test]
fn the_phone_asks_before_your_relay_changes() {
    for (button, stay) in [("Stay", true), ("Leave", false)] {
        let mut page = on_phone(live(false, &["Ana"]));
        page.view().call.handover.relay_ask = Some("Ana".into());
        page.settle();
        page.expect("Your relay changes");
        // The call's own Leave can share the name, and the dialog is drawn after it.
        page.click_last(button);
        assert_eq!(page.asked(), [Action::RelayChange(stay)]);
        page.expect_none("Your relay changes");
    }
}

#[test]
fn a_slip_on_the_phone_does_not_answer_the_relay_question() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.view().call.handover.relay_ask = Some("Ana".into());
    page.settle();
    page.expect_none("Close (Esc)");
    page.click_at(pos2(4.0, 4.0), PointerButton::Primary);
    page.press(Modifiers::NONE, Key::Escape);
    page.settle();
    assert_eq!(page.asked(), []);
    page.expect("Your relay changes");
}

#[test]
fn a_host_on_the_phone_leaves_a_failed_check_at_once() {
    let mut call = live(true, &["Ana"]);
    call.handover.persistent = true;
    let id = call.participants.iter().find(|p| p.name == "Ana").expect("Ana").id;
    call.verify_ask = Some(VerifyAsk {
        id,
        name: String::from("Ana"),
        stage: Stage::Comparing { same: false },
    });
    let mut page = on_phone(call);
    page.click("Leave call");
    assert!(!matches!(page.app.screen, Screen::Call(_)));
}

#[test]
fn the_menu_changes_the_view_and_opens_security() {
    let mut page = on_phone(live(false, &["Ana", "Bo"]));
    page.click("Call options");
    page.click("Focus");
    assert!(page.view().view == View::Focus);
    page.expect_none("Call security");
    page.click("Call options");
    assert!(page.is_on("Focus") && !page.is_on("Group"));
    page.expect_none("Invite someone");
    page.click("Call security");
    assert_eq!(page.view().panel, Some(Panel::Security));
    page.expect("Not verified");
    page.click("Back");
    assert_eq!(page.view().panel, None);
}

#[test]
fn data_use_is_a_page_of_the_same_menu() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.click("Call options");
    page.click("Data use");
    page.expect(DataUse::Saver.label());
    page.click("Back");
    page.expect("Face framing");
    page.click("Data use");
    page.click(DataUse::Saver.label());
    assert_eq!(page.app.data_use.get(), DataUse::Saver);
    page.expect_none(DataUse::AudioOnly.label());
}

#[test]
fn the_menus_switches_flip_mirror_and_framing() {
    let mut page = on_phone(live(false, &["Ana"]));
    let (mirror, framing) = (page.app.media.mirror(), page.app.framing.enabled());
    page.click("Call options");
    page.click("Mirror my camera");
    page.click("Face framing");
    assert_eq!(page.app.media.mirror(), !mirror);
    assert_eq!(page.app.framing.enabled(), !framing);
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

#[test]
fn leave_ends_the_call() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.click("Leave");
    assert!(matches!(page.app.screen, Screen::Ended { .. }));
    page.expect("You left the call");
}

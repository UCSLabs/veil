//! The phone's People and Chat, from the call bar.

use std::time::Instant;

use eframe::egui::accesskit::Role;
use eframe::egui::{Vec2, vec2};

use super::{Page, live, name_of, on_phone, waiting};
use crate::model::Action;
use crate::screens::panels::Panel;

#[test]
fn people_waiting_are_one_tap_from_admit() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    let mut page = on_phone(call);
    page.click("People and lobby, someone waiting");
    page.expect("Waiting · 0");
    page.expect("New device");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.expect("Admitted");
    page.view().call.lobby.push(waiting(9, "Sam"));
    page.settle();
    page.click("Decline");
    assert_eq!(page.asked(), [Action::Decline(9)]);
    page.click("Remove Ana");
    assert_eq!(page.asked(), [Action::Remove(1)]);
    page.expect("Removed");
}

#[test]
fn trouble_with_the_connection_stands_above_the_open_panel() {
    let mut page = on_phone(live(true, &["Ana"]));
    page.click("People and lobby");
    let before = page.heading("People").top();
    page.view().call.status = crate::model::CallStatus::Reconnecting;
    page.settle();
    let line = crate::screens::call::notes::standing(&page.view().call);
    let line = page.rect(line.unwrap_or_default());
    let title = page.heading("People");
    assert!(line.bottom() <= title.top(), "{line:?} {title:?}");
    assert!(title.top() > before, "the panel makes room for it");
}

#[test]
fn someone_removed_earlier_takes_two_taps_to_admit() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    call.handover.removed_earlier = vec![8];
    let mut page = on_phone(call);
    page.click("People and lobby, someone waiting");
    page.expect("Removed earlier");
    page.expect_none("Admit again");
    page.click("Admit");
    assert!(page.asked().is_empty());
    page.expect("Click Admit again to let them in.");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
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
    page.click("Until the call ends");
    assert_eq!(page.asked(), [Action::InviteUntilEnd(true)]);
}

#[test]
fn a_guest_can_only_copy_the_invite() {
    let mut page = on_phone(live(false, &["Ana", "Bo"]));
    page.click("People and lobby");
    page.expect("In this call · 3");
    page.expect("Host");
    page.expect_none("Lobby");
    page.expect_none("Remove Bo");
    page.click("Copy invite link");
    assert_eq!(page.copied(), Some("veil:short"));
}

#[test]
fn a_guest_can_offer_to_host() {
    let mut call = live(false, &["Ana", "Bo"]);
    call.handover.persistent = true;
    let mut page = on_phone(call);
    page.click("People and lobby");
    let before = page.view().call.handover.available;
    page.click("Available to host");
    assert_eq!(page.view().call.handover.available, !before);
}

#[test]
fn chat_opens_from_the_bar_and_marks_messages_read() {
    let mut call = live(false, &["Ana"]);
    call.receive(1, "Ana".into(), Some(3), "Morning".into(), Instant::now());
    let mut page = on_phone(call);
    page.click("Chat, unread");
    page.expect("Morning");
    assert_eq!(page.view().call.unread, 0);
    page.click("Chat");
    assert_eq!(page.view().panel, None);
}

/// Every panel on the phone, with people whose names are long.
fn panels(size: Vec2) -> Vec<Page> {
    let long = "Someone with a very long name that keeps going (9f8e7d6c)";
    [Panel::People, Panel::Chat, Panel::Security]
        .into_iter()
        .map(|panel| {
            let mut call = live(true, &["Ana", long]);
            call.lobby.push(waiting(8, long));
            call.receive(1, long.into(), Some(3), "Morning ".repeat(12), Instant::now());
            call.send("On my way", Instant::now());
            call.react(3, "👍");
            call.group = crate::demo::group_number(1);
            let mut page = on_phone(call);
            page.size = size;
            page.view().panel = Some(panel);
            page.settle();
            if panel == Panel::Security {
                page.click("Ana: Not verified");
            }
            page
        })
        .collect()
}

#[test]
fn everything_to_press_in_a_panel_is_large_enough_for_a_thumb() {
    for page in panels(vec2(390.0, 1400.0)) {
        for node in &page.nodes {
            let pressed = matches!(node.role(), Role::Button | Role::Switch | Role::RadioButton);
            if let (true, Some(at)) = (pressed, node.bounds()) {
                let height = at.y1 - at.y0;
                assert!(height >= 43.9, "{:?} is {height} high", name_of(node));
            }
        }
    }
}

#[test]
fn panels_fit_a_small_phone_with_large_text() {
    for mut page in panels(vec2(360.0, 1400.0)) {
        page.fits();
        page.larger_text(1.4);
        page.fits();
    }
}

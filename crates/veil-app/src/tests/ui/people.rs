//! The People panel: the lobby, admitting and removing.

use eframe::egui::{Key, Modifiers, PointerButton, vec2};

use super::{Page, hosting, live, name_of, waiting};
use crate::model::Action;

#[test]
fn admit_and_decline_act_on_the_person_beside_them() {
    let mut call = live(true, &["Ana"]);
    call.lobby.push(waiting(8, "Priya"));
    let mut page = hosting(call);
    page.expect("Waiting · 0");
    page.expect("New device");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.expect("Admitted. A new key epoch started.");
    page.view().call.lobby.push(waiting(9, "Sam"));
    page.settle();
    page.click("Decline");
    assert_eq!(page.asked(), [Action::Decline(9)]);
    page.expect_none("Waiting ·");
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
fn the_reminder_asks_twice_about_someone_removed_earlier() {
    let mut call = live(true, &["Ana"]);
    let mut long_ago = waiting(8, "Priya");
    long_ago.since = std::time::Instant::now()
        .checked_sub(crate::lobby_reminder::AFTER * 2)
        .expect("this computer has been on for a minute");
    call.lobby.push(long_ago);
    call.handover.removed_earlier = vec![8];
    let mut page = Page::desktop();
    page.show_call(call);
    page.expect("Still waiting");
    page.expect("Removed earlier");
    page.click("Admit");
    assert!(page.asked().is_empty());
    page.expect("Click Admit again to let them in.");
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(8)]);
    page.expect_none("Still waiting");
}

#[test]
fn a_first_click_on_admit_is_forgotten_when_the_reminder_closes_or_they_leave() {
    let mut call = live(true, &["Ana"]);
    let mut long_ago = waiting(8, "Priya");
    long_ago.since = std::time::Instant::now()
        .checked_sub(crate::lobby_reminder::AFTER * 2)
        .expect("this computer has been on for a minute");
    call.lobby.push(long_ago);
    call.handover.removed_earlier = vec![8];
    let mut page = Page::desktop();
    page.show_call(call);
    page.click("Admit");
    assert_eq!(page.view().confirm_admit, Some(8));
    page.click("Close");
    page.expect_none("Still waiting");
    assert_eq!(page.view().confirm_admit, None);

    page.view().confirm_admit = Some(8);
    page.settle();
    assert_eq!(page.view().confirm_admit, Some(8), "still waiting");
    page.view().call.lobby.clear();
    page.settle();
    assert_eq!(page.view().confirm_admit, None);
}

#[test]
fn closing_the_reminder_keeps_the_first_click_for_someone_else() {
    let mut call = live(true, &["Ana"]);
    let mut long_ago = waiting(8, "Priya");
    long_ago.since = std::time::Instant::now()
        .checked_sub(crate::lobby_reminder::AFTER * 2)
        .expect("this computer has been on for a minute");
    call.lobby.push(long_ago);
    call.lobby.push(waiting(9, "Sam"));
    call.handover.removed_earlier = vec![9];
    let mut page = Page::desktop();
    page.show_call(call);
    page.view().confirm_admit = Some(9);
    page.click("Close");
    page.expect_none("Still waiting");
    assert_eq!(page.view().confirm_admit, Some(9));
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
fn a_right_click_on_the_name_itself_opens_the_menu() {
    let mut page = hosting(live(true, &["Ana"]));
    let name = page.centre("Ana");
    for at in [name, name - vec2(110.0, 0.0), name + vec2(70.0, 0.0)] {
        page.click_at(at, PointerButton::Secondary);
        page.expect("Mute for me");
        page.press(Modifiers::NONE, Key::Escape);
        page.expect_none("Mute for me");
    }
}

#[test]
fn a_long_lobby_name_is_never_cut_so_its_key_always_shows() {
    let long = "Someone with a very long name that keeps going (9f8e7d6c)";
    for size in [vec2(1280.0, 1000.0), vec2(1024.0, 1000.0)] {
        let mut call = live(true, &["Ana", long]);
        call.lobby.push(waiting(8, long));
        let mut page = hosting(call);
        page.size = size;
        page.settle();
        let whole = page.painted.iter().filter(|line| *line == long).count();
        assert!(whole >= 2, "waiting and in the call: {:?}", page.painted);
        page.fits();
    }
}

#[test]
fn whoever_has_waited_longest_is_first() {
    let mut call = live(true, &["Ana"]);
    let mut late = waiting(8, "Late");
    late.since += std::time::Duration::from_secs(30);
    call.lobby.push(late);
    call.lobby.push(waiting(9, "Early"));
    let mut page = hosting(call);
    page.click("Admit");
    assert_eq!(page.asked(), [Action::Admit(9)]);
}

impl Page {
    /// Nothing named runs off the side of the page.
    #[track_caller]
    pub fn fits(&self) {
        for node in &self.nodes {
            let (Some(name), Some(at)) = (name_of(node), node.bounds()) else {
                continue;
            };
            let inside = at.x0 >= -0.5 && at.x1 <= f64::from(self.size.x) + 0.5;
            assert!(inside, "{name:?} runs off the page: {at:?}");
        }
    }

    /// Draws all text `scale` times its normal size, as the text size setting does, from now
    /// until the end of the test.
    pub fn larger_text(&mut self, scale: f32) {
        self.ctx.all_styles_mut(|style| {
            for font in style.text_styles.values_mut() {
                font.size *= scale;
            }
        });
        self.settle();
    }
}

#[test]
fn the_remove_cross_is_drawn_before_the_pointer_comes_near() {
    let page = hosting(live(true, &["Ana"]));
    assert!(page.draws_in(page.rect("Remove Ana")));
}

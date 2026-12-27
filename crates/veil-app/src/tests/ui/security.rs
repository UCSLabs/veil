//! Verifying people: swapping codes, reading digits, the group check and the ask in a call.

use veil_security::safety::{Side, share_code};

use eframe::egui::vec2;

use super::{Page, live, waiting};
use crate::app::Screen;
use crate::model::Action;
use crate::model::verify_ask::{Stage, VerifyAsk};
use crate::parts::layout::{Form, set_form};
use crate::screens::panels::Panel;

/// The Security panel open with `people` in the call.
fn checking(people: &[&str]) -> Page {
    let mut page = Page::desktop();
    page.show_call(live(false, people));
    page.view().panel = Some(Panel::Security);
    page.settle();
    page
}

/// The call screen as Android draws what sits over it: the asks come from `CallView::show`, which
/// the harness's phone skips.
fn phone_overlay() -> Page {
    let mut page = Page::desktop();
    page.size = vec2(360.0, 640.0);
    set_form(&page.ctx, Form::Phone);
    page
}

fn asked(stage: Stage) -> Page {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana Silva"]);
    call.verify_ask = Some(VerifyAsk {
        id: 1,
        name: "Ana Silva".into(),
        stage,
    });
    page.show_call(call);
    page
}

#[test]
fn pasting_their_code_verifies_them() {
    let mut page = checking(&["Ana Silva"]);
    page.expect("Not verified yet");
    page.click("Ana Silva: Not verified");
    page.click("Copy my code");
    let copied = page.copied().expect("a message").to_owned();
    assert!(copied.starts_with("Veil code from Jo for Ana."));
    assert!(page.asked().is_empty());

    page.click("Paste Ana's message");
    let safety = page.view().call.participants[1].safety.clone();
    page.type_text(&share_code(&safety, Side::B));
    assert_eq!(page.asked(), [Action::Verify(1, true)]);
    page.expect("Everyone verified");
    page.expect("Ana Silva is verified");
}

#[test]
fn your_own_code_and_a_wrong_one_verify_nobody() {
    let own = |page: &mut Page| share_code(&page.view().call.participants[1].safety, Side::A);
    let wrong = |_: &mut Page| share_code(&crate::demo::safety_number(99), Side::B);
    let junk = |_: &mut Page| String::from("hello");
    type Code = fn(&mut Page) -> String;
    let cases: [(Code, &str); 3] = [
        (own, "That is your own code."),
        (wrong, "Codes do not match."),
        (junk, "That is not a Veil code."),
    ];
    for (code, answer) in cases {
        let mut page = checking(&["Ana Silva"]);
        page.click("Ana Silva: Not verified");
        let code = code(&mut page);
        page.click("Paste Ana's message");
        page.type_text(&code);
        page.expect(answer);
        assert!(page.asked().is_empty(), "{answer}");
        assert!(!page.view().call.participants[1].verified);
    }
}

#[test]
fn comparing_by_hand_shows_every_digit() {
    let mut page = checking(&["Ana Silva"]);
    page.click("Ana Silva: Not verified");
    page.click("Compare by hand");
    let safety = page.view().call.participants[1].safety.clone();
    assert_eq!(safety.split(' ').count(), 12);
    page.expect(&safety);
    for group in safety.split(' ') {
        page.expect(group);
    }
    page.click("Swap codes instead");
    page.expect("Swap codes with Ana");
    page.click("Compare by hand");
    page.click("They match");
    assert_eq!(page.asked(), [Action::Verify(1, true)]);
}

#[test]
fn forget_takes_the_label_away() {
    let mut page = checking(&["Ana Silva"]);
    page.view().call.participants[1].verified = true;
    page.settle();
    page.click("Ana Silva: Verified");
    page.click("Forget");
    assert_eq!(page.asked(), [Action::Verify(1, false)]);
    page.expect("Not verified yet");
}

#[test]
fn someone_without_a_number_cannot_be_opened() {
    let mut page = checking(&["Ana Silva"]);
    page.view().call.participants[1].safety.clear();
    page.settle();
    page.click("Ana Silva: Connecting");
    assert!(page.view().verifying.is_none());
}

#[test]
fn asking_in_the_call_waits_and_can_be_cancelled() {
    let mut page = checking(&["Ana Silva"]);
    page.click("Ana Silva: Not verified");
    page.click("Ask Ana to verify");
    assert_eq!(page.asked(), [Action::AskVerify(1)]);
    page.expect("Waiting for Ana to accept");
    page.click("Cancel");
    assert_eq!(page.asked(), [Action::AnswerVerify(1, false)]);
    page.expect_none("Waiting for Ana to accept");
}

#[test]
fn an_incoming_ask_can_be_put_off_or_accepted() {
    let mut page = asked(Stage::Incoming { same: true });
    page.expect("Ana wants to verify you");
    page.click("Not now");
    assert_eq!(page.asked(), [Action::AnswerVerify(1, false)]);
    assert_eq!(page.view().call.verify_declined, [1]);

    let mut page = asked(Stage::Incoming { same: true });
    page.click("Accept");
    assert_eq!(page.asked(), [Action::AnswerVerify(1, true)]);
    page.expect("Verify Ana");
}

#[test]
fn the_same_number_verifies_only_after_you_tap_it() {
    let mut page = asked(Stage::Comparing { same: true });
    page.expect("Ana's Veil shows the same number");
    assert!(!page.view().call.participants[1].verified);
    page.click("Same number");
    assert_eq!(page.asked(), [Action::Verify(1, true)]);

    let mut page = asked(Stage::Comparing { same: true });
    page.click("Not the same");
    assert!(page.asked().is_empty());
    page.expect("Ana is not verified.");
}

#[test]
fn different_numbers_offer_no_way_to_verify() {
    let mut page = asked(Stage::Comparing { same: false });
    page.expect("These numbers don't match");
    page.expect_none("Same number");
    page.click("Close");
    assert!(page.view().call.verify_ask.is_none());
    assert!(!page.view().call.participants[1].verified);

    let mut page = asked(Stage::Comparing { same: false });
    page.click("Leave call");
    assert!(matches!(page.app.screen, Screen::Ended { .. }));
}

#[test]
fn closing_the_comparison_verifies_nobody() {
    let mut page = asked(Stage::Comparing { same: true });
    page.click("Close (Esc)");
    assert!(page.view().call.verify_ask.is_none());
    assert!(page.asked().is_empty());
}

#[test]
fn the_group_check_needs_two_other_people() {
    let mut page = checking(&["Ana"]);
    page.view().call.group = crate::demo::group_number(1);
    page.settle();
    page.expect_none("Check everyone at once");

    let mut page = checking(&["Ana", "Bo"]);
    page.view().call.group = crate::demo::group_number(1);
    page.settle();
    page.expect("Check everyone at once");
    page.click("Copy my group code");
    assert!(
        page.copied()
            .expect("text")
            .starts_with("Veil group code from Jo.")
    );
    page.click("Paste the codes from the group chat");
    page.type_text("not a code");
    page.expect("No Veil group code found.");
}

#[test]
fn the_demo_group_codes_verify_everyone() {
    let mut page = Page::desktop();
    page.show_call(crate::demo::call("Jo", true, std::time::Instant::now()));
    page.view().panel = Some(Panel::Security);
    page.settle();
    page.click("Fill demo codes");
    let others = page.view().call.participants.iter().filter(|p| !p.is_you);
    assert!(others.clone().count() > 1 && others.clone().all(|p| p.verified));
    page.expect("Everyone verified");
}

#[test]
fn two_people_with_one_name_keep_the_key_that_tells_them_apart() {
    let mut page = checking(&["Ana (1a2b3c4d)", "Ana (9f8e7d6c)"]);
    page.click("Ana (9f8e7d6c): Not verified");
    page.click("Ask Ana (9f8e7d6c) to verify");
    assert_eq!(page.asked(), [Action::AskVerify(2)]);
    page.expect("Waiting for Ana (9f8e7d6c) to accept");
}

#[test]
fn a_code_that_differs_says_to_leave_without_a_hover() {
    let mut page = checking(&["Ana Silva"]);
    page.click("Ana Silva: Not verified");
    page.click("Paste Ana's message");
    page.type_text(&share_code(&crate::demo::safety_number(99), Side::B));
    page.expect("someone may be listening: leave the call.");
}

#[test]
fn the_whole_number_shows_on_a_phone_with_large_text() {
    let mut page = phone_overlay();
    let mut call = live(false, &["Ana Silva"]);
    call.verify_ask = Some(VerifyAsk {
        id: 1,
        name: "Ana Silva".into(),
        stage: Stage::Comparing { same: true },
    });
    page.show_call(call);
    page.larger_text(1.4);
    let safety = page.view().call.participants[1].safety.clone();
    assert_eq!(safety.split(' ').count(), 12);
    page.expect(&safety);
    for group in safety.split(' ') {
        page.expect(group);
    }
}

#[test]
fn every_panel_is_in_hebrew_and_fits_right_to_left() {
    use crate::i18n::{Lang, set_current};
    use crate::parts::missed;
    for size in [vec2(1280.0, 1000.0), vec2(1024.0, 640.0)] {
        for panel in [Panel::People, Panel::Chat, Panel::Security] {
            let mut call = live(true, &["Ana", "Bo"]);
            call.lobby.push(waiting(8, "Priya (1a2b3c4d)"));
            call.group = crate::demo::group_number(1);
            let mut page = Page::desktop();
            page.size = size;
            page.show_call(call);
            page.view().panel = Some(panel);
            page.view().verifying = None;
            set_current(Lang::He);
            missed::take();
            page.settle();
            assert_eq!(missed::take(), Vec::<String>::new(), "{panel:?}");
            page.fits();
        }
    }
}

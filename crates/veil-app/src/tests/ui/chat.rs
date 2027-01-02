//! The Chat panel: sending, receiving, reactions and the emoji picker.

use std::time::Instant;

use eframe::egui::{Event, Key, Modifiers, PointerButton, vec2};

use super::{Page, live};
use crate::model::Action;
use crate::screens::panels::Panel;

fn chatting() -> Page {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.receive(1, "Ana".into(), Some(7), "Good morning".into(), Instant::now());
    page.show_call(call);
    page.click("Chat, unread");
    page
}

#[test]
fn opening_chat_shows_the_message_and_clears_unread() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    call.receive(1, "Ana".into(), Some(7), "Good morning".into(), Instant::now());
    page.show_call(call);
    assert_eq!(page.view().call.unread, 1);
    page.click("Chat, unread");
    assert_eq!(page.view().panel, Some(Panel::Chat));
    page.expect("Good morning");
    page.expect("Ana · 00:00");
    assert_eq!(page.view().call.unread, 0);
}

#[test]
fn an_empty_chat_says_so() {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana"]));
    page.click("Chat");
    page.expect("No messages yet.");
    let who = "Only people in this call. Not kept after it ends.";
    page.expect(who);
    page.hover(who);
    page.expect("encrypted on your device");
}

#[test]
fn typing_and_enter_send_the_message_and_empty_the_box() {
    let mut page = chatting();
    page.click("Type a message");
    page.type_text("Hello Ana");
    assert_eq!(page.view().draft, "Hello Ana");
    page.press(Modifiers::NONE, Key::Enter);
    let id = page.view().call.chat[1].id.expect("id");
    assert_eq!(page.asked(), [Action::Chat(id, "Hello Ana".into())]);
    assert!(page.view().draft.is_empty());
    page.expect("You · 00:00");
    // The box keeps the cursor, so the next message needs no click.
    page.type_text("again");
    assert_eq!(page.view().draft, "again");
}

#[test]
fn a_click_in_the_draft_puts_the_cursor_there() {
    let mut page = chatting();
    page.click("Type a message");
    page.type_text("Ana");
    let field = page.rect("Type a message");
    page.click_at(field.left_center() + vec2(1.0, 0.0), PointerButton::Primary);
    page.type_text("Hi ");
    assert_eq!(page.view().draft, "Hi Ana");
}

#[test]
fn two_messages_alike_from_an_older_veil_are_two_widgets() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana", "Bo"]);
    let now = Instant::now();
    call.receive(1, "Ana".into(), None, "ok".into(), now);
    call.receive(2, "Bo".into(), None, "ok".into(), now);
    page.show_call(call);
    page.view().panel = Some(Panel::Chat);
    page.settle();
    // egui paints a warning over widgets that share an id.
    page.expect_none("ID");
}

#[test]
fn send_ignores_an_empty_box() {
    let mut page = chatting();
    page.click("Send message");
    assert!(page.asked().is_empty());
    assert_eq!(page.view().call.chat.len(), 1);
}

#[test]
fn a_quick_reaction_is_sent_and_a_second_click_takes_it_back() {
    let mut page = chatting();
    page.click("Good morning");
    page.click("🎉");
    assert_eq!(page.asked(), [Action::React(7, "🎉".into(), true)]);
    let reactions = &page.view().call.chat[0].reactions;
    assert_eq!(reactions.len(), 1);
    assert!(reactions[0].includes_you());
    page.view().call.react(7, "🎉");
    assert_eq!(page.asked(), [Action::React(7, "🎉".into(), false)]);
}

#[test]
fn the_picker_stays_open_for_several_emoji() {
    let mut page = chatting();
    page.click("Emoji");
    page.click("😎");
    page.click("🔥");
    assert_eq!(page.view().draft, "😎🔥");
}

#[test]
fn a_demo_chat_says_nothing_is_sent() {
    let mut page = Page::desktop();
    page.show_call(crate::demo::call("Jo", true, Instant::now()));
    page.click("Chat");
    page.expect("Demo: messages stay here.");
}

#[test]
fn close_shuts_the_panel() {
    let mut page = chatting();
    page.click("Close panel");
    assert_eq!(page.view().panel, None);
    page.expect_none("Good morning");
}

#[test]
fn a_long_word_stays_inside_the_panel() {
    let mut page = Page::desktop();
    let mut call = live(false, &["Ana"]);
    let long = "a".repeat(400);
    call.receive(1, "Ana".into(), Some(7), long.clone(), Instant::now());
    call.send(&long, Instant::now());
    page.show_call(call);
    page.click("Chat, unread");
    page.fits();
}

#[test]
fn a_message_can_be_selected_and_copied_without_reacting() {
    for id in [Some(7), None] {
        let mut page = Page::desktop();
        let mut call = live(false, &["Ana"]);
        call.receive(1, "Ana".into(), id, "Good morning".into(), Instant::now());
        page.show_call(call);
        page.click("Chat, unread");
        let words = page.rect("Good morning");
        page.drag(
            words.left_center() + vec2(1.0, 0.0),
            words.right_center() - vec2(1.0, 0.0),
        );
        page.frame(vec![Event::Copy]);
        assert_eq!(page.copied(), Some("Good morning"));
        page.expect_none("🎉");
    }
}

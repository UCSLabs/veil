//! What the call's side panels share: the keyboard goes in and comes back, Escape closes them, and
//! the device lists stay current. Also which side a person's menu opens to.

use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, PointerButton};

use super::super::{Page, draw_desktop, live, waiting};
use super::reach::{has_keyboard, key, tab_to};
use super::{device, in_call};
use crate::devices::DeviceLists;
use crate::parts::layout::{column, set_rtl};
use crate::screens::panels::Panel;

const ALL: [(&str, Panel); 6] = [
    ("Encrypted", Panel::Security),
    ("Audio settings", Panel::Audio),
    ("Video settings", Panel::Video),
    ("Effects", Panel::Effects),
    ("Chat", Panel::Chat),
    ("People", Panel::People),
];

#[test]
fn a_panel_opened_by_keyboard_takes_the_keyboard_and_gives_it_back() {
    let mut page = in_call(false);
    for (button, panel) in ALL {
        for leave in [Key::Escape, Key::Enter] {
            tab_to(&mut page, button);
            key(&mut page, Key::Enter);
            assert_eq!(page.view().panel, Some(panel));
            assert!(has_keyboard(&page, "Close panel"), "{button} went in");
            key(&mut page, leave);
            assert_eq!(page.view().panel, None, "{button}");
            assert!(has_keyboard(&page, button), "{button} has it back");
        }
    }
}

#[test]
fn escape_closes_a_panel_opened_with_the_pointer() {
    let mut page = in_call(false);
    for (button, panel) in ALL {
        page.click(button);
        assert_eq!(page.view().panel, Some(panel));
        assert!(!has_keyboard(&page, "Close panel"), "{button}");
        key(&mut page, Key::Escape);
        assert_eq!(page.view().panel, None, "{button}");
    }
}

#[test]
fn escape_right_after_a_click_on_a_field_only_leaves_the_field() {
    let mut page = in_call(true);
    page.click("Chat");
    let pos = page.centre("Type a message");
    page.frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        page.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    key(&mut page, Key::Escape);
    assert_eq!(page.view().panel, Some(Panel::Chat));
    key(&mut page, Key::Escape);
    assert_eq!(page.view().panel, None);
}

#[test]
fn what_is_over_a_panel_takes_escape_first() {
    let mut page = in_call(true);
    page.click("Chat");
    page.click("Type a message");
    page.type_text("Hi");
    key(&mut page, Key::Escape);
    assert_eq!(page.view().panel, Some(Panel::Chat), "only stops typing");
    assert_eq!(page.view().draft, "Hi");
    key(&mut page, Key::Escape);
    assert_eq!(page.view().panel, None);

    page.click("People");
    page.click("More");
    page.expect("Call stats");
    key(&mut page, Key::Escape);
    page.expect_none("Call stats");
    assert_eq!(page.view().panel, Some(Panel::People));
}

#[test]
fn a_panel_the_stage_opened_closes_with_escape_too() {
    let mut call = live(true, &["Ana"]);
    call.lobby.extend([waiting(8, "Priya"), waiting(9, "Tom")]);
    let mut page = Page::desktop();
    page.show_call(call);
    page.click("View");
    assert_eq!(page.view().panel, Some(Panel::People));
    key(&mut page, Key::Escape);
    assert_eq!(page.view().panel, None);
    assert!(has_keyboard(&page, "People, someone waiting"));
}

#[test]
fn a_headset_plugged_in_while_the_panel_is_open_shows_up() {
    for (button, name) in [("Audio settings", "Headset"), ("Video settings", "Webcam")] {
        let mut page = in_call(false);
        page.click(button);
        page.app.devices = DeviceLists::default();
        page.settle();
        page.expect_none(name);
        page.app.device_watch.load = || DeviceLists {
            mics: vec![device("m1", "Headset")],
            cameras: vec![device("c1", "Webcam")],
            ..DeviceLists::default()
        };
        page.app.device_watch.every = Duration::ZERO;
        let start = Instant::now();
        while !page.shows(name) {
            assert!(start.elapsed() < Duration::from_secs(20), "never listed");
            page.settle();
        }
    }
}

#[test]
fn a_tiles_menu_opens_in_the_reading_direction() {
    let side = |mirrored: bool| {
        let mut page = in_call(false);
        if mirrored {
            page.draw = |app, ui| {
                set_rtl(ui.ctx(), true);
                ui.with_layout(column(true), |ui| draw_desktop(app, ui));
            };
            page.settle();
        }
        let tile = page.centre("Bo");
        page.click_at(tile, PointerButton::Secondary);
        page.centre("Mute for me").x - tile.x
    };
    let (plain, mirrored) = (side(false), side(true));
    assert!(plain > 0.0 && mirrored < 0.0, "{plain} and {mirrored}");
}

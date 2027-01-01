//! The phone's More sheet: the layout, security, data use and the camera switches.

use eframe::egui::{Key, Modifiers};

use super::{Page, live, on_phone};
use crate::app::Screen;
use crate::data_use::DataUse;
use crate::screens::call::View;
use crate::screens::panels::Panel;

#[test]
fn the_menu_changes_the_view_and_opens_security() {
    let mut page = on_phone(live(false, &["Ana", "Bo"]));
    page.click("Call options");
    page.click("Layout, Focus");
    assert!(page.view().view == View::Focus);
    page.expect_none("Call security");
    page.click("Call options");
    assert!(page.is_on("Layout, Focus") && !page.is_on("Layout, Group"));
    page.expect_none("Invite someone");
    page.click("Call security");
    assert_eq!(page.view().panel, Some(Panel::Security));
    page.expect("Not verified");
    page.click("Back");
    assert_eq!(page.view().panel, None);
}

#[test]
fn call_stats_show_at_once_when_a_panel_was_open() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.click("People and lobby");
    assert_eq!(page.view().panel, Some(Panel::People));
    page.click("Call options");
    page.click("Call stats");
    assert_eq!(page.view().panel, None);
    page.expect("Loss");
}

#[test]
fn data_use_is_chosen_in_the_sheet_and_escape_closes_it() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.app.data_use.set_auto_saving(true);
    page.click("Call options");
    page.expect("Auto: saving data");
    page.click("Data use, Saver");
    assert_eq!(page.app.data_use.get(), DataUse::Saver);
    assert!(page.is_on("Data use, Saver"));
    page.expect_none("Auto: saving data");
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Data use, Saver");
    assert_eq!(page.view().call.participants.len(), 2);
}

#[test]
fn a_sheet_left_open_does_not_open_over_the_next_call() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.click("Call options");
    page.expect("Data use, Saver");
    page.app.screen = Screen::Home;
    page.settle();
    page.show_call(live(false, &["Bo"]));
    page.expect_none("Data use, Saver");
    page.click("Call options");
    page.expect("Data use, Saver");
}

#[test]
fn data_use_is_chosen_before_joining() {
    let mut page = Page::phone();
    page.app.screen = Screen::PreJoin { host: true };
    page.settle();
    page.click("Options");
    page.click("Data use, Audio");
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    page.click("Done");
    page.expect_none("Data use, Audio");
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
fn share_is_in_the_sheet_and_asks_about_sound_first() {
    let mut page = on_phone(live(false, &["Ana"]));
    page.click("Call options");
    page.click("Share screen");
    page.expect_none("Call security");
    page.expect("Include phone sound");
    page.click("Cancel");
    page.expect_none("Include phone sound");
}

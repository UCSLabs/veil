//! The phone's pre-join screen. What it shows for devices that do not work is tested beside it
//! (`mobile/prejoin/tests.rs`).

use eframe::egui::{Key, Modifiers, vec2};
use veil_media::{Blur, Filter};

use super::Page;
use crate::app::Screen;
use crate::data_use::DataUse;
use crate::i18n::{Lang, set_current};
use crate::parts::missed;

fn pre_join(host: bool) -> Page {
    let mut page = Page::phone();
    page.app.screen = Screen::PreJoin { host };
    page.settle();
    page
}

#[test]
fn pre_join_says_what_is_off_and_goes_back() {
    let mut page = pre_join(true);
    page.expect("New call");
    page.expect("Start call");
    page.expect("Joining as Jo");
    assert!(!page.is_on("Microphone") && !page.is_on("Camera"));
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn pre_join_sets_data_use_in_the_options_sheet() {
    let mut page = pre_join(false);
    page.click("Options");
    page.click("Data use, Audio");
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    page.click("Done");
    page.expect_none("Data use, Audio");
}

#[test]
fn pre_join_mirrors_filters_and_blurs_in_the_effects_sheet() {
    let mut page = pre_join(false);
    page.click("Effects");
    let before = page.app.media.mirror();
    page.click("Mirror my camera");
    assert_eq!(page.app.media.mirror(), !before);
    page.click("None");
    page.click("Cool");
    assert_eq!(page.app.media.filter(), Filter::Cool);
    page.click("Off");
    page.click("Light");
    assert_eq!(page.app.media.blur(), Blur::Light);
    page.expect_none("Black & white");
}

#[test]
fn escape_closes_a_sheet_and_leaving_forgets_it() {
    let mut page = pre_join(false);
    page.click("Options");
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Done");
    assert!(matches!(page.app.screen, Screen::PreJoin { .. }));

    // Android's Back goes home from under the sheet.
    page.click("Options");
    page.app.go_home();
    page.settle();
    page.app.screen = Screen::PreJoin { host: false };
    page.settle();
    page.expect_none("Done");
}

#[test]
fn conflicting_settings_block_the_join_and_say_why() {
    let mut page = Page::phone();
    page.app.connection.saved.local_only = true;
    page.app.connection.saved.hide_address = true;
    page.app.screen = Screen::PreJoin { host: false };
    page.settle();
    page.expect_none("Join now");
    let why = page.app.connection.config().conflict();
    page.expect(why.expect("a conflict"));
}

#[test]
fn a_small_phone_and_a_long_name_keep_everything_in_reach() {
    let mut page = pre_join(true);
    page.size = vec2(360.0, 640.0);
    page.app.name = "Maximiliana Featherstonehaugh ".repeat(4);
    page.settle();
    for name in [
        "Home",
        "Microphone",
        "Camera",
        "Effects",
        "Options",
        "Start call",
    ] {
        page.centre(name);
    }
    assert!(
        page.centre("Start call").y > page.size.y * 0.85,
        "by the thumb"
    );
}

#[test]
fn hebrew_says_everything_but_the_name() {
    let mut page = pre_join(true);
    set_current(Lang::He);
    missed::take();
    page.settle();
    let tr = crate::i18n::tr;
    assert!(page.centre(tr("Home")).x > page.size.x * 0.7);
    assert!(page.centre(tr("Microphone")).x > page.centre(tr("Camera")).x);
    page.click(tr("Options"));
    page.expect(tr("Done"));
    assert_eq!(missed::take(), Vec::<String>::new());
    set_current(Lang::En);
}

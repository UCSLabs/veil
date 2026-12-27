//! The phone's pre-join screen.

use veil_media::{Blur, Filter};

use super::Page;
use crate::app::Screen;
use crate::data_use::DataUse;

fn pre_join(host: bool) -> Page {
    let mut page = Page::phone();
    page.app.screen = Screen::PreJoin { host };
    page.settle();
    page
}

#[test]
fn pre_join_mirrors_the_camera_and_goes_back() {
    let mut page = pre_join(true);
    page.expect("Start call");
    let before = page.app.media.mirror();
    page.click(if before { "Mirrored" } else { "Mirror" });
    assert_eq!(page.app.media.mirror(), !before);
    page.expect(if before { "Mirror" } else { "Mirrored" });
    page.click("Back");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn pre_join_sets_data_use_from_one_menu() {
    let mut page = pre_join(false);
    page.click("Auto data");
    page.click(DataUse::AudioOnly.label());
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    page.expect("Audio only");
}

#[test]
fn pre_join_picks_a_filter_and_blur() {
    let mut page = pre_join(false);
    page.click("None");
    page.click("Cool");
    assert_eq!(page.app.media.filter(), Filter::Cool);
    page.click("Off");
    page.click("Light");
    assert_eq!(page.app.media.blur(), Blur::Light);
    page.expect_none("Black & white");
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

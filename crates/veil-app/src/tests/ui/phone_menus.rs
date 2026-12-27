//! The phone's call menu: views, security, data use and the camera switches.

use super::{live, on_phone};
use crate::data_use::DataUse;
use crate::screens::call::View;
use crate::screens::panels::Panel;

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

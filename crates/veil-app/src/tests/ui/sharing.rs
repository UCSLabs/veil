//! Sharing a screen or window.

use super::Page;

#[test]
fn a_share_that_ended_drops_only_its_own_picture() {
    let mut page = Page::desktop();
    let picture = || crate::convert::Rgba {
        width: 2,
        height: 2,
        pixels: vec![9; 16],
    };
    let screen = crate::engine::screen_key;
    page.app.upload_remote(vec![
        (1, picture()),
        (screen(1), picture()),
        (screen(2), picture()),
    ]);
    page.app.keep_screens(&[2]);
    let mut left: Vec<u32> = page.app.remote.keys().copied().collect();
    left.sort_unstable();
    let mut wanted = vec![1, screen(2)];
    wanted.sort_unstable();
    assert_eq!(left, wanted);
}

#[test]
fn the_phones_share_button_opens_a_sheet_that_sends_nothing_by_itself() {
    let mut page = super::on_phone(super::live(false, &["Amara"]));
    page.click("Share");
    page.expect("Share your screen");
    page.expect("Android asks next");
    assert!(!page.app.share.is_sharing());
    page.click("Cancel");
    page.expect_none("Share your screen");
    assert!(!page.app.share.is_sharing());
}

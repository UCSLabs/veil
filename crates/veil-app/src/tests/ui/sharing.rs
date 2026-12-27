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

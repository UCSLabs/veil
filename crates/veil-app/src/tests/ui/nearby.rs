//! Nearby calls on Home. A real search opens a socket, so no test here starts one.

use super::Page;

#[test]
fn nothing_searches_until_you_ask() {
    let page = Page::desktop();
    page.centre("Find nearby calls");
    page.expect_none("Searching");
    page.expect_none("Stop searching");
}

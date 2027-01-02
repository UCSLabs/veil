//! The menus and panels of the bar by keyboard alone, in a small window, and with large text.

use eframe::egui::accesskit::{HasPopup, Node, Role};
use eframe::egui::{Event, FontId, Key, Modifiers, PointerButton, Rect, TextStyle};
use eframe::egui::{TouchDeviceId, TouchId, TouchPhase, pos2, vec2};

use super::super::{Page, live, name_of, on_phone};
use super::{device, in_call, person_menu};

const LONG: &str = "Microphone array of a very long laptop name (3- Realtek High Definition Audio)";

fn rect(node: &Node) -> Rect {
    let b = node.bounds().expect("on the page");
    Rect::from_min_max(
        pos2(b.x0 as f32, b.y0 as f32),
        pos2(b.x1 as f32, b.y1 as f32),
    )
}

/// Whether the keyboard is on the control called `name`.
pub(super) fn has_keyboard(page: &Page, name: &str) -> bool {
    let focused = page.ctx.memory(|memory| memory.focused());
    let response = focused.and_then(|id| page.ctx.read_response(id));
    let node = page.node(name).map(rect);
    node.is_some_and(|node| {
        response.is_some_and(|response| response.rect.center().distance(node.center()) < 1.0)
    })
}

#[track_caller]
pub(super) fn tab_to(page: &mut Page, name: &str) {
    for _ in 0..60 {
        if has_keyboard(page, name) {
            return;
        }
        page.press(Modifiers::NONE, Key::Tab);
    }
    panic!("Tab never reaches {name:?}");
}

pub(super) fn key(page: &mut Page, key: Key) {
    page.press(Modifiers::NONE, key);
}

#[test]
fn all_the_bar_opens_works_and_closes_by_keyboard() {
    let mut page = in_call(false);
    for (button, inside) in [
        ("Audio settings", "Noise suppression"),
        ("Video settings", "Mirror my camera"),
        ("Effects", "Face framing"),
        ("More", "Data use, Saver"),
    ] {
        tab_to(&mut page, button);
        key(&mut page, Key::Enter);
        page.expect(inside);
        let before = page.is_on(inside);
        tab_to(&mut page, inside);
        key(&mut page, Key::Space);
        assert_eq!(page.is_on(inside), !before, "{inside}");
        key(&mut page, Key::Escape);
        page.expect_none(inside);
        assert!(
            has_keyboard(&page, button),
            "{button} has the keyboard back"
        );
    }
}

#[test]
fn the_arrow_keys_move_a_volume_slider() {
    let mut page = in_call(false);
    page.click("Audio settings");
    let start = page.app.media.mic_volume();
    tab_to(&mut page, "Mic volume");
    key(&mut page, Key::ArrowLeft);
    let lower = page.app.media.mic_volume();
    assert!(lower < start, "{lower} after {start}");
    key(&mut page, Key::ArrowRight);
    assert!(page.app.media.mic_volume() > lower);
}

#[test]
fn a_person_says_that_they_open_a_menu() {
    let page = in_call(false);
    let opens = |name| page.node(name).expect("a tile").has_popup();
    assert_eq!(opens("Bo"), Some(HasPopup::Menu));
    assert_eq!(opens("Jo (You), muted"), None);
}

#[test]
fn the_arrow_keys_walk_a_menu() {
    let mut page = in_call(false);
    tab_to(&mut page, "More");
    key(&mut page, Key::Enter);
    key(&mut page, Key::ArrowDown);
    assert!(has_keyboard(&page, "Data use, Auto"));
    key(&mut page, Key::ArrowUp);
    assert!(has_keyboard(&page, "Connection report"));
}

#[test]
fn a_persons_menu_opens_works_and_closes_by_keyboard() {
    let mut page = in_call(true);
    tab_to(&mut page, "Bo");
    key(&mut page, Key::Enter);
    page.expect("Remove from call");
    tab_to(&mut page, "Mute for me");
    key(&mut page, Key::Space);
    assert!(page.app.media.playback().voice_level(2).muted);
    key(&mut page, Key::Escape);
    page.expect_none("Remove from call");
    assert!(has_keyboard(&page, "Bo"));
    assert!(page.asked().is_empty());
}

/// The menu that `inside` is in fits the window, whatever has to scroll.
#[track_caller]
fn check_inside(page: &Page, inside: &str) {
    let window = Rect::from_min_size(pos2(0.0, 0.0), page.size);
    let at = page.centre(inside);
    let layer = page.ctx.layer_id_at(at).expect("a layer");
    let menu = page.ctx.memory(|memory| memory.area_rect(layer.id));
    let menu = menu.expect("a menu");
    assert!(menu.width() < page.size.x, "{inside} is in a pop-up");
    assert!(window.contains_rect(menu), "{menu:?} in {window:?}");
}

#[test]
fn menus_and_panels_stay_inside_a_small_window_with_large_text() {
    for scale in [1.0, 2.0] {
        let mut page = in_call(true);
        page.ctx.global_style_mut(|style| {
            let body = FontId::proportional(15.0 * scale);
            style.text_styles.insert(TextStyle::Body, body);
        });
        page.size = vec2(400.0, 420.0);
        page.settle();
        page.click("Audio settings");
        page.app.devices.mics = vec![device("m1", LONG)];
        page.settle();
        let row = page.node(LONG).map(rect).expect("the long name");
        assert!(row.left() >= 0.0 && row.right() <= page.size.x, "{row:?}");
        // The last switch starts below the fold. Tab brings it into view.
        tab_to(&mut page, "Auto volume");
        page.settle();
        let last = page.node("Auto volume").map(rect).expect("the last row");
        assert!(last.bottom() <= page.size.y, "{last:?}");
        key(&mut page, Key::Escape);
        page.click("Video settings");
        tab_to(&mut page, "Mirror my camera");
        page.settle();
        let last = page.node("Mirror my camera").map(rect);
        assert!(last.expect("the last row").bottom() <= page.size.y);
        key(&mut page, Key::Escape);
        // The bottom corner, where there is least room.
        let tile = page.node("Bo").map(rect).expect("a tile");
        page.click_at(
            tile.right_bottom() - vec2(6.0, 6.0),
            PointerButton::Secondary,
        );
        check_inside(&page, "Mute for me");
    }
}

#[test]
fn a_long_name_is_shown_in_full() {
    let name = "Maximiliana Featherstonehaugh-Cholmondeley of the second floor";
    let mut page = Page::desktop();
    page.show_call(live(true, &[name]));
    page.click("People");
    person_menu(&mut page, name);
    let rows = page.nodes.iter().filter(|node| name_of(node) == Some(name));
    assert!(rows.count() >= 2, "in the list and in the menu");
}

#[test]
fn the_phones_sheets_have_room_for_a_thumb() {
    let mut page = on_phone(live(true, &["Ana", "Bo"]));
    page.size = vec2(360.0, 640.0);
    page.settle();
    page.click("Call options");
    for name in [
        "Data use, Saver",
        "Layout, Focus",
        "Call security",
        "Face framing",
    ] {
        let at = page.node(name).map(rect).expect(name);
        assert!(at.height() >= 44.0 && at.width() >= 44.0, "{name}: {at:?}");
        assert!(at.left() >= 0.0 && at.right() <= 360.0, "{name}: {at:?}");
    }
    page.click("Done");
    page.expect_none("Face framing");
}

#[test]
fn a_held_finger_opens_the_phones_person_sheet() {
    let mut page = on_phone(live(true, &["Ana", "Bo"]));
    let pos = page.centre("Bo");
    let touch = |phase| Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    };
    // What a phone sends for a finger: the touch, and the main button with it.
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    page.frame(vec![
        touch(TouchPhase::Start),
        Event::PointerMoved(pos),
        button(true),
    ]);
    page.expect_none("Mute for me");
    page.settle();
    page.frame(vec![
        touch(TouchPhase::End),
        button(false),
        Event::PointerGone,
    ]);
    page.settle();
    page.expect("Mute for me");
}

#[test]
fn the_phones_person_sheet_mutes_and_removes() {
    let mut page = on_phone(live(true, &["Ana", "Bo"]));
    let tile = page.centre("Bo");
    page.click_at(tile, PointerButton::Secondary);
    let mut headings = page
        .nodes
        .iter()
        .filter(|node| node.role() == Role::Heading);
    assert!(headings.any(|node| name_of(node) == Some("Bo")));
    page.click("Mute for me");
    assert!(page.app.media.playback().voice_level(2).muted);
    page.click("Remove from call");
    assert_eq!(page.asked(), [crate::model::Action::Remove(2)]);
    page.expect_none("Mute for me");
}

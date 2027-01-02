//! The Effects panel: blur, filters, mirror and framing. The camera stays off throughout.

use eframe::egui::{PointerButton, vec2};
use veil_media::pick::Picked;
use veil_media::{Blur, Filter};

use super::{Folder, Page, live};
use crate::screens::panels::Panel;

fn in_call() -> Page {
    let mut page = Page::desktop();
    page.show_call(live(false, &["Ana Silva", "Bo"]));
    page
}

#[test]
fn effects_set_blur_filter_mirror_and_framing() {
    let mut page = in_call();
    page.click("Effects");
    page.click("Strong");
    assert_eq!(page.app.media.blur(), Blur::Strong);
    page.click("Warm");
    assert_eq!(page.app.media.filter(), Filter::Warm);
    assert!(page.is_on("Warm") && !page.is_on("No filter"));
    let (mirror, framing) = (page.app.media.mirror(), page.app.framing.enabled());
    page.click("Mirror my camera");
    page.click("Face framing");
    assert_eq!(page.app.media.mirror(), !mirror);
    assert_eq!(page.app.framing.enabled(), !framing);
}

#[test]
fn effects_stand_beside_the_people_and_never_on_them() {
    for size in [vec2(1280.0, 800.0), vec2(880.0, 600.0)] {
        let mut page = in_call();
        page.size = size;
        page.settle();
        let before = page.rect("Ana Silva");
        for button in ["Effects", "Audio settings", "Video settings"] {
            page.click(button);
            let edge = page.rect("Close panel").left() - 300.0;
            for name in ["Ana Silva", "Bo"] {
                assert!(page.rect(name).right() < edge, "{name} beside {button}");
            }
            page.click(button);
            page.expect_none("Close panel");
            assert_eq!(page.rect("Ana Silva"), before, "the stage comes back");
        }
    }
}

#[test]
fn one_panel_is_open_at_a_time() {
    let mut page = in_call();
    page.click("Chat");
    page.click("Effects");
    assert_eq!(page.view().panel, Some(Panel::Effects));
    assert!(page.is_on("Effects") && !page.is_on("Chat"));
    page.click("Audio settings");
    page.expect("Noise suppression");
    page.expect_none("Background blur");
}

#[test]
fn blur_strength_shows_only_while_blur_is_on() {
    let mut page = in_call();
    page.click("Effects");
    let sliders = |page: &Page| page.painted.iter().filter(|t| *t == "Strength").count();
    assert_eq!(sliders(&page), 1, "the filter's");
    page.click("Light");
    assert_eq!(sliders(&page), 2);
    page.click("Off");
    assert_eq!(sliders(&page), 1);
}

#[test]
fn blur_says_it_is_not_a_privacy_guarantee() {
    let mut page = in_call();
    page.click("Effects");
    page.hover("Strong");
    page.expect("Blur is not a privacy guarantee");
}

#[test]
fn every_effect_can_be_reached_in_a_short_window() {
    let folder = Folder::new("many-luts");
    let mut page = Page::desktop_in(&folder);
    for number in 0..25 {
        import(&page, &format!("Look {number}.cube"));
    }
    page.show_call(live(false, &["Ana Silva", "Bo"]));
    page.size = vec2(880.0, 600.0);
    page.settle();
    page.click("Effects");
    page.click("Light");
    let at = page.centre("Light");
    page.scroll_at(at);
    let framing = page.app.framing.enabled();
    page.click("Face framing");
    assert_eq!(page.app.framing.enabled(), !framing);
    page.expect("Import LUT…");
}

/// A call with one imported LUT, Teal, and the Effects menu open.
fn with_lut(folder: &Folder) -> Page {
    let mut page = Page::desktop_in(folder);
    import(&page, "Teal.cube");
    page.show_call(live(false, &["Ana Silva"]));
    page.click("Effects");
    page
}

fn import(page: &Page, file: &str) {
    let cube = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    let picked = Picked {
        name: file.to_owned(),
        bytes: cube.as_bytes().to_vec(),
    };
    page.app.luts.import(&picked).expect("a valid LUT");
}

#[test]
fn a_click_anywhere_on_a_lut_chooses_it() {
    for right in [false, true] {
        let folder = Folder::new("lut-corners");
        let mut page = with_lut(&folder);
        page.app.media.set_lut(None);
        page.settle();
        page.expect_none("Remove Teal");
        let cell = page.rect("Teal");
        let corner = if right {
            cell.right_top() + vec2(-10.0, 10.0)
        } else {
            cell.left_top() + vec2(10.0, 10.0)
        };
        page.click_at(corner, PointerButton::Primary);
        let look = page.app.media.lut().map(|look| look.name);
        assert_eq!(look.as_deref(), Some("Teal"));
        assert_eq!(page.app.luts.names(), ["Teal"]);
        assert!(!page.app.luts.is_favourite("Teal"));
    }
}

#[test]
fn the_lut_in_use_can_be_starred_and_removed() {
    let folder = Folder::new("lut-in-use");
    let mut page = with_lut(&folder);
    page.click("Teal");
    page.click("Star Teal");
    assert!(page.app.luts.is_favourite("Teal"));
    page.click("Remove Teal");
    assert!(page.app.luts.names().is_empty());
    assert!(page.app.media.lut().is_none());
}

//! How the call fits: the smallest window, a narrow phone, long names, large text and a language
//! read from the right.

use eframe::egui::{Color32, ColorImage, Rect, TextureOptions, Vec2, pos2, vec2};

use super::{CallStatus, Page, live, waiting};
use crate::i18n::{Lang, set_current, tr};
use crate::parts::layout::rtl;

const LONG: &str =
    "Bartholomew Featherstonehaugh-Cholmondeley of the Northern Regional Planning Team";
const DESKTOP: [&str; 9] = [
    "Unmute",
    "Audio settings",
    "Start video",
    "Video settings",
    "Share",
    "Raise",
    "Chat",
    "People",
    "Leave",
];
const PHONE: [&str; 9] = [
    "Encrypted",
    "Share",
    "Flip",
    "Unmute",
    "Start video",
    "Chat",
    "People and lobby",
    "Call options",
    "Leave",
];

impl Page {
    fn place(&self, name: &str) -> Rect {
        let bounds = self.node(name).and_then(|node| node.bounds());
        let b = bounds.unwrap_or_else(|| panic!("no control named {name:?}"));
        Rect::from_min_max(
            pos2(b.x0 as f32, b.y0 as f32),
            pos2(b.x1 as f32, b.y1 as f32),
        )
    }

    /// Person `id`'s camera is on, sending a picture of this size.
    pub(super) fn show_picture(&mut self, id: u32, size: [usize; 2]) {
        let image = ColorImage::filled(size, Color32::GRAY);
        let texture = self
            .ctx
            .load_texture("camera", image, TextureOptions::LINEAR);
        self.app.remote.insert(id, texture);
        self.view().call.participants[id as usize].camera = true;
        self.settle();
    }

    /// Every control on the page, in order along the row, and apart.
    fn expect_apart(&self, names: &[&str]) {
        let page = Rect::from_min_size(pos2(0.0, 0.0), self.size);
        let places: Vec<_> = names.iter().map(|name| self.place(name)).collect();
        for (i, place) in places.iter().enumerate() {
            assert!(page.contains_rect(*place), "{} at {place:?}", names[i]);
            for (j, other) in places.iter().enumerate().skip(i + 1) {
                assert!(
                    !place.shrink(0.5).intersects(*other),
                    "{} covers {}",
                    names[i],
                    names[j]
                );
            }
        }
    }
}

fn sized(mut page: Page, size: Vec2) -> Page {
    page.size = size;
    page.settle();
    page
}

#[test]
fn the_bar_is_whole_and_in_the_middle_in_the_smallest_window() {
    let mut page = sized(Page::desktop(), vec2(880.0, 600.0));
    page.show_call(live(true, &["Ana", "Bo"]));
    page.expect_apart(&DESKTOP);
    assert_eq!(page.place("Leave").height(), 48.0, "Leave is on one line");
    let level = page.place("Unmute").center().y - page.place("Share").center().y;
    assert!(level.abs() < 0.5, "the buttons stand on one line");
    let left = page.place("Unmute").left() - 8.0;
    let right = 880.0 - page.place("Leave").right();
    assert!((left - right).abs() < 2.0, "{left} and {right}");
}

#[test]
fn a_narrow_phone_keeps_every_button_whole_and_easy_to_press() {
    for width in [360.0, 390.0, 412.0] {
        let mut page = sized(Page::phone(), vec2(width, 740.0));
        let mut call = live(true, &["Ana", "Bo"]);
        call.demo = true;
        call.title = LONG.to_owned();
        page.show_call(call);
        page.expect_apart(&PHONE);
        for name in PHONE {
            let size = page.place(name).size();
            assert!(size.min_elem() >= 44.0, "{name} is {size:?} at {width}");
        }
    }
}

#[test]
fn long_names_are_cut_and_never_push_a_control_off() {
    for (page, controls) in [
        (sized(Page::desktop(), vec2(880.0, 600.0)), &DESKTOP[..8]),
        (sized(Page::phone(), vec2(360.0, 740.0)), &PHONE[..6]),
    ] {
        let mut page = page;
        let mut call = live(true, &[LONG, "Bo"]);
        call.title = LONG.to_owned();
        call.lobby.push(waiting(8, LONG));
        page.show_call(call);
        page.expect_apart(controls.split_last().expect("some").1);
        page.expect_apart(&["Encrypted", "Admit", "Leave"]);
        assert!(page.node(LONG).is_some(), "the whole title is spoken");
    }
}

#[test]
fn large_text_keeps_the_header_and_the_bar_whole() {
    let mut page = sized(Page::desktop(), vec2(1280.0, 800.0));
    page.ctx.set_zoom_factor(1.4);
    let mut call = live(true, &["Ana", "Bo"]);
    call.title = LONG.to_owned();
    page.show_call(call);
    page.expect_apart(&["Encrypted", "Unmute", "Leave"]);
}

#[test]
fn hebrew_runs_from_the_right() {
    for (page, first, last) in [
        (Page::desktop(), "Unmute", "Leave"),
        (Page::phone(), "Unmute", "Leave"),
    ] {
        let mut page = page;
        set_current(Lang::He);
        assert!(rtl());
        let mut call = live(true, &["Ana", "Bo"]);
        call.status = CallStatus::Reconnecting;
        call.lobby.push(waiting(8, "Priya"));
        page.show_call(call);
        let mirrored = page.place(tr(first)).left() > page.place(tr(last)).right();
        let header = page.place("Team call").left() >= page.place(tr("Encrypted")).right();
        page.expect(tr("Reconnecting to the host…"));
        let line = crate::i18n::trf("{name} is waiting", &[("name", "Priya")]);
        let (line, admit) = (page.place(&line), page.place(tr("Admit")));
        let off_centre = (line.right() + admit.left() - page.size.x) / 2.0;
        set_current(Lang::En);
        assert!(line.left() > admit.right(), "the words come first");
        assert!(off_centre.abs() < 1.0, "the note hugs its words");
        assert!(mirrored, "the microphone is the first from the right");
        assert!(header, "the title is right of the lock");
    }
}

#[test]
fn with_no_cameras_on_everyone_gets_the_same_card() {
    for page in [Page::desktop(), Page::phone()] {
        let mut page = page;
        page.show_call(live(true, &["Ana", "Bo", "Cy", "Di"]));
        let size = page.place("Ana").size();
        assert!((page.place("Bo").size() - size).length() < 1.0);
        assert!((page.place("Cy").size() - size).length() < 1.0);
    }
}

#[test]
fn an_upright_phones_picture_keeps_its_shape() {
    for page in [Page::desktop(), Page::phone()] {
        let mut page = page;
        page.show_call(live(true, &["Ana", "Bo"]));
        page.show_picture(1, [90, 160]);
        let ana = page.place("Ana").size();
        assert!((ana.x / ana.y - 9.0 / 16.0).abs() < 0.02, "{ana:?}");
        let bo = page.place("Bo").size();
        assert!((bo.x / bo.y - 16.0 / 9.0).abs() < 0.02, "{bo:?}");
    }
}

//! How the call fits: the smallest window, a narrow phone, long names and large text.

use eframe::egui::{Color32, ColorImage, Rect, TextureOptions, Vec2, pos2, vec2};

use super::{Page, live, waiting};

const LONG: &str =
    "Bartholomew Featherstonehaugh-Cholmondeley of the Northern Regional Planning Team";
const DESKTOP: [&str; 11] = [
    "Unmute",
    "Audio settings",
    "Start video",
    "Video settings",
    "Share",
    "Raise",
    "Effects",
    "Chat",
    "People",
    "More",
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
        page.expect_apart(controls);
        page.expect_apart(&["Encrypted", "Admit", "Leave"]);
        assert!(page.node(LONG).is_some(), "the whole title is spoken");
    }
}

#[test]
fn large_text_keeps_the_header_and_the_bar_whole() {
    let mut page = sized(Page::desktop(), vec2(1280.0, 800.0));
    let mut call = live(true, &["Ana", "Bo"]);
    call.title = LONG.to_owned();
    page.show_call(call);
    page.larger_text(1.4);
    page.expect_apart(&["Encrypted", "Unmute", "Leave"]);
    page.expect_apart(&DESKTOP);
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

#[test]
fn a_wide_phone_keeps_its_bar_in_the_middle() {
    for width in [360.0, 430.0, 800.0] {
        let mut page = sized(Page::phone(), vec2(width, 740.0));
        page.show_call(live(true, &["Ana", "Bo"]));
        let left = page.place("Unmute").left();
        let right = width - page.place("Leave").right();
        assert!((left - right).abs() < 1.0, "{left} and {right} at {width}");
        let gap = page.place("Start video").left() - page.place("Unmute").right();
        assert!(gap <= 12.5, "{gap} at {width}");
    }
}

#[test]
fn the_phones_stats_fit_a_narrow_screen() {
    use crate::engine::stats::{LinkRow, Stats};
    use crate::model::LinkPath;
    let mut page = sized(Page::phone(), vec2(360.0, 740.0));
    let mut call = live(false, &[LONG]);
    call.participants[1].path = LinkPath::Punched;
    page.show_call(call);
    page.draw = |app, ui| {
        let crate::app::Screen::Call(view) = &app.screen else {
            return;
        };
        let links = vec![LinkRow {
            id: Some(1),
            path: LinkPath::Punched,
            ipv6: true,
            rtt: std::time::Duration::from_millis(1_234),
            loss: Some(12.5),
            down_kbps: None,
            up_kbps: Some(1_200),
        }];
        let stats = Stats {
            links,
            ..Stats::default()
        };
        let shown = crate::screens::stats::Shown {
            call: &view.call,
            stats: &stats,
            levels: &std::collections::HashMap::new(),
            mic: None,
            sharing: false,
        };
        crate::screens::stats::sheet(ui, &shown);
    };
    page.settle();
    let name = crate::screens::stats::short_name(LONG);
    let cells = [&*name, "Punched, IPv6", "1234 ms", "12.5%"];
    page.expect_apart(&cells);
    // Inside the sheet's own margins, because the name gave way.
    for cell in cells {
        let at = page.place(cell);
        let inside = at.left() >= 20.0 - 0.5 && at.right() <= 340.0 + 0.5;
        assert!(inside, "{cell} at {at:?}");
    }
    let start = name.trim_end_matches('…');
    let cut = |line: &String| line.ends_with('…') && start.starts_with(line.trim_end_matches('…'));
    assert!(page.visible.iter().any(|line| *line != name && cut(line)));
}

#[cfg(windows)]
#[test]
fn the_stats_table_reads_in_the_direction_of_the_screen() {
    use crate::parts::layout::Form;
    use crate::parts::testing::{Bench, named};
    for mirrored in [false, true] {
        let call = live(false, &["Ana"]);
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let found = bench.nodes(|ui| {
            let shown = crate::screens::stats::Shown {
                call: &call,
                stats: &crate::engine::stats::Stats::default(),
                levels: &std::collections::HashMap::new(),
                mic: None,
                sharing: false,
            };
            crate::screens::stats::overlay(ui, ui.max_rect(), &shown);
        });
        let (path, sound) = (named(&found, "Path").rect, named(&found, "Sound").rect);
        assert_eq!(path.left() < sound.left(), !mirrored);
    }
}

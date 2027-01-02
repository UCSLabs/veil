use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named};
use eframe::egui::{ColorImage, Key, Role, TextStyle, vec2};

fn picker() -> SharePicker {
    SharePicker {
        tab: Tab::Application,
        step: Step::Choose,
        selected: None,
        crop: None,
        drag_from: None,
        preview: None,
        thumbnails: HashMap::new(),
        with_sound: false,
        around: 0.0,
    }
}

fn shown() -> Shown {
    let names = [
        "Slides · Q4 plan",
        "Browser · docs",
        "Notes",
        "Terminal",
        "Mail",
    ];
    let mut choices: Vec<_> = (1..)
        .zip(names)
        .map(|(id, label)| ScreenChoice {
            source: ScreenSource::Window(id),
            label: label.into(),
        })
        .collect();
    choices.push(ScreenChoice {
        source: ScreenSource::Monitor(1),
        label: "Display 1".into(),
    });
    Shown {
        choices: Some(choices),
        error: None,
        sharing: false,
        sound: Some(SoundSupport::Ready),
    }
}

fn nodes(bench: &mut Bench, picker: &mut SharePicker, shown: &Shown) -> Vec<Node> {
    // The picker measures itself on the first frames.
    for _ in 0..3 {
        bench.frame(|ui| {
            picker.draw(ui, shown);
        });
    }
    bench.nodes(|ui| {
        picker.draw(ui, shown);
    })
}

/// Clicks the control called `name` and returns what the picker made of it.
fn click(
    bench: &mut Bench,
    picker: &mut SharePicker,
    shown: &Shown,
    name: &str,
) -> (Clicked, bool) {
    let found = nodes(bench, picker, shown);
    bench.click(named(&found, name).rect.center());
    let mut result = (Clicked::default(), true);
    bench.frame(|ui| result = picker.draw(ui, shown));
    result
}

#[test]
fn a_crop_keeps_its_fractions() {
    let rect = Rect::from_min_max(pos2(0.25, 0.5), pos2(0.75, 1.0));
    let crop = to_crop(rect);
    assert_eq!(
        (crop.left, crop.top, crop.right, crop.bottom),
        (0.25, 0.5, 0.75, 1.0)
    );
}

#[test]
fn each_tab_holds_its_own_sources() {
    assert!(Tab::Screen.holds(ScreenSource::Monitor(1)));
    assert!(!Tab::Screen.holds(ScreenSource::Window(1)));
    assert!(Tab::Application.holds(ScreenSource::Window(1)));
    assert!(!Tab::Application.holds(ScreenSource::Monitor(1)));
}

#[test]
fn thumbnails_fill_the_width_of_the_grid() {
    let (columns, width) = sources::grid_columns(792.0);
    assert_eq!(columns, 3);
    assert!((width * 3.0 + 40.0 - 792.0).abs() < 0.01);
    assert_eq!(sources::grid_columns(100.0), (1, 100.0));
}

#[test]
fn the_bar_is_told_what_was_chosen() {
    assert_eq!(What::of(ScreenSource::Monitor(1), false), What::Screen);
    assert_eq!(What::of(ScreenSource::Window(1), false), What::Application);
    assert_eq!(What::of(ScreenSource::Window(1), true), What::Area);
    assert_eq!(What::of(ScreenSource::Picked(1), false), What::Unknown);
    let ctx = egui::Context::default();
    assert_eq!(what::current(&ctx), What::Unknown);
    what::remember(&ctx, What::Application);
    assert_eq!(what::current(&ctx), What::Application);
}

#[test]
#[allow(clippy::panic)]
fn share_waits_for_a_choice() {
    let mut bench = Bench::new(Form::Desktop, false);
    let (mut picker, shown) = (picker(), shown());
    let found = nodes(&mut bench, &mut picker, &shown);
    let share = found
        .iter()
        .rfind(|node| node.name == "Share" && node.role == Role::Button);
    let Some(share) = share else {
        panic!("no Share button in {found:#?}");
    };
    assert!(share.disabled);
    assert!(named(&found, "Select area").disabled);
    let at = share.rect.center();
    bench.click(at);
    let mut clicked = Clicked::default();
    bench.frame(|ui| clicked = picker.draw(ui, &shown).0);
    assert!(!clicked.share);

    let (clicked, open) = click(&mut bench, &mut picker, &shown, "Notes");
    assert!(open && !clicked.share, "a press only chooses");
    assert_eq!(clicked.pick, Some(ScreenSource::Window(3)));
    picker.selected = clicked.pick;
    let found = nodes(&mut bench, &mut picker, &shown);
    assert_eq!(named(&found, "Notes").toggled, Some(true));
    assert_eq!(named(&found, "Terminal").toggled, Some(false));
    bench.click(at);
    let mut clicked = Clicked::default();
    bench.frame(|ui| clicked = picker.draw(ui, &shown).0);
    assert!(clicked.share);
}

#[test]
fn each_way_out_shares_nothing() {
    let shown = shown();
    for name in ["Cancel", "Close"] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut picker = picker();
        picker.selected = Some(ScreenSource::Window(1));
        let (clicked, open) = click(&mut bench, &mut picker, &shown, name);
        assert!(clicked.close || !open, "{name}");
        assert!(!clicked.share, "{name}");
    }
    let mut bench = Bench::new(Form::Desktop, false);
    let mut picker = picker();
    nodes(&mut bench, &mut picker, &shown);
    bench.press(Key::Escape);
    bench.frame(|ui| assert!(!picker.draw(ui, &shown).1));
}

#[test]
fn the_tabs_and_the_sound_switch_change_the_picker() {
    let mut bench = Bench::new(Form::Desktop, false);
    let (mut picker, shown) = (picker(), shown());
    click(&mut bench, &mut picker, &shown, "Computer sound");
    assert!(picker.with_sound);
    click(
        &mut bench,
        &mut picker,
        &shown,
        "Choose what to share, Screen",
    );
    let found = nodes(&mut bench, &mut picker, &shown);
    named(&found, "Display 1");
    assert!(!found.iter().any(|node| node.name == "Notes"));
}

#[test]
fn sound_that_cannot_be_shared_is_off_and_says_why() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut picker = picker();
    picker.with_sound = true;
    let shown = Shown {
        sound: Some(SoundSupport::Unavailable("Needs PipeWire")),
        ..shown()
    };
    let found = nodes(&mut bench, &mut picker, &shown);
    let switch = named(&found, "Computer sound");
    assert!(switch.disabled && switch.toggled == Some(false));
    assert!(!picker.with_sound);
    named(&found, "Computer sound · Needs PipeWire");
}

#[test]
fn an_empty_tab_is_said_and_a_failure_takes_its_place() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut picker = picker();
    let empty = Shown {
        choices: Some(Vec::new()),
        ..shown()
    };
    named(&nodes(&mut bench, &mut picker, &empty), "Nothing here to share");
    let shown = Shown {
        choices: Some(Vec::new()),
        error: Some("Cannot capture this. Check that Veil may record the screen.".into()),
        ..shown()
    };
    let found = nodes(&mut bench, &mut picker, &shown);
    assert!(!found.iter().any(|n| n.name == "Nothing here to share"));
    assert!(
        named(
            &found,
            "Cannot capture this. Check that Veil may record the screen."
        )
        .live
    );
}

#[test]
fn the_actions_stay_on_a_small_window_and_with_large_text() {
    for (size, scale) in [
        (vec2(880.0, 600.0), 1.0),
        (vec2(1024.0, 640.0), 1.5),
        (vec2(1280.0, 800.0), 2.0),
    ] {
        for mirrored in [false, true] {
            let mut bench = Bench::new(Form::Desktop, mirrored);
            bench.size = size;
            bench.ctx.global_style_mut(|style| {
                if let Some(body) = style.text_styles.get_mut(&TextStyle::Body) {
                    body.size *= scale;
                }
            });
            let mut picker = picker();
            let found = nodes(&mut bench, &mut picker, &shown());
            let cancel = named(&found, "Cancel").rect;
            let sound = named(&found, "Computer sound").rect;
            let area = named(&found, "Select area").rect;
            for rect in [cancel, sound, area] {
                assert!(
                    rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() <= size.y,
                    "{rect:?} at {size:?} and {scale}"
                );
            }
            assert!(
                !cancel.intersects(area) && !sound.intersects(cancel) && !sound.intersects(area)
            );
            assert_eq!(cancel.left() < area.left(), !mirrored);
        }
    }
}

#[test]
fn a_shared_screen_is_drawn_whole_and_named() {
    let mut bench = Bench::new(Form::Desktop, false);
    let picture = ColorImage::filled([160, 90], theme_white());
    let texture = bench
        .ctx
        .load_texture("picture", picture, TextureOptions::LINEAR);
    let rect = Rect::from_min_size(pos2(28.0, 76.0), vec2(960.0, 700.0));
    let found = bench.nodes(|ui| stage(ui, rect, (texture.id(), [160, 90]), "Amara is sharing"));
    let screen = named(&found, "Amara is sharing");
    assert_eq!((screen.role, screen.rect), (Role::Image, rect));
}

fn theme_white() -> egui::Color32 {
    crate::theme::TEXT
}

/// No window has this number, so a share of it starts and then gives up by itself.
const NO_WINDOW: ScreenSource = ScreenSource::Window(u32::MAX);

fn app() -> (egui::Context, VeilApp) {
    let ctx = egui::Context::default();
    let app = VeilApp::open(&ctx, None, None, false);
    (ctx, app)
}

fn pressed(pick: Option<ScreenSource>, share: bool) -> Clicked {
    Clicked {
        pick,
        share,
        ..Clicked::default()
    }
}

#[test]
fn a_new_source_clears_the_area_and_the_same_one_keeps_it() {
    let (ctx, mut app) = app();
    let area = Some(Rect::from_min_max(pos2(0.1, 0.1), pos2(0.5, 0.5)));
    let mut picker = picker();
    picker.selected = Some(ScreenSource::Window(1));
    picker.crop = area;
    let same = pressed(Some(ScreenSource::Window(1)), false);
    assert!(picker.apply(&mut app, &ctx, same, false));
    assert_eq!(picker.crop, area);
    let other = pressed(Some(ScreenSource::Window(2)), false);
    assert!(picker.apply(&mut app, &ctx, other, false));
    assert_eq!(picker.selected, Some(ScreenSource::Window(2)));
    assert_eq!(picker.crop, None);
    assert!(!app.share.is_sharing(), "a press only chooses");
}

#[test]
fn share_starts_and_the_bar_knows_what_while_closing_leaves_it_alone() {
    let (ctx, mut app) = app();
    // A double press chooses and shares in one.
    let open = picker().apply(&mut app, &ctx, pressed(Some(NO_WINDOW), true), false);
    assert!(!open && app.share.is_sharing());
    assert_eq!(what::current(&ctx), What::Application);
    for dismissed in [false, true] {
        let clicked = Clicked {
            close: !dismissed,
            ..Clicked::default()
        };
        assert!(!picker().apply(&mut app, &ctx, clicked, dismissed));
        assert!(app.share.is_sharing(), "only Switch changes a live share");
    }
    app.share.stop();
}

#[test]
fn a_source_you_cannot_see_is_not_shared() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut shown = shown();
    let mut picker = picker();
    picker.selected = Some(ScreenSource::Window(1));
    nodes(&mut bench, &mut picker, &shown);
    assert_eq!(picker.selected, Some(ScreenSource::Window(1)));
    click(
        &mut bench,
        &mut picker,
        &shown,
        "Choose what to share, Screen",
    );
    nodes(&mut bench, &mut picker, &shown);
    assert_eq!(picker.selected, None, "it is on the other tab");

    picker.tab = Tab::Application;
    picker.selected = Some(ScreenSource::Window(1));
    if let Some(all) = &mut shown.choices {
        all.retain(|choice| choice.source != ScreenSource::Window(1));
    }
    nodes(&mut bench, &mut picker, &shown);
    assert_eq!(picker.selected, None, "its window closed");

    picker.step = Step::SelectArea;
    picker.selected = Some(ScreenSource::Window(1));
    let mut clicked = Clicked::default();
    bench.frame(|ui| clicked = picker.draw(ui, &shown).0);
    assert!(clicked.step == Some(Step::Choose), "back to the list");

    // Picked in the desktop's own chooser, so it is in no list.
    picker.selected = Some(ScreenSource::Picked(7));
    nodes(&mut bench, &mut picker, &shown);
    assert_eq!(picker.selected, Some(ScreenSource::Picked(7)));
}

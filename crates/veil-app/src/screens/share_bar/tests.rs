use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named, nodes};
use eframe::egui::TextStyle;

const SOUND: Sound = Sound {
    muted: false,
    level: 1.0,
    meter: 0.6,
};

/// A bench the size of the bar's own window.
fn bench(what: What, sound: Option<Sound>, mirrored: bool, scale: f32) -> Bench {
    let mut bench = Bench::new(Form::Desktop, mirrored);
    bench.ctx.global_style_mut(|style| {
        if let Some(body) = style.text_styles.get_mut(&TextStyle::Body) {
            body.size *= scale;
        }
    });
    let mut size = vec2(0.0, 0.0);
    bench.frame(|ui| size = Widths::of(ui, what, sound.is_some()).window());
    bench.size = size;
    bench
}

/// Draws the bar over the whole window, as its own window does.
fn frame(bench: &mut Bench, what: What, sound: Option<Sound>) -> (Vec<Node>, Option<Pressed>) {
    let mut pressed = None;
    let output = bench.frame(|ui| {
        let area = Rect::from_min_size(Pos2::ZERO, ui.ctx().content_rect().size());
        let mut child = ui.new_child(UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        pressed = draw(&mut child, what, sound, INCLUDE);
    });
    (nodes(&output), pressed)
}

#[test]
fn it_says_what_is_shared_and_whether_sound_is() {
    for (what, says) in [
        (What::Screen, "Sharing screen"),
        (What::Application, "Sharing app"),
        (What::Area, "Sharing area"),
        (What::Unknown, "Sharing"),
    ] {
        let mut without = bench(what, None, false, 1.0);
        let found = frame(&mut without, what, None).0;
        named(&found, says);
        named(&found, "Sound off");
        let mut with = bench(what, Some(SOUND), false, 1.0);
        let found = frame(&mut with, what, Some(SOUND)).0;
        named(&found, says);
        assert_eq!(named(&found, "Computer sound").toggled, Some(true));
        assert!(!found.iter().any(|node| node.name == "Sound off"));
    }
}

#[test]
fn every_group_fits_its_window_in_both_directions() {
    for sound in [None, Some(SOUND)] {
        for mirrored in [false, true] {
            for scale in [1.0, 1.5, 2.0] {
                let mut bench = bench(What::Screen, sound, mirrored, scale);
                let found = frame(&mut bench, What::Screen, sound).0;
                let mut last = named(&found, "Sharing screen").rect;
                for name in ["Change", "Hide", "Stop"] {
                    let rect = named(&found, name).rect;
                    assert!(!rect.intersects(last), "{name} meets the one before");
                    assert_eq!(rect.center().x > last.center().x, !mirrored);
                    assert!(rect.height() >= 32.0);
                    last = rect;
                }
                let spare = if mirrored {
                    last.left()
                } else {
                    bench.size.x - last.right()
                };
                for name in ["Computer sound", "Share sound volume"] {
                    if sound.is_some() {
                        let middle = named(&found, name).rect.center().y;
                        assert!(
                            (middle - bench.size.y / 2.0).abs() <= 1.0,
                            "{name}: {middle}"
                        );
                    }
                }
                assert!((spare - S3).abs() <= 2.0, "{spare} at {scale}");
            }
        }
    }
}

#[test]
fn the_bar_fits_a_small_laptop_screen() {
    for mirrored in [false, true] {
        assert!(bench(What::Screen, Some(SOUND), mirrored, 1.0).size.x <= 1_024.0);
    }
}

#[test]
fn each_control_does_what_it_says() {
    for (name, wanted) in [
        ("Change", Pressed::Change),
        ("Hide", Pressed::Hide),
        ("Stop", Pressed::Stop),
        ("Computer sound", Pressed::Mute(true)),
    ] {
        let mut bench = bench(What::Screen, Some(SOUND), false, 1.0);
        let (found, pressed) = frame(&mut bench, What::Screen, Some(SOUND));
        assert_eq!(pressed, None);
        bench.click(named(&found, name).rect.center());
        assert_eq!(frame(&mut bench, What::Screen, Some(SOUND)).1, Some(wanted));
    }
}

#[test]
fn muted_reads_as_off_and_can_be_undone() {
    let muted = Some(Sound {
        muted: true,
        ..SOUND
    });
    let mut bench = bench(What::Screen, muted, false, 1.0);
    let found = frame(&mut bench, What::Screen, muted).0;
    let switch = named(&found, "Computer sound");
    assert_eq!(switch.toggled, Some(false));
    bench.click(switch.rect.center());
    let pressed = frame(&mut bench, What::Screen, muted).1;
    assert_eq!(pressed, Some(Pressed::Mute(false)));
}

#[test]
fn the_bar_keeps_its_place_when_what_it_says_changes() {
    let ctx = egui::Context::default();
    let open = |width| {
        let mut input = egui::RawInput::default();
        if let Some(viewport) = input.viewports.get_mut(&ViewportId::ROOT) {
            viewport.monitor_size = Some(vec2(1_000.0, 800.0));
        }
        let mut at = Pos2::ZERO;
        let mut output = ctx.run_ui(input, |ui| at = place(ui.ctx(), width));
        output.textures_delta.clear();
        at
    };
    assert_eq!(open(400.0), pos2(300.0, TOP));
    assert_eq!(open(500.0), pos2(300.0, TOP), "not moved by its width");
    what::remember(&ctx, What::Area);
    // Nothing is shared, so the bar's place and what it said go.
    let app = VeilApp::open(&ctx, None, None, false);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show(&app, ui.ctx()));
    output.textures_delta.clear();
    assert_eq!(what::current(&ctx), What::Unknown);
    assert_eq!(open(500.0), pos2(250.0, TOP), "the next share starts afresh");
}

#[test]
fn any_sound_lights_a_bar_and_silence_none() {
    assert_eq!(lit_bars(0.0), 0);
    assert_eq!(lit_bars(0.01), 1);
    assert_eq!(lit_bars(1.0), BARS);
    assert_eq!(lit_bars(4.0), BARS);
}

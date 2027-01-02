use super::*;
use crate::model::{Call, Participant};
use crate::parts::testing::{Bench, Node, named};
use crate::screens::bento;
use crate::screens::call::CallView;
use eframe::egui::pos2;
use std::time::Instant;

const NORMAL: ShareLevel = ShareLevel {
    volume: 1.0,
    muted: false,
};

fn picture(width: f32, height: f32) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height))
}

fn drawn(bench: &mut Bench, rect: Rect, shown: Shown) -> Vec<Node> {
    bench.nodes(|ui| {
        strip(ui, rect, shown);
    })
}

fn has(found: &[Node], name: &str) -> bool {
    found.iter().any(|node| node.name == name)
}

#[test]
fn your_share_always_says_whether_sound_goes_with_it() {
    let muted = ShareLevel {
        muted: true,
        ..NORMAL
    };
    for (shown, says) in [
        (Shown::Silent(AGAIN), "Sound off"),
        (Shown::Yours(NORMAL), "Sending sound"),
        (Shown::Yours(muted), "Sound muted"),
    ] {
        let mut bench = Bench::new(Form::Desktop, false);
        let found = drawn(&mut bench, picture(800.0, 450.0), shown);
        named(&found, says);
        assert_eq!(has(&found, "Computer sound"), says != "Sound off");
    }
}

#[test]
fn sound_that_cannot_be_sent_gives_the_reason_not_a_way_to_include_it() {
    let why = SoundSupport::Unavailable("Not on this computer");
    assert_eq!(why_silent(Some(why), AGAIN), "Not on this computer");
    assert_eq!(why_silent(Some(SoundSupport::Ready), AGAIN), AGAIN);
    assert!(!AGAIN.contains("Change"), "the call window has no Change");
}

#[test]
fn the_strip_is_in_the_top_corner_at_the_end_of_the_line() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let found = drawn(&mut bench, picture(800.0, 450.0), Shown::Theirs(NORMAL));
        let mute = named(&found, "Shared sound").rect;
        let level = named(&found, "Share volume").rect;
        let strip = S3..=S3 + Form::Desktop.target() + 2.0 * S1;
        assert!(strip.contains(&mute.top()) && strip.contains(&level.bottom()));
        assert_eq!(level.center().x > 400.0, !mirrored);
        assert_eq!(level.center().x > mute.center().x, !mirrored);
    }
}

#[test]
fn a_small_picture_loses_the_volume_first_then_the_strip() {
    for form in [Form::Desktop, Form::Phone] {
        let mut bench = Bench::new(form, false);
        let found = drawn(&mut bench, picture(100.0, 170.0), Shown::Theirs(NORMAL));
        let mute = named(&found, "Shared sound").rect;
        assert!(mute.width() >= form.target() && mute.height() >= form.target());
        assert!(!has(&found, "Share volume"));
        let found = drawn(&mut bench, picture(100.0, 60.0), Shown::Theirs(NORMAL));
        assert!(!has(&found, "Shared sound"));
    }
}

#[test]
fn the_button_mutes_and_keeps_the_volume() {
    let level = ShareLevel {
        volume: 0.4,
        muted: false,
    };
    for (shown, name) in [
        (Shown::Theirs(level), "Shared sound"),
        (Shown::Yours(level), "Computer sound"),
    ] {
        let mut bench = Bench::new(Form::Desktop, false);
        let rect = picture(800.0, 450.0);
        let found = drawn(&mut bench, rect, shown);
        let button = named(&found, name);
        assert_eq!(button.toggled, Some(true));
        bench.click(button.rect.center());
        let mut changed = None;
        bench.frame(|ui| changed = strip(ui, rect, shown));
        let muted = ShareLevel {
            muted: true,
            ..level
        };
        assert_eq!(changed, Some(muted));
    }
}

#[test]
fn your_own_strip_changes_what_you_send_and_is_not_on_the_phone() {
    let rect = picture(800.0, 450.0);
    let mut bench = Bench::new(Form::Desktop, false);
    let app = VeilApp::open(&bench.ctx, None, None, false);
    let state = app.share.sound.state();
    let found = bench.nodes(|ui| overlay(ui, rect, &app, Owner::You));
    named(&found, SOUND_OFF);
    state.pretend_on();
    let found = bench.nodes(|ui| overlay(ui, rect, &app, Owner::You));
    bench.click(named(&found, "Computer sound").rect.center());
    bench.frame(|ui| overlay(ui, rect, &app, Owner::You));
    assert!(state.muted());
    assert_eq!(app.media.playback().share_level(0), NORMAL, "nothing you hear changes");

    let mut phone = Bench::new(Form::Phone, false);
    let found = phone.nodes(|ui| overlay(ui, rect, &app, Owner::You));
    assert!(!has(&found, SOUND_OFF) && !has(&found, "Computer sound"));
}

/// The call's stage while Amara shares a screen, with sound if `sounding`.
fn watching(bench: &mut Bench, sounding: bool) -> (VeilApp, CallView) {
    let mut app = VeilApp::open(&bench.ctx, None, None, false);
    let mut call = Call::live("Team call".into(), "Jo", false, Instant::now());
    call.participants.push(Participant {
        id: 1,
        name: "Amara".into(),
        is_you: false,
        ..call.participants[0].clone()
    });
    let mut view = CallView::new(call, None);
    app.upload_remote(vec![(
        crate::engine::screen_key(1),
        crate::convert::Rgba {
            width: 160,
            height: 90,
            pixels: vec![240; 160 * 90 * 4],
        },
    )]);
    view.sharers.push(1);
    if sounding {
        view.sounding.push(1);
    }
    (app, view)
}

fn stage(bench: &mut Bench, app: &VeilApp, view: &mut CallView) -> Vec<Node> {
    // Long enough for the tiles to settle.
    for _ in 0..30 {
        bench.frame(|ui| {
            let area = ui.max_rect();
            bento::show(view, app, ui, area, false);
        });
    }
    bench.nodes(|ui| {
        let area = ui.max_rect();
        bento::show(view, app, ui, area, false);
    })
}

#[test]
fn someone_elses_share_is_named_and_its_volume_is_yours_alone() {
    for form in [Form::Desktop, Form::Phone] {
        let mut bench = Bench::new(form, false);
        let (app, mut view) = watching(&mut bench, true);
        let found = stage(&mut bench, &app, &mut view);
        named(&found, "Amara is sharing");
        bench.click(named(&found, "Shared sound").rect.center());
        let found = stage(&mut bench, &app, &mut view);
        assert_eq!(named(&found, "Shared sound").toggled, Some(false));
        let level = app.media.playback().share_level(1);
        assert_eq!(
            level,
            ShareLevel {
                muted: true,
                ..NORMAL
            }
        );
        assert!(!app.share.sound.state().muted(), "nothing you send changes");
    }
}

#[test]
fn a_share_without_sound_has_no_sound_controls() {
    let mut bench = Bench::new(Form::Desktop, false);
    let (app, mut view) = watching(&mut bench, false);
    let found = stage(&mut bench, &app, &mut view);
    named(&found, "Amara is sharing");
    assert!(!has(&found, "Shared sound"));
}

use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named};
use crate::model::Call;
use eframe::egui::{Key, TextStyle};
use std::time::Instant;
use veil_media::screen::ScreenSource;

const SOUND: ShareLevel = ShareLevel {
    muted: false,
    volume: 1.0,
};

fn sheet(bench: &mut Bench, why: Option<&str>) -> Vec<Node> {
    let mut with_sound = false;
    bench.nodes(|ui| {
        asking(ui, &mut with_sound, why);
    })
}

fn strip_nodes(bench: &mut Bench, sound: Option<ShareLevel>) -> Vec<Node> {
    bench.nodes(|ui| {
        sharing(ui, sound);
    })
}

#[test]
fn the_sheet_starts_or_closes_and_sound_starts_off() {
    for (name, wanted) in [("Start sharing", Asked::Start), ("Cancel", Asked::Cancel)] {
        let mut bench = Bench::new(Form::Phone, false);
        let found = sheet(&mut bench, None);
        assert_eq!(named(&found, "Include phone sound").toggled, Some(false));
        let button = named(&found, name).rect;
        assert!(button.height() >= 44.0 && button.bottom() <= bench.size.y);
        bench.click(button.center());
        let mut asked = Asked::Nothing;
        bench.frame(|ui| asked = asking(ui, &mut false, None));
        assert_eq!(asked, wanted);
    }
    let mut bench = Bench::new(Form::Phone, false);
    sheet(&mut bench, None);
    bench.press(Key::Escape);
    bench.frame(|ui| assert_eq!(asking(ui, &mut false, None), Asked::Cancel));
}

#[test]
fn the_sheet_reads_the_way_the_call_does() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Phone, mirrored);
        let mut app = VeilApp::open(&bench.ctx, None, None, false);
        let call = Call::live("Team call".into(), "Jo", false, Instant::now());
        let mut view = CallView::new(call, None);
        let found = bench.nodes(|ui| {
            step(Sheet::Asking { with_sound: false }, &mut view, &mut app, ui);
        });
        let close = named(&found, "Cancel").rect.center().x;
        let title = named(&found, "Share your screen").rect.center().x;
        assert_eq!(close < title, mirrored, "{close} {title}");
    }
}

#[test]
fn phone_sound_that_cannot_work_is_off_and_says_why() {
    let mut bench = Bench::new(Form::Phone, false);
    let why = Some("Needs microphone permission");
    let found = sheet(&mut bench, why);
    let row = named(&found, "Include phone sound, Needs microphone permission");
    assert!(row.disabled);
    let mut with_sound = true;
    bench.frame(|ui| {
        asking(ui, &mut with_sound, why);
    });
    assert!(!with_sound);
}

#[test]
fn the_strip_says_you_are_sharing_and_whether_sound_goes_out() {
    let mut bench = Bench::new(Form::Phone, false);
    let found = strip_nodes(&mut bench, None);
    named(&found, "Sharing");
    named(&found, "Sound off");
    let found = strip_nodes(&mut bench, Some(SOUND));
    named(&found, "Sharing");
    assert_eq!(named(&found, "Phone sound").toggled, Some(true));
}

#[test]
fn the_strip_stops_and_mutes() {
    for (name, wanted) in [
        ("Stop", Pressed::Stop),
        ("Phone sound", Pressed::Mute(true)),
    ] {
        let mut bench = Bench::new(Form::Phone, false);
        let found = strip_nodes(&mut bench, Some(SOUND));
        let rect = named(&found, name).rect;
        assert!(
            rect.width() >= 44.0 && rect.height() >= 44.0,
            "{name}: {rect:?}"
        );
        bench.click(rect.center());
        let mut pressed = None;
        bench.frame(|ui| pressed = sharing(ui, Some(SOUND)));
        assert_eq!(pressed, Some(wanted));
    }
}

#[test]
fn the_volume_opens_from_its_icon() {
    let mut bench = Bench::new(Form::Phone, false);
    let found = strip_nodes(&mut bench, Some(SOUND));
    bench.click(named(&found, "Phone sound level").rect.center());
    let found = strip_nodes(&mut bench, Some(SOUND));
    let sliders = found.iter().filter(|node| node.role == egui::Role::Slider);
    assert_eq!(sliders.count(), 1);
}

#[test]
fn the_strip_fits_a_narrow_phone_with_large_text_in_both_directions() {
    for mirrored in [false, true] {
        for sound in [None, Some(SOUND)] {
            let mut bench = Bench::new(Form::Phone, mirrored);
            bench.size = vec2(360.0, 640.0);
            bench.ctx.global_style_mut(|style| {
                if let Some(body) = style.text_styles.get_mut(&TextStyle::Body) {
                    body.size *= 1.5;
                }
            });
            let found = strip_nodes(&mut bench, sound);
            let (says, stop) = (
                named(&found, "Sharing").rect,
                named(&found, "Stop").rect,
            );
            assert!(!says.intersects(stop));
            assert!(stop.left() >= 16.0 && stop.right() <= 344.0, "{stop:?}");
            assert_eq!(says.center().x < stop.center().x, !mirrored);
        }
    }
}

/// A call, and the app around it, while Android's prompt is open.
fn asked_android(answer: Result<Option<ScreenSource>, ()>) -> (Option<Sheet>, CallView, VeilApp) {
    let ctx = egui::Context::default();
    let mut app = VeilApp::open(&ctx, None, None, false);
    let call = Call::live("Team call".into(), "Jo", false, Instant::now());
    let mut view = CallView::new(call, None);
    let waiting = Sheet::Waiting { with_sound: false };
    // Nothing is drawn on it: the prompt is Android's.
    let ui = Ui::new(ctx.clone(), egui::Id::unique("under"), UiBuilder::new());
    assert_eq!(step(waiting, &mut view, &mut app, &ui), Some(waiting));
    assert!(!app.share.is_sharing(), "nothing before Android answers");
    app.share.answer_chooser(answer);
    let next = step(waiting, &mut view, &mut app, &ui);
    (next, view, app)
}

fn told(view: &CallView) -> Option<&str> {
    view.notice.as_ref().map(|(words, _)| words.as_str())
}

#[test]
fn only_androids_yes_starts_a_share() {
    let (next, view, mut app) = asked_android(Ok(Some(ScreenSource::Picked(u32::MAX))));
    assert!(next.is_none() && app.share.is_sharing());
    assert_eq!(told(&view), None);
    app.share.stop();
    for (answer, says) in [
        (Ok(None), "Screen sharing was not started."),
        (Err(()), "Android could not start screen sharing."),
    ] {
        let (next, view, app) = asked_android(answer);
        assert!(next.is_none() && !app.share.is_sharing());
        assert_eq!(told(&view), Some(says));
    }
}

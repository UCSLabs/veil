use std::time::Instant;

use super::*;
use crate::parts::testing::{Bench, named};

/// Where "Mute for me" is, from the middle of the row the menu was opened from.
fn menu_side(mirrored: bool) -> f32 {
    let mut call = Call::live("t".into(), "Jo", false, Instant::now());
    let bo = Participant {
        id: 1,
        name: "Bo".into(),
        is_you: false,
        ..call.participants[0].clone()
    };
    call.participants.push(bo.clone());
    let playback = Playback::default();
    let mut bench = Bench::new(Form::Desktop, mirrored);
    let mut middle = 0.0;
    let mut draw = |ui: &mut Ui| {
        let (_, row) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
        middle = row.rect.center().x;
        row.request_focus();
        attach(ui, &row, &call, &playback, &bo);
    };
    bench.frame(&mut draw);
    bench.press(Key::Enter);
    bench.frame(&mut draw);
    let found = bench.nodes(&mut draw);
    named(&found, "Mute for me").rect.center().x - middle
}

#[test]
fn the_menu_opens_in_the_reading_direction() {
    let (plain, mirrored) = (menu_side(false), menu_side(true));
    assert!(plain > 0.0 && mirrored < 0.0, "{plain} and {mirrored}");
}

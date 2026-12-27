use std::time::Instant;

use super::*;

#[test]
fn the_lobby_is_always_said_and_a_hosts_empty_call_is_not() {
    let now = Instant::now();
    let mut call = Call::live("t".into(), "Ana", false, now);
    call.status = CallStatus::Lobby;
    assert_eq!(line(&call), Some("Waiting for the host to let you in."));
    let mut host = Call::live("t".into(), "Ana", true, now);
    host.status = CallStatus::Live;
    assert_eq!(line(&host), None);
    host.status = CallStatus::Connecting;
    assert_eq!(line(&host), Some("Starting the call…"));
}

#[test]
fn the_picture_keeps_its_shape_and_never_outgrows_its_room() {
    assert_eq!(fit(vec2(2000.0, 2000.0)), PICTURE);
    assert_eq!(fit(vec2(300.0, 2000.0)), vec2(300.0, 225.0));
    assert_eq!(fit(vec2(2000.0, 225.0)), vec2(300.0, 225.0));
    assert_eq!(fit(vec2(300.0, -20.0)), Vec2::ZERO);
}

#[cfg(windows)]
mod drawn {
    use super::*;
    use crate::i18n::tr;
    use crate::parts::missed;
    use crate::parts::testing::{Bench, named};

    fn joining(status: CallStatus, is_host: bool) -> Call {
        let mut call = Call::live("Weekly sync".into(), "Sam Patel", is_host, Instant::now());
        call.status = status;
        call
    }

    fn frame(ui: &mut Ui, call: &Call) {
        let area = ui.available_rect_before_wrap();
        draw(ui, area, call, None);
    }

    const SAID: [(CallStatus, bool, &str); 5] = [
        (CallStatus::Connecting, false, "Connecting to the host…"),
        (CallStatus::Connecting, true, "Starting the call…"),
        (
            CallStatus::Lobby,
            false,
            "Waiting for the host to let you in",
        ),
        (CallStatus::Live, false, "Connecting to the others…"),
        (CallStatus::Reconnecting, false, "Reconnecting to the host…"),
    ];

    #[test]
    fn each_wait_is_said_aloud_in_both_languages_and_on_both_forms() {
        for form in [Form::Desktop, Form::Phone] {
            for hebrew in [false, true] {
                for (status, is_host, words) in SAID {
                    missed::take();
                    let mut bench = Bench::new(form, hebrew);
                    let call = joining(status, is_host);
                    let found = bench.nodes(|ui| frame(ui, &call));
                    assert_eq!(tr(words) != words, hebrew, "{words}");
                    let said = named(&found, words);
                    assert!(said.live, "{said:?}");
                    assert!(said.rect.bottom() <= bench.size.y - 16.0, "{said:?}");
                    assert!(missed::take().is_empty());
                }
            }
        }
    }

    #[test]
    fn the_lobby_says_you_may_leave() {
        let mut bench = Bench::new(Form::Phone, false);
        let call = joining(CallStatus::Lobby, false);
        let found = bench.nodes(|ui| frame(ui, &call));
        let title = named(&found, "Waiting for the host to let you in");
        assert_eq!(title.role, Role::Heading);
        named(&found, "You can leave at any time.");
    }

    #[test]
    fn the_words_stay_in_view_when_there_is_little_room() {
        for size in [
            vec2(360.0, 300.0),
            vec2(1024.0, 200.0),
            vec2(200.0, 640.0),
            vec2(300.0, 100.0),
        ] {
            for form in [Form::Desktop, Form::Phone] {
                let mut bench = Bench::new(form, false);
                bench.size = size;
                let call = joining(CallStatus::Lobby, false);
                let found = bench.nodes(|ui| frame(ui, &call));
                let title = named(&found, "Waiting for the host to let you in").rect;
                assert!(title.top() >= 0.0 && title.bottom() <= size.y, "{title:?}");
                assert!(title.left() >= 0.0 && title.right() <= size.x, "{title:?}");
            }
        }
    }
}

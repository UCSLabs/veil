#![allow(clippy::expect_used, clippy::panic)]

use eframe::egui::{Key, Role, TextStyle, vec2};
use veil_net::nearby::Code;
use veil_security::PublicId;

use super::view::{Answer, Pressed, Shown, code, confirm, slot};
use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named};

const FORMS: [Form; 2] = [Form::Desktop, Form::Phone];
const UNVERIFIED: &str = "Nearby calls are unverified. The host still admits you.";
const NOT_VERIFIED: &str = "You have not verified this host";

fn call(first: u8) -> Found {
    Found {
        key: PublicId([first; 32]),
        addr: "192.0.2.7:7710".parse().expect("address"),
    }
}

fn found(calls: &[Found]) -> Shown<'_> {
    Shown {
        searching: true,
        fetching: false,
        nothing: false,
        calls,
        problem: None,
    }
}

/// Presses `name` and gives back what `draw` then returned.
fn press<T>(bench: &mut Bench, name: &str, mut draw: impl FnMut(&mut egui::Ui) -> Option<T>) -> T {
    let nodes = bench.nodes(|ui| {
        assert!(draw(ui).is_none(), "nothing was pressed yet");
    });
    bench.click(named(&nodes, name).rect.center());
    let mut pressed = None;
    bench.frame(|ui| pressed = draw(ui));
    pressed.unwrap_or_else(|| panic!("{name} did nothing"))
}

fn inside(bench: &Bench, nodes: &[Node]) {
    for node in nodes.iter().filter(|node| !node.name.is_empty()) {
        let (left, right) = (node.rect.left(), node.rect.right());
        assert!(left >= -0.5 && right <= bench.size.x + 0.5, "{node:?}");
    }
}

#[test]
fn a_search_starts_and_stops_only_when_asked() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let idle = Shown {
            searching: false,
            ..found(&[])
        };
        assert_eq!(
            press(&mut bench, "Find nearby calls", |ui| slot(ui, &idle)),
            Pressed::Find
        );
        assert_eq!(
            press(&mut bench, "Cancel", |ui| slot(ui, &found(&[]))),
            Pressed::Stop
        );
        let asking = Shown {
            fetching: true,
            ..found(&[])
        };
        let nodes = bench.nodes(|ui| {
            slot(ui, &asking);
        });
        assert!(named(&nodes, "Getting invite…").live);
        named(&nodes, "Cancel");
    }
}

#[test]
fn the_list_says_in_words_that_calls_are_unverified() {
    let calls = [call(0xa1), call(0xb2)];
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let nodes = bench.nodes(|ui| {
            slot(ui, &found(&calls));
        });
        assert_eq!(named(&nodes, UNVERIFIED).role, Role::Label);
        assert_eq!(named(&nodes, "Nearby calls").role, Role::Heading);
        for name in ["Call a1a1a1a1", "Stop"] {
            assert!(named(&nodes, name).rect.height() >= form.target(), "{name}");
        }
        assert_eq!(
            press(&mut bench, "Call b2b2b2b2", |ui| slot(ui, &found(&calls))),
            Pressed::Pick(call(0xb2))
        );
        assert_eq!(
            press(&mut bench, "Stop", |ui| slot(ui, &found(&calls))),
            Pressed::Stop
        );
    }
}

#[test]
fn a_flood_of_calls_scrolls_and_keeps_the_warning_near() {
    let calls: Vec<_> = (1..=32).map(call).collect();
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let nodes = bench.nodes(|ui| {
            slot(ui, &found(&calls));
        });
        let tall = named(&nodes, UNVERIFIED).rect.bottom() - named(&nodes, "Stop").rect.top();
        assert!(tall < 280.0, "{tall}");
    }
}

#[test]
fn the_code_takes_digits_only_and_enter_sends_it() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let (mut typed, mut focus) = (String::new(), true);
        let nodes = bench.nodes(|ui| {
            code(ui, &call(0xa1), &mut typed, &mut focus);
        });
        assert!(named(&nodes, "Nearby code").focused, "ready to type");
        assert!(named(&nodes, "Get invite").disabled);
        // Enter with digits missing asks for nothing, and typing can go on.
        let mut answer = None;
        for step in ["12a", "\n", " 3 4", "567"] {
            if step == "\n" {
                bench.press(Key::Enter);
            }
            for frame in 0..3 {
                // As a paste or the phone's keyboard gives it: into the input itself.
                if frame == 1 && step != "\n" {
                    typed.push_str(step);
                }
                bench.frame(|ui| {
                    answer = answer.or(code(ui, &call(0xa1), &mut typed, &mut focus));
                });
            }
        }
        assert_eq!(typed, "123456");
        assert_eq!(answer, None);
        bench.press(Key::Enter);
        bench.frame(|ui| answer = code(ui, &call(0xa1), &mut typed, &mut focus));
        assert_eq!(answer, Code::parse("123456").map(Answer::Yes));
    }
}

#[test]
fn a_whole_code_pasted_over_an_old_one_replaces_it() {
    for (old, paste, new) in [
        ("111111", "234 567", "234567"),
        ("12", "345678", "345678"),
        ("123456", "7", "123456"),
        ("1234", "567", "123456"),
    ] {
        let mut bench = Bench::new(Form::Desktop, false);
        let (mut typed, mut focus) = (String::from(old), true);
        bench.nodes(|ui| {
            code(ui, &call(1), &mut typed, &mut focus);
        });
        bench.type_text(paste);
        bench.frame(|ui| {
            code(ui, &call(1), &mut typed, &mut focus);
        });
        assert_eq!(typed, new, "{paste} over {old}");
    }
}

#[test]
fn cancelling_one_invite_keeps_the_search_and_its_calls() {
    let mut nearby = Nearby::default();
    nearby.pretend_found(&[call(1), call(2)]);
    nearby.fetching = true;
    let asked = nearby.generation.load(Ordering::Relaxed);
    let mut bench = Bench::new(Form::Desktop, false);
    let nodes = bench.nodes(|ui| {
        nearby.ui(ui, |_| false);
    });
    bench.click(named(&nodes, "Cancel").rect.center());
    bench.frame(|ui| {
        nearby.ui(ui, |_| false);
    });
    assert!(!nearby.fetching);
    assert_ne!(nearby.generation.load(Ordering::Relaxed), asked, "a late answer is dropped");
    assert_eq!(nearby.calls().len(), 2);
    let stop = nearby.stop.as_ref().expect("searching");
    assert!(!stop.load(Ordering::Relaxed));
}

#[test]
fn closing_a_question_never_agrees_to_it() {
    for form in FORMS {
        for name in ["Cancel", "Close"] {
            let (mut typed, mut focus) = (String::from("123456"), false);
            let mut bench = Bench::new(form, false);
            let answer = press(&mut bench, name, |ui| {
                code(ui, &call(1), &mut typed, &mut focus)
            });
            assert_eq!(answer, Answer::No);
            let mut bench = Bench::new(form, false);
            let answer = press(&mut bench, name, |ui| confirm(ui, &call(0xa1), false));
            assert_eq!(answer, Answer::No);
        }
        let mut bench = Bench::new(form, false);
        bench.nodes(|ui| {
            confirm(ui, &call(0xa1), false);
        });
        bench.press(Key::Escape);
        let mut answer = None;
        bench.frame(|ui| answer = confirm(ui, &call(0xa1), false));
        assert_eq!(answer, Some(Answer::No));
    }
}

#[test]
fn the_last_question_says_whether_you_verified_the_host() {
    let detail = "Anyone on this network can announce a call. The host still admits you.";
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let nodes = bench.nodes(|ui| {
            confirm(ui, &call(0xa1), false);
        });
        let warning = named(&nodes, NOT_VERIFIED);
        assert!(warning.live && warning.role == Role::Heading);
        named(&nodes, detail);
        named(&nodes, "Call a1a1a1a1");
        let answer = press(&mut bench, "Continue", |ui| confirm(ui, &call(0xa1), false));
        assert_eq!(answer, Answer::Yes(()));

        let mut bench = Bench::new(form, false);
        let nodes = bench.nodes(|ui| {
            confirm(ui, &call(0xa1), true);
        });
        named(&nodes, "Verified host");
        assert!(nodes.iter().all(|node| node.name != NOT_VERIFIED));
    }
}

#[test]
fn a_failure_is_said_plainly_and_keeps_its_reason() {
    let (wrong, expired) = (nearby::WRONG_CODE, nearby::BAD_INVITE);
    let say = |error| Problem::fetch(&error).say;
    assert!(say(NetError::Protocol(wrong)).starts_with("Wrong code"));
    assert!(say(NetError::Protocol(expired)).contains("not valid or has expired"));
    assert!(say(NetError::Protocol(nearby::BUSY)).contains("or ask for the link"));
    assert!(say(NetError::Timeout).contains("Try again"));
    let problem = Problem::fetch(&NetError::Protocol(wrong));
    assert!(problem.why.contains(wrong));

    let mut bench = Bench::new(Form::Phone, false);
    let shown = Shown {
        searching: false,
        problem: Some(&problem),
        ..found(&[])
    };
    let nodes = bench.nodes(|ui| {
        slot(ui, &shown);
    });
    assert!(named(&nodes, problem.say).live);
    assert_eq!(named(&nodes, &problem.why).role, Role::Label);
    named(&nodes, "Find nearby calls");
}

#[test]
fn large_text_and_a_narrow_phone_stay_on_the_page() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Phone, mirrored);
        bench.size = vec2(360.0, 640.0);
        bench.ctx.all_styles_mut(|style| {
            for role in [TextStyle::Body, TextStyle::Button, TextStyle::Small] {
                if let Some(font) = style.text_styles.get_mut(&role) {
                    font.size *= 1.5;
                }
            }
        });
        let calls = [call(1), call(2)];
        for shown in [found(&[]), found(&calls)] {
            let nodes = bench.nodes(|ui| {
                slot(ui, &shown);
            });
            inside(&bench, &nodes);
        }
        let (mut typed, mut focus) = (String::from("1234"), true);
        let nodes = bench.nodes(|ui| {
            code(ui, &call(1), &mut typed, &mut focus);
        });
        inside(&bench, &nodes);
        assert!(
            bench
                .ctx
                .content_rect()
                .contains(named(&nodes, "Get invite").rect.max)
        );
        let nodes = bench.nodes(|ui| {
            confirm(ui, &call(0xa1), false);
        });
        inside(&bench, &nodes);
    }
}

#[test]
fn a_mirrored_page_mirrors_all_but_the_code() {
    let problems = [
        Problem::fetch(&NetError::Protocol(nearby::WRONG_CODE)),
        Problem::fetch(&NetError::Protocol(nearby::BAD_INVITE)),
        Problem::fetch(&NetError::Timeout),
        Problem::search(String::new()),
    ];
    let calls = [call(1)];
    for form in FORMS {
        let mut bench = Bench::new(form, true);
        for problem in &problems {
            bench.nodes(|ui| {
                slot(ui, &found(&[]));
                let shown = Shown {
                    problem: Some(problem),
                    ..found(&calls)
                };
                slot(ui, &shown);
            });
        }
        let nodes = bench.nodes(|ui| {
            slot(ui, &found(&calls));
        });
        let (stop, middle) = (named(&nodes, "Stop"), bench.size.x / 2.0);
        assert!(stop.rect.center().x < middle, "{stop:?}");
        let (mut typed, mut focus) = (String::from("12"), true);
        let mut output = None;
        for _ in 0..3 {
            output = Some(bench.frame(|ui| {
                code(ui, &call(1), &mut typed, &mut focus);
            }));
        }
        let output = output.expect("a frame");
        let digit = |text| crate::parts::testing::painted(&output, text).expect("digit");
        assert!(
            digit("1").left() < digit("2").left(),
            "numbers read the same way"
        );
        for verified in [false, true] {
            bench.nodes(|ui| {
                confirm(ui, &call(0xa1), verified);
            });
        }
    }
}

#[test]
fn leaving_home_forgets_the_search() {
    let mut nearby = Nearby::default();
    nearby.pretend_found(&[call(1)]);
    nearby.pick(call(1));
    nearby.code = String::from("123");
    assert_eq!(nearby.calls().len(), 1);
    let stop = nearby.stop.clone().expect("searching");
    nearby.stop();
    assert!(stop.load(Ordering::Relaxed), "the listener is told");
    assert!(nearby.calls().is_empty() && nearby.chosen.is_none() && nearby.code.is_empty());
}

#[test]
fn leaving_home_forgets_what_went_wrong() {
    let mut nearby = Nearby::default();
    let wrong = Problem::fetch(&NetError::Protocol(nearby::WRONG_CODE));
    *nearby.error.lock().expect("error") = Some(wrong);
    nearby.stop();
    assert_eq!(*nearby.error.lock().expect("error"), None);
}

#[test]
fn a_search_that_found_a_call_never_says_it_found_none() {
    let mut nearby = Nearby::default();
    let mut bench = Bench::new(Form::Phone, false);
    let mut draw = |nearby: &mut Nearby| {
        let nodes = bench.nodes(|ui| {
            nearby.ui(ui, |_| false);
        });
        nodes.iter().any(|node| node.name.starts_with("No nearby calls"))
    };
    nearby.pretend_found(&[call(1)]);
    assert!(!draw(&mut nearby));
    // The search ends, and then the call has been quiet for too long to stay in the list.
    nearby.stop.as_ref().expect("searching").store(true, Ordering::Relaxed);
    nearby.rows.lock().expect("rows").clear();
    assert!(!draw(&mut nearby));
}

#[test]
fn a_search_that_found_nothing_says_so() {
    let mut nearby = Nearby::default();
    let mut bench = Bench::new(Form::Phone, false);
    let said = |nodes: &[Node]| nodes.iter().any(|node| node.name.starts_with("No nearby calls"));
    let mut draw = |nearby: &mut Nearby| {
        bench.nodes(|ui| {
            nearby.ui(ui, |_| false);
        })
    };
    assert!(!said(&draw(&mut nearby)), "nobody has looked yet");
    nearby.pretend_searching();
    assert!(!said(&draw(&mut nearby)), "still looking");
    let stop = nearby.stop.clone().expect("searching");
    stop.store(true, Ordering::Relaxed);
    assert!(said(&draw(&mut nearby)));
    nearby.stop();
    assert!(!said(&draw(&mut nearby)), "the person gave up the search");
}

#[test]
fn turning_a_host_down_keeps_the_other_calls() {
    let host = veil_security::Identity::generate();
    let invite = veil_security::invite::Invite {
        version: 1,
        room_id: [1; 16],
        host: host.public(),
        addrs: vec!["192.0.2.7:7000".into()],
        relay: None,
        expires_unix: u64::MAX,
        join_token: [2; 16],
    };
    for (press, left) in [("Cancel", 2), ("Continue", 0)] {
        let mut nearby = Nearby::default();
        nearby.pretend_found(&[call(1), call(2)]);
        nearby.pretend_answer(call(1), invite.clone());
        let mut bench = Bench::new(Form::Desktop, false);
        let nodes = bench.nodes(|ui| {
            nearby.ui(ui, |_| false);
        });
        let button = nodes.iter().rev().find(|node| node.name == press);
        bench.click(button.expect("the question").rect.center());
        bench.frame(|ui| {
            let joined = nearby.ui(ui, |_| false);
            assert_eq!(joined.is_some(), press == "Continue");
        });
        assert_eq!(nearby.calls().len(), left, "{press}");
    }
}

#[test]
fn the_phones_keyboard_does_not_cover_the_code() {
    let mut bench = Bench::new(Form::Phone, false);
    bench.size = vec2(360.0, 640.0);
    let keyboard = 260.0;
    crate::parts::layout::set_covered(
        &bench.ctx,
        egui::epaint::MarginF32 {
            top: 24.0,
            bottom: keyboard,
            ..Default::default()
        },
    );
    let (mut typed, mut focus) = (String::from("1234"), true);
    let nodes = bench.nodes(|ui| {
        code(ui, &call(1), &mut typed, &mut focus);
    });
    for name in ["Call 01010101", "Nearby code", "Cancel", "Get invite"] {
        let rect = named(&nodes, name).rect;
        assert!(rect.bottom() <= 640.0 - keyboard, "{name}: {rect:?}");
        assert!(rect.top() >= 24.0, "{name}: {rect:?}");
    }
}

use super::reason::{BEFORE, Badge, DURING, UNKNOWN, WITH_ERROR};
use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, named};

fn sample(reason: &str) -> Ended {
    Ended {
        title: String::from("Weekly sync"),
        lasted: Duration::from_secs(24 * 60 + 10),
        reason: String::from(reason),
    }
}

#[test]
fn the_reason_the_title_and_the_length_are_all_said() {
    for form in [Form::Desktop, Form::Phone] {
        for (reason, title) in [
            ("You left the call", "You left the call"),
            ("The host removed you from the call.", "You were removed"),
        ] {
            let mut bench = Bench::new(form, false);
            let found = bench.nodes(|ui| {
                draw(ui, &sample(reason));
            });
            assert_eq!(named(&found, title).role, egui::Role::Heading);
            named(&found, reason);
            named(&found, "Weekly sync · 24:10");
        }
    }
}

#[test]
fn a_long_reason_wraps_and_is_not_cut() {
    let reason = "This invite has no address your network can reach. ".repeat(4);
    for form in [Form::Desktop, Form::Phone] {
        let output = Bench::new(form, false).frame(|ui| {
            draw(ui, &sample(&reason));
        });
        let galley = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(words) if words.galley.job.text == reason => Some(&words.galley),
            _ => None,
        });
        assert!(galley.is_some_and(|words| words.rows.len() > 2 && !words.elided));
    }
}

#[test]
fn the_phones_buttons_are_in_reach_of_a_thumb() {
    let mut bench = Bench::new(Form::Phone, false);
    let found = bench.nodes(|ui| {
        draw(ui, &sample("You left the call"));
    });
    let home = named(&found, "Back to home").rect;
    assert!(home.top() > bench.size.y * 0.7, "{home:?}");
    assert!(home.height() >= 52.0, "{home:?}");
    assert!(named(&found, "Connection report").rect.bottom() <= bench.size.y);
}

#[test]
fn a_wide_window_has_the_buttons_in_one_row_beside_the_mark() {
    let mut bench = Bench::new(Form::Desktop, false);
    bench.size = egui::vec2(1280.0, 800.0);
    let found = bench.nodes(|ui| {
        draw(ui, &sample("You left the call"));
    });
    let home = named(&found, "Back to home").rect;
    let report = named(&found, "Connection report").rect;
    let title = named(&found, "You left the call").rect;
    assert!((home.center().y - report.center().y).abs() < 0.5);
    assert!((title.left() - report.left()).abs() < 0.5);
    assert!(home.left() > report.right());
}

#[test]
fn each_button_does_what_it_says() {
    for form in [Form::Desktop, Form::Phone] {
        for (name, wanted) in [
            ("Back to home", Pressed::Home),
            ("Connection report", Pressed::Report),
        ] {
            let ended = sample("You left the call");
            let mut bench = Bench::new(form, false);
            let mut pressed = None;
            let found = bench.nodes(|ui| pressed = draw(ui, &ended));
            assert_eq!(pressed, None);
            bench.click(named(&found, name).rect.center());
            bench.frame(|ui| pressed = draw(ui, &ended));
            assert_eq!(pressed, Some(wanted));
        }
    }
}

/// What the engine's own files say, with each sentence on one line. `others` are more files.
fn engine(others: &[&str]) -> String {
    let engine = [
        include_str!("../../engine/mod.rs"),
        include_str!("../../engine/guest.rs"),
        include_str!("../../engine/host.rs"),
        include_str!("../../engine/host/hosting.rs"),
    ]
    .iter()
    .chain(others)
    .copied()
    .collect::<Vec<_>>()
    .join("\n");
    // A long sentence is written over several lines, each ending in a backslash.
    let pieces: Vec<_> = engine.split("\\").collect();
    pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| match (i, piece.starts_with(['\r', '\n'])) {
            (1.., true) => piece.trim_start(),
            _ => piece,
        })
        .collect()
}

/// A reason added to the engine needs its words here too. `plan.rs` is left out: its sentences
/// are for the fields of Connection.
#[test]
fn every_sentence_the_engine_ends_a_call_with_has_its_words() {
    let engine = engine(&[]);
    let mut seen = 0;
    for start in ["Err(", "Some("] {
        for after in engine.split(start).skip(1) {
            let after = after.trim_start();
            let after = after.strip_prefix("String::from(").unwrap_or(after);
            let Some(text) = after.trim_start().strip_prefix('"') else {
                continue;
            };
            let sentence = text.split('"').next().unwrap_or_default();
            if sentence.ends_with('.') && sentence.contains(' ') {
                seen += 1;
                assert_ne!(said(sentence).title, UNKNOWN, "{sentence}");
            }
        }
    }
    assert!(seen > 8, "only {seen} found: has the engine changed shape?");
}

#[test]
fn the_reasons_are_the_engines_own_sentences() {
    let engine = engine(&[
        include_str!("../../engine/plan.rs"),
        include_str!("../../../../veil-rendezvous/src/invites.rs"),
    ]);
    let whole = DURING.iter().chain(BEFORE).map(|known| known.0);
    let begins = WITH_ERROR.iter().map(|(known, _)| known.0);
    for reason in whole.chain(begins) {
        assert!(engine.contains(reason), "the engine never says {reason:?}");
    }
}

#[test]
fn a_reason_nobody_wrote_words_for_is_shown_as_it_came() {
    let words = said("The sky fell in: code 7");
    assert_eq!(
        (words.title, words.detail),
        (UNKNOWN, "The sky fell in: code 7")
    );
    assert!(matches!(words.badge, Badge::Warn(_)), "not an ordinary end");
    assert!(!words.joined, "nobody knows that you were in it");
}

#[test]
fn a_technical_error_stays_off_the_screen_but_not_out_of_reach() {
    let reason = "Could not reach the host. Its firewall may be blocking Veil. (link closed: x)";
    let mut bench = Bench::new(Form::Desktop, false);
    let found = bench.nodes(|ui| {
        draw(ui, &sample(reason));
    });
    named(&found, "Couldn't reach the host");
    named(
        &found,
        "It may have left, or its firewall may be blocking Veil.",
    );
    assert!(found.iter().all(|node| !node.name.contains("link closed")));
    assert!(
        found.iter().all(|node| !node.name.contains("24:10")),
        "never in the call"
    );
    assert_eq!(said(reason).hint, reason);
}

#[test]
fn nothing_runs_off_a_narrow_screen_with_large_words() {
    for (form, mirrored) in [
        (Form::Desktop, false),
        (Form::Phone, false),
        (Form::Phone, true),
    ] {
        for known in DURING.iter().chain(BEFORE) {
            let mut bench = Bench::new(form, mirrored);
            bench.size = form.pick(1024.0, 360.0) * egui::vec2(1.0, 0.0) + egui::vec2(0.0, 640.0);
            bench.ctx.all_styles_mut(|style| {
                for font in style.text_styles.values_mut() {
                    font.size *= 1.5;
                }
            });
            let found = bench.nodes(|ui| {
                draw(ui, &sample(known.0));
            });
            for name in [said(known.0).title, "Back to home", "Connection report"] {
                let rect = named(&found, name).rect;
                assert!(
                    rect.left() >= 0.0 && rect.right() <= bench.size.x,
                    "{name}: {rect:?}"
                );
            }
            assert!(
                named(&found, "Back to home").rect.bottom() <= bench.size.y,
                "{known:?}"
            );
        }
    }
}

#[test]
fn the_reason_comes_from_the_call() {
    let now = Instant::now();
    let mut call = Call::live("Weekly sync".into(), "Ana", true, now);
    assert_eq!(Ended::of(&call, now).reason, "You left the call");
    let removed = "The host removed you from the call.";
    call.status = CallStatus::Ended(removed.into());
    let ended = Ended::of(&call, now + Duration::from_secs(70));
    assert_eq!(ended.reason, removed);
    assert_eq!(ended.title, "Weekly sync");
    assert_eq!(ended.lasted, Duration::from_secs(70));
}

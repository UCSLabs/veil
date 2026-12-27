use super::reason::{BEFORE, DURING, WITH_ERROR};
use super::*;
use crate::i18n::tr;
use crate::parts::layout::Form;
use crate::parts::missed;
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

#[test]
fn hebrew_says_everything_but_the_title() {
    for form in [Form::Desktop, Form::Phone] {
        missed::take();
        let mut bench = Bench::new(form, true);
        let found = bench.nodes(|ui| {
            draw(ui, &sample("The host removed you from the call."));
        });
        for name in [
            "You were removed",
            "The host removed you from the call.",
            "Back to home",
        ] {
            assert_ne!(tr(name), name);
            named(&found, name);
        }
        named(&found, "Connection report");
        assert_eq!(missed::take(), ["Weekly sync · 24:10"]);
    }
}

#[test]
fn every_reason_and_its_words_are_in_hebrew() {
    let _bench = Bench::new(Form::Desktop, true);
    let whole = DURING.iter().chain(BEFORE).map(|known| known.0);
    let begins = WITH_ERROR.iter().map(|(known, _)| known.0);
    for reason in whole.chain(begins) {
        let words = said(reason);
        let unknown = words.title == "Call ended" && words.joined;
        assert!(!unknown, "{reason:?} is not known");
        for text in [words.title, words.detail] {
            assert!(text.is_empty() || tr(text) != text, "no Hebrew: {text:?}");
        }
    }
    for reason in DURING.iter().chain(BEFORE).map(|known| known.0) {
        assert_ne!(tr(reason), reason);
    }
}

#[test]
fn the_reasons_are_the_engines_own_sentences() {
    let engine = [
        include_str!("../../engine/mod.rs"),
        include_str!("../../engine/guest.rs"),
        include_str!("../../engine/host.rs"),
        include_str!("../../engine/host/hosting.rs"),
        include_str!("../../engine/plan.rs"),
        include_str!("../../../../veil-rendezvous/src/invites.rs"),
    ]
    .join("\n");
    // A long sentence is written over several lines, each ending in a backslash.
    let pieces: Vec<_> = engine.split("\\").collect();
    let engine: String = pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| match (i, piece.starts_with(['\r', '\n'])) {
            (1.., true) => piece.trim_start(),
            _ => piece,
        })
        .collect();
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
        ("Call ended", "The sky fell in: code 7")
    );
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
    for (form, hebrew) in [
        (Form::Desktop, false),
        (Form::Phone, false),
        (Form::Phone, true),
    ] {
        for known in DURING.iter().chain(BEFORE) {
            let mut bench = Bench::new(form, hebrew);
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

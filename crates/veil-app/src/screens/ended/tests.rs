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
        for reason in ["You left the call", "The host removed you from the call."] {
            let mut bench = Bench::new(form, false);
            let found = bench.nodes(|ui| {
                draw(ui, &sample(reason));
            });
            assert_eq!(named(&found, reason).role, egui::Role::Heading);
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

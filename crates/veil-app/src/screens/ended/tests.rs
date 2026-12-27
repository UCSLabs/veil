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
fn hebrew_says_everything_but_the_title() {
    for form in [Form::Desktop, Form::Phone] {
        missed::take();
        let mut bench = Bench::new(form, true);
        let found = bench.nodes(|ui| {
            draw(ui, &sample("The host removed you from the call."));
        });
        for name in ["The host removed you from the call.", "Back to home"] {
            assert_ne!(tr(name), name);
            named(&found, name);
        }
        named(&found, "Connection report");
        assert_eq!(missed::take(), ["Weekly sync · 24:10"]);
    }
}

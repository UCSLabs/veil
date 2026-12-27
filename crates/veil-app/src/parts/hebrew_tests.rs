//! The parts in Hebrew: callers write English, and the screen, the tooltip and the screen reader
//! all get Hebrew in reading order.

use eframe::egui::{self, Shape, Ui};

use super::button::{self, Button};
use super::chip::{self, Meaning};
use super::icon_button::IconButton;
use super::layout::Form;
use super::missed;
use super::row::{Row, group};
use super::testing::{Bench, named};
use super::text;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::theme::Type;

fn some(ui: &mut Ui) {
    text::heading(ui, "Settings", Type::Screen);
    text::section(ui, "Microphone");
    Button::primary("Back to home").wide().show(ui);
    button::link(ui, "Connection report");
    IconButton::new(Icon::Settings, "Connection settings")
        .dot(Some((Meaning::Warn, "Reconnecting…")))
        .show(ui);
    group(ui, |ui| {
        Row::new("Speaker").value("System default").nav(ui);
    });
    chip::warning(ui, "Demo call", "Nothing is sent.");
}

/// Every run of painted words, with where it is.
fn painted(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    let shapes = output.shapes.iter().filter_map(|shape| match &shape.shape {
        Shape::Text(words) => Some((
            words.galley.job.text.clone(),
            words.galley.rect.translate(words.pos.to_vec2()),
        )),
        _ => None,
    });
    shapes.collect()
}

#[test]
fn callers_write_english_and_everything_said_is_hebrew() {
    for form in [Form::Desktop, Form::Phone] {
        missed::take();
        let found = Bench::new(form, true).nodes(some);
        for name in ["Settings", "Microphone", "Back to home", "Connection report"] {
            assert_ne!(tr(name), name, "{name} has a translation to test with");
            named(&found, name);
        }
        for pair in [
            ["Speaker", "System default"],
            ["Connection settings", "Reconnecting…"],
        ] {
            let both = format!("{}, {}", tr(pair[0]), tr(pair[1]));
            assert!(found.iter().any(|node| node.name == both), "{both}");
        }
        assert_eq!(missed::take(), ["Nothing is sent."]);
    }
}

#[test]
fn a_name_someone_chose_is_not_translated() {
    let mut bench = Bench::new(Form::Desktop, true);
    let found = bench.nodes(|ui| {
        text::name(ui, "Settings", Type::Body);
        Row::named("Speaker").fact(ui);
    });
    for name in ["Settings", "Speaker"] {
        assert_eq!(found.iter().filter(|node| node.name == name).count(), 1);
    }
}

#[test]
fn long_hebrew_wraps_inside_its_button_and_its_row() {
    let long = "Turn on Open a port on my router in Settings > Connection and UPnP or NAT-PMP in the \
        router, or forward the call's UDP port and add the public address under Settings > \
        Connection, or add a public rendezvous.";
    assert_ne!(tr_he(long), long);
    let mut bench = Bench::new(Form::Phone, true);
    let mut rects = Vec::new();
    let output = bench.frame(|ui| {
        rects.push(Button::primary(long).wide().show(ui).rect);
        rects.push(group(ui, |ui| Row::named("Ana").detail(long).nav(ui)).rect);
        rects.push(text::label(ui, long, Type::Body).rect);
        rects.push(text::centred(ui, long, Type::Body, crate::theme::TEXT).rect);
    });
    let words = painted(&output);
    let tall: Vec<_> = words.iter().filter(|(text, _)| text.contains('\n')).collect();
    assert_eq!(tall.len(), 4, "{words:?}");
    for ((_, at), rect) in tall.iter().zip(&rects) {
        assert!(rect.expand(1.0).contains_rect(*at), "{at:?} in {rect:?}");
    }
}

fn tr_he(text: &str) -> &str {
    crate::i18n::tr_in(crate::i18n::Lang::He, text)
}

#[test]
fn hebrew_starts_at_the_right() {
    let mut bench = Bench::new(Form::Desktop, true);
    let output = bench.frame(|ui| {
        group(ui, |ui| Row::new("Speaker").value("System default").nav(ui));
    });
    let words = painted(&output);
    assert_eq!(words.len(), 2, "{words:?}");
    let value = words.iter().find(|(text, _)| text.contains(' '));
    let label = words.iter().find(|(text, _)| !text.contains(' '));
    let middle = |found: Option<&(String, egui::Rect)>| found.map(|(_, at)| at.center().x);
    assert!(label.is_some() && middle(label) > middle(value), "{words:?}");
}

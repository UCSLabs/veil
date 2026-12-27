use super::update::{Pressed, Update, dialog};
use super::*;
use crate::parts::missed;
use crate::parts::testing::{Bench, named, painted};
use crate::update::Version;

fn out(install: Install, can_install: bool) -> Update {
    Update {
        version: Version(0, 2, 0),
        installed: String::from("0.1.12"),
        can_install,
        install,
    }
}

#[test]
fn the_first_run_asks_for_a_name_and_nothing_else() {
    for form in [Form::Desktop, Form::Phone] {
        let mut bench = Bench::new(form, false);
        let mut name = String::new();
        let found = bench.nodes(|ui| {
            welcome::draw(ui, &mut name, false, None);
        });
        assert_eq!(named(&found, "Welcome to Veil").role, egui::Role::Heading);
        named(&found, "No account. This device makes its own keys.");
        assert_eq!(named(&found, "Your name").role, egui::Role::TextInput);
        let go_on = named(&found, "Continue").rect;
        assert!(go_on.height() >= 52.0, "{go_on:?}");
        let demo = found.iter().any(|node| node.name == "Try a demo call");
        assert_eq!(demo, form == Form::Desktop);
        bench.click(go_on.center());
        let mut done = welcome::Done::default();
        bench.frame(|ui| done = welcome::draw(ui, &mut name, false, None));
        assert!(done.go_on && !done.demo);
    }
}

#[test]
fn the_name_keeps_its_height_while_you_change_it() {
    for form in [Form::Desktop, Form::Phone] {
        let mut bench = Bench::new(form, false);
        let mut heights = [0.0; 2];
        bench.frame(|ui| {
            let mut name = String::from("Sam");
            let top = ui.cursor().top();
            name::shown(ui, &name);
            let middle = ui.cursor().top();
            name::input(ui, &mut name, false, None);
            heights = [middle - top, ui.cursor().top() - middle];
        });
        assert!((heights[0] - heights[1]).abs() < 0.5, "{heights:?}");
    }
}

#[test]
fn a_long_name_leaves_room_for_its_pencil_in_both_directions() {
    let long = "Alexandria Montgomery-Featherstonehaugh of Somewhere Far Away";
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Phone, mirrored);
        let found = bench.nodes(|ui| {
            ui.set_max_width(280.0);
            name::shown(ui, long);
        });
        let (name, pencil) = (named(&found, long).rect, named(&found, "Edit name").rect);
        assert!(
            name.expand(0.5).contains_rect(pencil),
            "{name:?} {pencil:?}"
        );
        assert!(pencil.width() >= 44.0 && pencil.height() >= 44.0);
        assert_eq!(pencil.center().x < name.center().x, mirrored);
    }
}

#[test]
fn the_update_says_what_it_is_and_only_installs_when_asked() {
    for form in [Form::Desktop, Form::Phone] {
        for (can_install, label, wanted) in [
            (true, "Install and restart", Pressed::Install),
            (false, "Get the update", Pressed::Page),
        ] {
            let update = out(Install::Idle, can_install);
            for (label, wanted) in [(label, wanted), ("Later", Pressed::Later)] {
                let mut bench = Bench::new(form, false);
                let mut pressed = None;
                let found = bench.nodes(|ui| pressed = dialog(ui, &update));
                assert_eq!(pressed, None);
                named(&found, "Veil 0.2.0");
                named(&found, "What's new");
                bench.click(named(&found, label).rect.center());
                bench.frame(|ui| pressed = dialog(ui, &update));
                assert_eq!(pressed, Some(wanted), "{label}");
            }
        }
    }
}

#[test]
fn an_install_under_way_offers_no_second_one() {
    let update = out(Install::Working(String::from("Downloading 40%")), true);
    let mut bench = Bench::new(Form::Desktop, false);
    let found = bench.nodes(|ui| {
        dialog(ui, &update);
    });
    named(&found, "Downloading 40%");
    assert!(!found.iter().any(|node| node.name == "Install and restart"));
}

#[test]
fn a_failed_install_keeps_its_reason_and_can_be_tried_again() {
    let why = String::from("GitHub answered 503");
    let update = out(Install::Failed(why), true);
    let mut bench = Bench::new(Form::Phone, false);
    let found = bench.nodes(|ui| {
        dialog(ui, &update);
    });
    named(&found, "Update failed.");
    named(&found, "GitHub answered 503");
    named(&found, "Install and restart");
}

#[test]
fn hebrew_has_every_word_of_the_first_run_and_the_update() {
    for form in [Form::Desktop, Form::Phone] {
        missed::take();
        let mut bench = Bench::new(form, true);
        let update = out(Install::Idle, true);
        let mut name = String::new();
        let output = bench.frame(|ui| {
            welcome::draw(ui, &mut name, false, Some(NO_NAME));
            dialog(ui, &update);
            update::chip(ui, &update);
        });
        assert!(painted(&output, "Welcome to Veil").is_none());
        assert_eq!(missed::take(), ["Veil 0.2.0"]);
    }
}

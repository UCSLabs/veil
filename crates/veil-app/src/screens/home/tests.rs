use super::update::{Pressed, Update, dialog};
use super::*;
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
fn a_chip_at_the_end_of_the_line_keeps_its_dot_before_its_words() {
    let update = out(Install::Idle, true);
    for form in [Form::Desktop, Form::Phone] {
        for mirrored in [false, true] {
            let mut bench = Bench::new(form, mirrored);
            let mut place = Rect::NOTHING;
            let output = bench.frame(|ui| {
                place = Rect::from_min_size(ui.max_rect().min, vec2(300.0, 44.0));
                let chip = update::chip(&mut at_end(ui, place), &update).rect;
                let (edge, end) = if mirrored {
                    (chip.left(), place.left())
                } else {
                    (chip.right(), place.right())
                };
                assert!((edge - end).abs() < 0.5, "{chip:?} in {place:?}");
            });
            let words = painted(&output, "Veil 0.2.0 is out").map(|rect| rect.center().x);
            let dot = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Circle(dot) => Some(dot.center.x),
                _ => None,
            });
            assert!(words.is_some() && dot.is_some(), "{words:?} {dot:?}");
            assert_eq!(dot < words, !mirrored, "{dot:?} {words:?}");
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
    named(&found, "Close");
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
    // With the dialog closed, the chip explains it.
    assert!(update.hint().starts_with("GitHub answered 503\n"));
}

#[test]
fn only_a_link_that_cannot_be_read_suggests_an_update() {
    let said = |link, update_out| check_invite(link).err().map(|bad| bad.said(update_out));
    let suggests = |link, out| said(link, out).is_some_and(|words| words.contains("update Veil"));
    assert_eq!(
        said(" ", true).as_deref(),
        Some("Paste the invite link you were sent.")
    );
    let host = veil_security::Identity::generate();
    let expired = veil_security::invite::Invite::new(
        &host,
        vec!["192.0.2.7:7710".into()],
        None,
        crate::screens::invite::now_unix() - 60,
        &mut getrandom::rand_core::UnwrapErr(getrandom::SysRng),
    );
    let expired = expired.and_then(|invite| invite.to_link(&host));
    let expired = expired.unwrap_or_default();
    assert_eq!(
        said(&expired, true).as_deref(),
        Some("This link has expired. Ask for a new one.")
    );
    assert!(suggests("veil:not-an-invite", true));
    assert!(!suggests("veil:not-an-invite", false));
}

//! Every part, drawn with no window: its name and state for a screen reader, its size for a
//! finger, the keyboard, and which side things are on in both reading directions.
//!
//! Windows only, because the theme's fonts come from the system.

use eframe::egui::{self, Key, Role, Sense, Shape, Stroke, Ui, output::OutputEvent, vec2};

use super::button::{self, Button};
use super::chip::{self, Meaning};
use super::field::Field;
use super::icon_button::{IconButton, Place};
use super::layout::Form;
use super::row::{Row, extend_row, group, join_rows};
use super::switch::{level, segmented, switch};
use super::testing::{Bench, Node, chosen_edges, named, nodes, painted};
use super::{menu, notice, overlay, page, person, text};
use crate::icons::Icon;
use crate::theme::{self, LINK, Type, WARN};

mod states;

const FORMS: [Form; 2] = [Form::Desktop, Form::Phone];

/// One of everything that can be pressed or read.
fn everything(ui: &mut Ui) {
    text::heading(ui, "Title", Type::Screen);
    text::section(ui, "Sound");
    Button::primary("Join now").wide().show(ui);
    Button::danger("Leave").icon(Icon::Leave).show(ui);
    Button::secondary("Not now")
        .enabled(false)
        .hint("Not yet")
        .show(ui);
    button::pair(ui, Button::secondary("Decline"), Button::primary("Admit"));
    button::link(ui, "Copy link");
    button::danger_link(ui, "End call for everyone");
    IconButton::device(Icon::Mic, "Microphone", false).show(ui);
    IconButton::new(Icon::People, "People")
        .place(Place::Corner)
        .selected(true)
        .dot(Some((Meaning::Warn, "1 waiting")))
        .show(ui);
    let mut on = true;
    switch(ui, &mut on, "Lobby");
    segmented(ui, "Blur", &["Off", "Light", "Strong"], &mut 1);
    level(ui, "Speaker volume", &mut 1.0, 2.0);
    group(ui, |ui| {
        Row::new("Speaker").value("Headset").nav(ui);
        Row::new("Studio mic").tick(ui, true);
        Row::new("Quiet joins").switch(ui, &mut on);
        Row::new("Version").value("0.2").fact(ui);
        Row::new("Remove").icon(Icon::Delete).danger(ui);
    });
    chip::status(ui, "Default", Meaning::Good, "Internet and local");
    chip::warning(ui, "Demo", "Other people are simulated");
    person::avatar(ui, 40.0, "Ana Silva", b"1");
}

fn check(node: &Node, role: Role, toggled: Option<bool>) {
    assert_eq!(node.role, role, "{node:?}");
    assert_eq!(node.toggled, toggled, "{node:?}");
}

#[test]
fn every_part_says_its_name_and_state() {
    for form in FORMS {
        let found = Bench::new(form, false).nodes(everything);
        check(named(&found, "Title"), Role::Heading, None);
        check(named(&found, "Sound"), Role::Heading, None);
        check(named(&found, "Join now"), Role::Button, None);
        check(named(&found, "Microphone"), Role::Button, Some(false));
        check(named(&found, "People, 1 waiting"), Role::Button, Some(true));
        check(named(&found, "Lobby"), Role::Switch, Some(true));
        check(named(&found, "Blur, Light"), Role::RadioButton, Some(true));
        check(named(&found, "Blur, Off"), Role::RadioButton, Some(false));
        check(named(&found, "Speaker volume"), Role::Slider, None);
        check(named(&found, "Speaker, Headset"), Role::Button, None);
        check(named(&found, "Studio mic"), Role::RadioButton, Some(true));
        check(named(&found, "Quiet joins"), Role::Switch, Some(true));
        check(named(&found, "Version, 0.2"), Role::Label, None);
        check(named(&found, "Demo"), Role::Label, None);
        check(named(&found, "Ana Silva"), Role::Image, None);
        assert!(named(&found, "Not now").disabled);
        assert!(!named(&found, "Join now").disabled);
    }
}

#[test]
fn everything_pressed_on_a_phone_is_at_least_a_fingertip() {
    let found = Bench::new(Form::Phone, false).nodes(everything);
    let pressed = |node: &&Node| {
        matches!(
            node.role,
            Role::Button | Role::Switch | Role::RadioButton | Role::Slider
        )
    };
    let mut seen = 0;
    for node in found.iter().filter(pressed) {
        seen += 1;
        let size = node.rect.size();
        assert!(size.x >= 43.9 && size.y >= 43.9, "{node:?}");
    }
    assert!(seen >= 17, "only {seen} parts were checked");
}

#[test]
fn tab_reaches_every_part_and_skips_what_is_disabled() {
    let mut bench = Bench::new(Form::Desktop, false);
    bench.frame(everything);
    let mut order = Vec::new();
    for _ in 0..24 {
        bench.press(Key::Tab);
        bench.frame(everything);
        let output = bench.frame(everything);
        if let Some(node) = nodes(&output).into_iter().find(|node| node.focused) {
            order.push(node.name);
        }
    }
    for name in [
        "Join now",
        "Decline",
        "Admit",
        "Copy link",
        "Microphone",
        "Lobby",
        "Remove",
    ] {
        assert!(order.iter().any(|seen| seen == name), "{name} in {order:?}");
    }
    assert!(!order.iter().any(|seen| seen == "Not now"), "{order:?}");
    assert!(
        !order.iter().any(|seen| seen == "Version, 0.2"),
        "{order:?}"
    );
}

#[test]
fn the_keyboard_presses_what_has_the_focus() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut on = false;
    let mut draw = |bench: &mut Bench| {
        bench.frame(|ui| {
            group(ui, |ui| Row::new("Quiet joins").switch(ui, &mut on));
        });
    };
    draw(&mut bench);
    bench.press(Key::Tab);
    draw(&mut bench);
    bench.press(Key::Space);
    draw(&mut bench);
    assert!(on);
}

#[test]
fn a_switch_row_announces_the_state_it_was_just_given() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut on = false;
    let mut draw = |bench: &mut Bench| {
        bench.frame(|ui| {
            group(ui, |ui| Row::new("Quiet joins").switch(ui, &mut on));
        })
    };
    let at = named(&nodes(&draw(&mut bench)), "Quiet joins")
        .rect
        .center();
    bench.click(at);
    let mut said = Vec::new();
    for _ in 0..2 {
        for event in draw(&mut bench).platform_output.events {
            if let OutputEvent::Clicked(info) = event {
                said.push(info.selected);
            }
        }
    }
    assert_eq!(said, [Some(true)]);
    assert!(on);
}

#[test]
fn a_short_link_is_still_a_fingertip_wide() {
    let found = Bench::new(Form::Phone, false).nodes(|ui| {
        button::link(ui, "Go");
        button::centred_link(ui, "Hm");
    });
    for name in ["Go", "Hm"] {
        let rect = named(&found, name).rect;
        assert!(rect.width() >= 43.9, "{name} {rect:?}");
    }
}

#[test]
fn a_field_turned_off_as_enter_is_pressed_submits_nothing() {
    for off in [false, true] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut value = String::from("abc");
        let mut submitted = false;
        let mut draw = |bench: &mut Bench, off: bool| {
            let output = bench.frame(|ui| {
                if off {
                    ui.disable();
                }
                submitted |= Field::new(&mut value, "Invite link").show(ui).submitted;
            });
            nodes(&output)
        };
        let at = named(&draw(&mut bench, false), "Invite link").rect.center();
        bench.click(at);
        draw(&mut bench, false);
        draw(&mut bench, false);
        bench.press(Key::Enter);
        draw(&mut bench, off);
        draw(&mut bench, off);
        assert_eq!(submitted, !off);
    }
}

#[test]
fn the_main_button_is_at_the_end_and_both_are_one_width() {
    for form in FORMS {
        for mirrored in [false, true] {
            let found = Bench::new(form, mirrored).nodes(|ui| {
                button::pair(
                    ui,
                    Button::secondary("Stay"),
                    Button::danger("Leave the call for now"),
                );
            });
            let stay = named(&found, "Stay").rect;
            let leave = named(&found, "Leave the call for now").rect;
            assert_eq!(stay.left() < leave.left(), !mirrored);
            assert!((stay.width() - leave.width()).abs() < 0.6);
            assert!((stay.height() - leave.height()).abs() < 0.6);
        }
    }
}

#[test]
fn a_row_mirrors_with_the_reading_direction() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let output = bench.frame(|ui| {
            group(ui, |ui| Row::new("Speaker").value("Headset").nav(ui));
        });
        let label = painted(&output, "Speaker").map(|rect| rect.center().x);
        let value = painted(&output, "Headset").map(|rect| rect.center().x);
        assert!(label.is_some() && value.is_some());
        assert_eq!(label < value, !mirrored);
    }
}

#[test]
fn a_level_runs_the_other_way_when_mirrored() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let mut value = 1.0;
        let mut rect = eframe::egui::Rect::NOTHING;
        let mut draw = |bench: &mut Bench| {
            bench.frame(|ui| rect = level(ui, "Volume", &mut value, 2.0).rect);
            rect
        };
        let rect = draw(&mut bench);
        bench.click(rect.left_center() + vec2(10.0, 0.0));
        draw(&mut bench);
        draw(&mut bench);
        assert_eq!(value > 1.0, mirrored, "{value}");
    }
}

#[test]
#[allow(clippy::expect_used)]
fn larger_text_makes_parts_taller_and_cuts_no_button() {
    let mut bench = Bench::new(Form::Phone, false);
    let draw = |ui: &mut Ui| {
        Button::primary("Hand over and leave the call")
            .wide()
            .show(ui);
        group(ui, |ui| Row::new("Speaker").nav(ui));
    };
    let before = bench.nodes(draw);
    bench.ctx.global_style_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.size *= 2.0;
        }
    });
    let after = bench.nodes(draw);
    let tall = |nodes: &[Node], name| named(nodes, name).rect.height();
    let long = "Hand over and leave the call";
    assert!(tall(&after, long) > tall(&before, long));
    assert!(tall(&after, "Speaker") >= tall(&before, "Speaker"));
    let output = bench.frame(draw);
    let words = painted(&output, long).expect("the label is painted whole");
    assert!(named(&after, long).rect.contains_rect(words));
}

#[test]
fn a_field_speaks_its_error_and_enter_submits_only_when_it_can() {
    for enabled in [false, true] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut value = String::from("abc");
        let mut submitted = false;
        let mut draw = |bench: &mut Bench| {
            let output = bench.frame(|ui| {
                let entered = Field::new(&mut value, "Invite link")
                    .hint("Paste a link")
                    .error(Some("This link has expired."))
                    .submit("Join", enabled)
                    .show(ui);
                submitted |= entered.submitted;
            });
            nodes(&output)
        };
        let found = draw(&mut bench);
        let input = named(&found, "Invite link, This link has expired.");
        assert_eq!(input.role, Role::TextInput);
        assert!(named(&found, "This link has expired.").live);
        bench.click(input.rect.center());
        draw(&mut bench);
        draw(&mut bench);
        bench.press(Key::Enter);
        draw(&mut bench);
        draw(&mut bench);
        assert_eq!(submitted, enabled);
    }
}

#[test]
fn a_double_click_in_a_field_selects_the_word() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut value = String::from("alpha beta gamma");
    let mut draw = |bench: &mut Bench| {
        bench.frame(|ui| {
            Field::new(&mut value, "Invite link").show(ui);
        })
    };
    let words = painted(&draw(&mut bench), "alpha beta gamma");
    let words = words.unwrap_or(eframe::egui::Rect::NOTHING);
    for _ in 0..2 {
        bench.click(words.left_center() + vec2(4.0, 0.0));
        draw(&mut bench);
    }
    bench.type_text("new");
    draw(&mut bench);
    assert_eq!(value, "new beta gamma");
}

#[test]
fn a_stock_button_shows_the_keyboard_focus() {
    let mut bench = Bench::new(Form::Desktop, false);
    let ring = |bench: &mut Bench| {
        let output = bench.frame(|ui| {
            let _ = ui.button("Remove setup");
        });
        output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect)
                if rect.stroke == Stroke::new(2.0, LINK))
        })
    };
    assert!(!ring(&mut bench));
    bench.press(Key::Tab);
    ring(&mut bench);
    assert!(ring(&mut bench));
}

#[test]
fn a_fields_words_sit_on_its_middle_line() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let mut value = String::new();
        let mut around = eframe::egui::Rect::NOTHING;
        let output = bench.frame(|ui| {
            let shown = ui.scope(|ui| {
                Field::new(&mut value, "Invite link")
                    .hint("Paste a link")
                    .show(ui);
            });
            around = shown.response.rect;
        });
        let words = painted(&output, "Paste a link").map(|rect| rect.center().y);
        let middle = around.center().y;
        assert!(
            words.is_some_and(|y| (y - middle).abs() < 1.5),
            "{words:?} {middle}"
        );
    }
}

#[test]
fn a_menu_opens_with_menu_roles_and_escape_closes_it() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let mut chosen = 0;
        let mut draw = |ui: &mut Ui| {
            let more = IconButton::new(Icon::More, "More").show(ui);
            menu::menu(ui, &more, "More options", menu::WIDTH, |ui| {
                menu::back(ui, "Data use", "Back");
                menu::heading(ui, "Picture");
                for (index, name) in ["Auto", "Saver"].into_iter().enumerate() {
                    if Row::new(name).tick(ui, chosen == index).clicked() {
                        chosen = index;
                    }
                }
                menu::separator(ui);
                Row::new("Remove").danger(ui);
            });
        };
        let closed = bench.nodes(&mut draw);
        assert!(!closed.iter().any(|node| node.name == "Auto"));
        let at = named(&closed, "More").rect.center();
        bench.click(at);
        bench.frame(&mut draw);
        let open = bench.nodes(&mut draw);
        check(named(&open, "Auto"), Role::MenuItemRadio, Some(true));
        check(named(&open, "Saver"), Role::MenuItemRadio, Some(false));
        check(named(&open, "Remove"), Role::MenuItem, None);
        check(named(&open, "Back, Data use"), Role::MenuItem, None);
        bench.click(named(&open, "Saver").rect.center());
        bench.frame(&mut draw);
        let picked = bench.nodes(&mut draw);
        check(named(&picked, "Saver"), Role::MenuItemRadio, Some(true));
        bench.press(Key::Escape);
        bench.frame(&mut draw);
        let after = bench.nodes(&mut draw);
        assert!(!after.iter().any(|node| node.name == "Auto"));
    }
}

#[test]
fn an_overlay_closes_by_escape_and_by_its_button_and_stays_in_the_window() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let mut open = true;
        let mut draw = |ui: &mut Ui| {
            open = overlay::overlay(ui, "leave", "Leave the call?", "Close", 440.0, |ui| {
                ui.allocate_exact_size(vec2(10.0, 3000.0), Sense::hover());
                Button::secondary("Far below").show(ui);
            });
        };
        let found = bench.nodes(&mut draw);
        check(named(&found, "Leave the call?"), Role::Heading, None);
        let title = named(&found, "Leave the call?").rect;
        let close = named(&found, "Close").rect;
        assert!(
            title.top() >= 0.0 && title.bottom() < bench.size.y,
            "{title:?}"
        );
        // At the start on the desktop, at the end on the phone.
        assert_eq!(close.center().x < title.center().x, form == Form::Desktop);
        bench.click(close.center());
        bench.frame(&mut draw);
        assert!(!open, "the button closes it on {form:?}");
        let mut open = true;
        let mut bench = Bench::new(form, false);
        let mut draw = |ui: &mut Ui| {
            open = overlay::overlay(ui, "leave", "Leave?", "Close", 440.0, |_| {});
        };
        bench.frame(&mut draw);
        bench.press(Key::Escape);
        bench.frame(&mut draw);
        assert!(!open, "Escape closes it on {form:?}");
    }
}

#[test]
fn notices_are_announced_and_a_toast_has_one_action() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let mut pressed = false;
        let mut draw = |ui: &mut Ui| {
            notice::card(
                ui,
                Meaning::Warn,
                "Your firewall may block guests",
                "",
                |ui| {
                    Button::secondary("Allow Veil").show(ui);
                },
            );
            pressed |= notice::toast(ui, "hand", "Ana raised a hand.", Some("Lower"), 96.0);
        };
        let found = bench.nodes(&mut draw);
        assert!(named(&found, "Your firewall may block guests").live);
        let toast = named(&found, "Ana raised a hand.");
        assert!(toast.live);
        let middle = bench.size.x / 2.0;
        let action = named(&found, "Lower").rect;
        assert!(toast.rect.left() < middle && action.right() > middle);
        bench.click(action.center());
        bench.frame(&mut draw);
        assert!(pressed);
    }
}

#[test]
fn a_side_panel_is_at_the_end_and_closes() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let mut open = true;
        let mut draw = |ui: &mut Ui| {
            open = page::side_panel(ui, "people", "People", "Close", false, |ui| {
                text::coloured(ui, "Waiting", Type::Small, WARN);
            });
        };
        let found = bench.nodes(&mut draw);
        let title = named(&found, "People").rect;
        assert_eq!(title.center().x > bench.size.x / 2.0, !mirrored);
        let close = named(&found, "Close").rect;
        assert_eq!(close.left() > title.right(), !mirrored);
        bench.click(close.center());
        bench.frame(&mut draw);
        assert!(!open);
    }
}

#[test]
fn a_page_goes_back_and_keeps_its_column_centred() {
    for form in FORMS {
        let mut bench = Bench::new(form, false);
        let mut back = false;
        let mut draw = |ui: &mut Ui| {
            back |= page::page(ui, "settings", "Settings", "Home", page::PAGE_WIDTH, |ui| {
                group(ui, |ui| Row::new("Language").value("English").nav(ui));
            });
        };
        let found = bench.nodes(&mut draw);
        let row = named(&found, "Language, English").rect;
        assert!((row.center().x - bench.size.x / 2.0).abs() < 1.0, "{row:?}");
        bench.click(named(&found, "Home").rect.center());
        bench.frame(&mut draw);
        assert!(back);
    }
}

#[test]
fn a_short_column_sits_just_above_centre_and_a_tall_one_keeps_a_margin() {
    // 800 high page, 400 high column: 200 each side if centred, a little less above.
    assert_eq!(page::top_space(800.0, 400.0), 180.0);
    assert_eq!(page::top_space(500.0, 900.0), 24.0);
}

#[test]
fn androids_back_closes_only_an_overlay_that_is_open() {
    let mut bench = Bench::new(Form::Phone, false);
    let mut taken = Vec::new();
    // One frame each: is the sheet asked for, and is back pressed before it is drawn?
    for (wanted, back) in [
        (false, true),
        (true, false),
        (true, false),
        (true, true),
        // Right after it closed, back is the page's again.
        (false, true),
        (true, false),
    ] {
        let mut shown = None;
        bench.frame(|ui| {
            if back {
                taken.push(overlay::take_back(ui.ctx()));
            }
            if wanted {
                let open = overlay::overlay(ui, "leave", "Leave?", "Close", 440.0, |_| {});
                shown = Some(open);
            }
        });
        assert_eq!(shown, wanted.then_some(!back), "wanted {wanted}, back {back}");
    }
    assert_eq!(taken, [false, true, false]);
}

#[test]
fn a_hairline_goes_only_between_two_rows() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut second = egui::Rect::NOTHING;
    let (mut by_hand, mut last) = (second, second);
    let mut after_line = second;
    let output = bench.frame(|ui| {
        group(ui, |ui| {
            text::section(ui, "Sound");
            Row::new("Microphone").nav(ui);
            second = Row::new("Speaker").nav(ui).rect;
            let size = vec2(ui.available_width(), 52.0);
            by_hand = ui.allocate_exact_size(size, Sense::hover()).0;
            join_rows(ui, by_hand);
            last = Row::new("Camera").nav(ui).rect;
            // A line under a row belongs to it: no hairline between them, but one under it.
            let line = ui.allocate_exact_size(vec2(size.x, 20.0), Sense::hover()).0;
            extend_row(ui, line);
            after_line = Row::new("Preview").nav(ui).rect;
            // Not after a gap.
            ui.add_space(8.0);
            let apart = ui.allocate_exact_size(size, Sense::hover()).0;
            join_rows(ui, apart);
        });
        group(ui, |ui| Row::new("Language").nav(ui));
    });
    let lines: Vec<f32> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == theme::LINE => {
                Some(points[0].y)
            }
            _ => None,
        })
        .collect();
    let tops = [second, by_hand, last, after_line].map(|row| row.top());
    assert_eq!(lines, tops);
}

#[test]
fn a_back_link_that_is_off_cannot_be_pressed() {
    for enabled in [true, false] {
        let mut bench = Bench::new(Form::Desktop, false);
        let (mut clicked, mut senses) = (false, false);
        let mut draw = |ui: &mut Ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let response = page::back_link(ui, "Home");
                clicked = response.clicked();
                senses = response.sense.senses_click();
            });
        };
        let found = bench.nodes(&mut draw);
        bench.click(named(&found, "Home").rect.center());
        bench.frame(&mut draw);
        assert_eq!((clicked, senses), (enabled, enabled));
    }
}

//! States that are easy to get wrong: what is open, off, chosen or under the pointer, and the
//! person's own text size.

use super::*;
use crate::parts::layout::across;
use crate::parts::row::inset_group;
use crate::parts::slider::slider_sized;
use crate::theme::{ACCENT, LINE, MUTED};

/// How many edges of `stroke` are painted.
fn edges(output: &egui::FullOutput, stroke: Stroke) -> usize {
    let found = output.shapes.iter().filter(|clipped| {
        matches!(&clipped.shape, Shape::Rect(rect) if rect.stroke == stroke)
    });
    found.count()
}

/// How high up each hairline is.
fn hairlines(output: &egui::FullOutput) -> Vec<f32> {
    let lines = output.shapes.iter().filter_map(|shape| match &shape.shape {
        Shape::LineSegment { points, stroke } if stroke.color == LINE => Some(points[0].y),
        _ => None,
    });
    lines.collect()
}

#[test]
fn words_are_their_own_size_times_the_persons_scale() {
    for (phone, scale) in [(false, 1.0), (true, 1.0), (true, 1.3)] {
        let mut bench = Bench::new(Form::Phone, false);
        if phone {
            crate::mobile::apply_style(&bench.ctx, scale);
        }
        bench.frame(|ui| {
            for role in Type::ALL {
                let size = text::font(ui, role).size;
                let wanted = role.size() * scale;
                assert!((size - wanted).abs() < 0.01, "{role:?} {size} {wanted}");
            }
            let size = crate::mobile::widgets::font(ui, 16.0, false).size;
            assert!((size - 16.0 * scale).abs() < 0.01, "{size}");
        });
    }
}

#[test]
fn back_closes_one_overlay_at_a_time_and_then_is_the_pages() {
    let mut bench = Bench::new(Form::Phone, false);
    let (mut under, mut over) = (true, true);
    let mut taken = Vec::new();
    for back in [false, false, true, true, true] {
        bench.frame(|ui| {
            if back {
                taken.push(overlay::take_back(ui.ctx()));
            }
            under = under && overlay::overlay(ui, "under", "Under", "Close", 440.0, |_| {});
            over = over && overlay::overlay(ui, "over", "Over", "Close", 440.0, |_| {});
        });
        if taken.len() == 1 {
            assert_eq!((under, over), (true, false), "the one on top goes first");
        }
    }
    assert_eq!(taken, [true, true, false]);
    assert!(!under);
}

#[test]
fn back_is_the_pages_when_a_button_inside_has_just_closed_the_overlay() {
    let mut bench = Bench::new(Form::Phone, false);
    let mut said = Vec::new();
    // Its own button closes it in the first frame, so it is not drawn in the second.
    for (open, back) in [(true, false), (false, true), (false, false), (false, false)] {
        bench.frame(|ui| {
            let left = overlay::back_left(ui.ctx());
            said.push((left, back && overlay::take_back(ui.ctx())));
            if open {
                overlay::overlay(ui, "leave", "Leave?", "Close", 440.0, |_| {});
            }
        });
    }
    let (no, offered, left) = ((false, false), (false, true), (true, false));
    assert_eq!(said, [no, offered, left, no]);
}

#[test]
fn a_press_of_back_that_closed_an_overlay_is_not_the_pages_too() {
    let mut bench = Bench::new(Form::Phone, false);
    let mut open = true;
    for back in [false, true, false] {
        bench.frame(|ui| {
            assert!(!overlay::back_left(ui.ctx()));
            assert_eq!(back && overlay::take_back(ui.ctx()), back);
            open = open && overlay::overlay(ui, "leave", "Leave?", "Close", 440.0, |_| {});
        });
    }
    assert!(!open);
}

#[test]
fn a_mirrored_overlay_is_as_wide_as_it_asks_and_in_the_middle() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let mut draw = |ui: &mut Ui| {
            overlay::overlay(ui, "leave", "Leave?", "Close", 440.0, |ui| {
                Button::secondary("Stay").wide().show(ui);
            });
        };
        let stay = named(&bench.nodes(&mut draw), "Stay").rect;
        assert!((stay.center().x - bench.size.x / 2.0).abs() < 1.0, "{stay:?}");
        assert!(stay.width() <= 440.0, "{stay:?}");
    }
}

#[test]
fn a_level_that_is_off_cannot_be_moved() {
    for enabled in [true, false] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut value = 1.0;
        let mut draw = |ui: &mut Ui| {
            ui.add_enabled_ui(enabled, |ui| {
                slider_sized(ui, &mut value, 2.0, vec2(200.0, 32.0), "Volume");
            });
        };
        let output = bench.frame(&mut draw);
        let filled = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect) if [ACCENT, MUTED].contains(&rect.fill))
        });
        assert_eq!(filled, enabled, "the knob stands clear of the track");
        let found = bench.nodes(&mut draw);
        let volume = named(&found, "Volume");
        assert_eq!(volume.disabled, !enabled);
        bench.click(volume.rect.left_center() + vec2(10.0, 0.0));
        bench.frame(&mut draw);
        bench.frame(&mut draw);
        assert_eq!(value < 1.0, enabled, "{value}");
    }
}

#[test]
fn a_block_inside_another_leaves_its_hairlines_alone() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut wanted = Vec::new();
    let output = bench.frame(|ui| {
        group(ui, |ui| {
            let first = Row::new("Microphone").nav(ui).rect;
            // Beside the rows, as a menu or a side panel is, so the next row still touches.
            let aside = first.translate(vec2(0.0, 300.0));
            let mut aside = ui.new_child(egui::UiBuilder::new().max_rect(aside));
            inset_group(&mut aside, |ui| {
                Row::new("Left").nav(ui);
                wanted.push(Row::new("Right").nav(ui).rect.top());
            });
            // A menu has its own row height, which is how a row knows that it is not in a block.
            aside.spacing_mut().interact_size.y = 38.0;
            Row::new("In a menu").nav(&mut aside);
            wanted.push(Row::new("Speaker").nav(ui).rect.top());
        });
    });
    assert_eq!(hairlines(&output), wanted);
}

#[test]
fn the_chosen_segment_has_an_edge() {
    for enabled in [true, false] {
        let mut bench = Bench::new(Form::Desktop, false);
        let output = bench.frame(|ui| {
            ui.add_enabled_ui(enabled, |ui| {
                segmented(ui, "Blur", &["Off", "Light", "Strong"], &mut 1);
            });
        });
        assert_eq!(chosen_edges(&output).len(), usize::from(enabled));
    }
}

#[test]
fn a_switch_on_its_own_shows_the_pointer_unless_it_is_off_limits() {
    for enabled in [true, false] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut draw = |ui: &mut Ui| {
            ui.add_enabled_ui(enabled, |ui| switch(ui, &mut false, "Mirror"));
        };
        let edge = Stroke::new(1.0, MUTED);
        let at = named(&bench.nodes(&mut draw), "Mirror").rect.center();
        assert_eq!(edges(&bench.frame(&mut draw), edge), 0, "not under the pointer");
        bench.point(at);
        bench.frame(&mut draw);
        assert_eq!(edges(&bench.frame(&mut draw), edge), usize::from(enabled));
    }
}

#[test]
fn an_off_switch_on_a_lit_row_has_an_edge() {
    for (on, wanted) in [(false, 1), (true, 0)] {
        let mut bench = Bench::new(Form::Desktop, false);
        let mut value = on;
        let mut draw = |ui: &mut Ui| {
            group(ui, |ui| Row::new("Mirror").switch(ui, &mut value));
        };
        let edge = Stroke::new(1.0, MUTED);
        let at = named(&bench.nodes(&mut draw), "Mirror").rect.center();
        assert_eq!(edges(&bench.frame(&mut draw), edge), 0, "not under the pointer");
        bench.point(at);
        bench.frame(&mut draw);
        assert_eq!(edges(&bench.frame(&mut draw), edge), wanted, "on: {on}");
    }
}

#[test]
fn a_part_in_a_corner_reads_the_same_way_as_the_rest() {
    for mirrored in [false, true] {
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let output = bench.frame(|ui| {
            // Filled from the end of the line.
            ui.with_layout(across(!mirrored), |ui| {
                ui.set_width(300.0);
                group(ui, |ui| Row::new("Speaker").value("Headset").nav(ui));
            });
        });
        let label = painted(&output, "Speaker").map(|rect| rect.center().x);
        let value = painted(&output, "Headset").map(|rect| rect.center().x);
        assert!(label.is_some() && value.is_some());
        assert_eq!(label < value, !mirrored);
    }
}

#[test]
fn a_long_menu_uses_the_height_of_the_window() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut draw = |ui: &mut Ui| {
        let more = IconButton::new(Icon::More, "More").show(ui);
        menu::menu(ui, &more, "More options", menu::WIDTH, |ui| {
            for index in 0..15 {
                Row::new(&format!("Row {index}")).nav(ui);
            }
        });
    };
    let at = named(&bench.nodes(&mut draw), "More").rect.center();
    bench.click(at);
    for _ in 0..3 {
        bench.frame(&mut draw);
    }
    let output = bench.frame(&mut draw);
    let last = output.shapes.iter().find_map(|shape| match &shape.shape {
        Shape::Text(words) if words.galley.job.text == "Row 14" => {
            let rect = words.galley.rect.translate(words.pos.to_vec2());
            Some(shape.clip_rect.contains_rect(rect))
        }
        _ => None,
    });
    assert_eq!(last, Some(true), "the last row shows without scrolling");
}

#[test]
fn a_hint_shows_for_the_keyboard_too() {
    let mut bench = Bench::new(Form::Desktop, false);
    let mut draw = |ui: &mut Ui| {
        Button::secondary("Relay").hint("Hides your address").show(ui);
    };
    let output = bench.frame(&mut draw);
    assert!(painted(&output, "Hides your address").is_none());
    bench.press(Key::Tab);
    for _ in 0..3 {
        bench.frame(&mut draw);
    }
    let output = bench.frame(&mut draw);
    assert!(painted(&output, "Hides your address").is_some());
}

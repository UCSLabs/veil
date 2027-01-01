use super::*;
use crate::model::Call;
use crate::model::handover::{Bar, Successor};
use crate::parts::testing::{Bench, Node, named};
use std::time::Instant;

fn view(host: bool) -> CallView {
    CallView::new(Call::live("t".into(), "Ana", host, Instant::now()), None)
}

#[test]
fn a_plain_call_leaves_at_once_and_a_persistent_host_is_asked() {
    let mut plain = view(true);
    assert!(!leave_clicked(&mut plain));
    let mut persistent = view(true);
    persistent.call.handover.persistent = true;
    assert!(leave_clicked(&mut persistent));
    assert_eq!(persistent.leave_dialog, Some(LeaveDialog::default()));
}

#[test]
fn someone_removed_earlier_needs_a_second_admit() {
    let mut host = view(true);
    host.call.handover.removed_earlier = vec![4];
    assert!(!admit_clicked(&mut host, 4));
    assert!(admit_clicked(&mut host, 4));
    assert!(admit_clicked(&mut host, 5), "others are admitted at once");
}

fn choices(names: &[&str]) -> Handover {
    let bars = [Bar::Good, Bar::Ok, Bar::Poor];
    Handover {
        persistent: true,
        choices: names
            .iter()
            .enumerate()
            .map(|(i, name)| Successor {
                id: i as u32 + 1,
                name: (*name).to_owned(),
                bar: bars[i % 3],
            })
            .collect(),
        ..Default::default()
    }
}

/// What a screen reader gets from the leave dialog.
fn leaving(form: Form, mirrored: bool, state: LeaveDialog, handover: &Handover) -> Vec<Node> {
    let mut bench = Bench::new(form, mirrored);
    bench.nodes(|ui| {
        let mut state = state;
        leave_dialog(ui, &mut state, handover);
    })
}

#[test]
fn every_stage_says_what_leaving_does_in_both_directions() {
    let ending = LeaveDialog {
        ending: true,
        ..Default::default()
    };
    let with = |stage| Handover {
        stage,
        ..choices(&["Bo"])
    };
    let idle = LeaveDialog::default();
    for form in [Form::Desktop, Form::Phone] {
        for mirrored in [false, true] {
            let say = |state, handover: &Handover, words: &[&str]| {
                let found = leaving(form, mirrored, state, handover);
                for word in words {
                    named(&found, word);
                }
            };
            say(
                idle,
                &with(Stage::Idle),
                &[
                    "Pick who hosts next, so the call goes on.",
                    LINKS,
                    "Hand over and leave",
                    END,
                ],
            );
            say(
                ending,
                &with(Stage::Idle),
                &["End the call for everyone?", "End call", "Back"],
            );
            say(idle, &choices(&[]), &[NOBODY, "End call"]);
            say(idle, &with(Stage::Failed), &[FAILED, "Stay", "End call"]);
            say(
                idle,
                &with(Stage::Handing(String::new())),
                &["Handing over…", LINKS],
            );
        }
    }
}

#[test]
fn the_dialogs_follow_the_pages_direction() {
    for mirrored in [false, true] {
        let mut host = view(true);
        host.call.handover = choices(&["Bo"]);
        host.leave_dialog = Some(LeaveDialog::default());
        let mut bench = Bench::new(Form::Desktop, mirrored);
        let found = bench.nodes(|ui| show(&mut host, ui));
        let (cancel, go) = (named(&found, "Cancel"), named(&found, "Hand over and leave"));
        assert_eq!(go.rect.left() > cancel.rect.left(), !mirrored);
    }
}

#[test]
fn the_buttons_stay_in_view_however_many_can_take_over() {
    let long = "Maximiliana Featherstonehaugh-Cholmondeley of the Northern Office";
    let handover = choices(&[long; 20]);
    for (form, size) in [
        (Form::Desktop, vec2(1024.0, 640.0)),
        (Form::Phone, vec2(360.0, 640.0)),
    ] {
        for mirrored in [false, true] {
            let mut bench = Bench::new(form, mirrored);
            bench.size = size;
            let found = bench.nodes(|ui| {
                leave_dialog(ui, &mut LeaveDialog::default(), &handover);
            });
            for name in ["Hand over and leave", END] {
                let rect = named(&found, name).rect;
                assert!(
                    rect.top() > 0.0 && rect.bottom() <= size.y,
                    "{form:?} {name}: {rect:?}"
                );
                assert!(
                    rect.left() >= 0.0 && rect.right() <= size.x,
                    "{form:?} {name}: {rect:?}"
                );
                assert!(rect.height() >= form.target());
            }
        }
    }
}

#[test]
fn the_keyboard_starts_at_the_top_and_can_pick_and_hand_over() {
    let handover = choices(&["Bo"]);
    let mut bench = Bench::new(Form::Desktop, false);
    let mut state = LeaveDialog::default();
    bench.nodes(|ui| {
        leave_dialog(ui, &mut state, &handover);
    });
    let mut order = Vec::new();
    for _ in 0..6 {
        bench.press(egui::Key::Tab);
        let found = bench.nodes(|ui| {
            leave_dialog(ui, &mut state, &handover);
        });
        order.extend(
            found
                .into_iter()
                .filter(|node| node.focused)
                .map(|node| node.name),
        );
    }
    assert_eq!(
        order,
        [
            "Close",
            "Automatic (best connection)",
            "Bo, Good",
            "Cancel",
            "Hand over and leave",
            END
        ]
    );
}

#[test]
fn the_relay_question_names_the_person_and_what_they_would_see() {
    for form in [Form::Desktop, Form::Phone] {
        for mirrored in [false, true] {
            let mut bench = Bench::new(form, mirrored);
            let mut answer = None;
            let found = bench.nodes(|ui| answer = relay_question(ui, "Amara"));
            assert_eq!(answer, None);
            assert!(
                found
                    .iter()
                    .any(|node| node.name.contains("Amara") && node.name.contains("IP"))
            );
            let stay = named(&found, "Stay").rect;
            assert!(stay.height() >= form.target());
            bench.click(stay.center());
            bench.frame(|ui| answer = answer.or(relay_question(ui, "Amara")));
            assert_eq!(answer, Some(true));
        }
    }
}

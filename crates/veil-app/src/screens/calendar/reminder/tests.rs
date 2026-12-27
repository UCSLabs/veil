use super::*;
use crate::calendar::Draft;
use mailcraft_time::DateTime;

#[test]
fn home_counts_tomorrows_capsule_and_chooses_start_or_join() {
    let here = calendar::zone();
    let day = Date::new(2026, 12, 7).unwrap();
    let midnight = DateTime::at_midnight(day.add_days(1));
    let now = here.instant(midnight) - 60;
    let mut store = Store::open(None);
    for title in ["First", "Second", "Third"] {
        store
            .put(
                None,
                &Draft {
                    title: title.into(),
                    start: midnight.add_minutes(-30),
                    minutes: 60,
                    people: Vec::new(),
                    notes: String::new(),
                    reminder: None,
                },
                "Max",
            )
            .unwrap();
    }
    assert_eq!(home_rows(&store, now, here, None).len(), 3);
    let next = store
        .put(
            None,
            &Draft {
                title: String::from("After midnight"),
                start: midnight,
                minutes: 30,
                people: Vec::new(),
                notes: String::new(),
                reminder: Some(5),
            },
            "Max",
        )
        .unwrap();
    let due = store.due(now).remove(0);
    assert_eq!(due.id, next);
    assert_eq!(due.start.date, day.add_days(1));
    assert_eq!(home_rows(&store, now, here, Some(&due)).len(), 2);
    assert_eq!(CapsuleAction::for_meeting(&due), CapsuleAction::Start);

    let mut guest = Store::open(None);
    guest
        .import(store.export(next).unwrap().as_bytes())
        .unwrap();
    let due = guest.due(now).remove(0);
    assert_eq!(CapsuleAction::for_meeting(&due), CapsuleAction::Join);
}

#[test]
fn calendar_capsule_stays_compact_inside_a_tall_scroll_area() {
    let ctx = egui::Context::default();
    let day = Date::new(2026, 12, 7).unwrap();
    let start = DateTime::new(day, 10, 0, 0).unwrap();
    let due = Due {
        id: 1,
        day,
        title: String::from("Standup"),
        start,
        starts_at: 300,
        hosting: true,
    };
    let mut capsule_height = 0.0;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(248.0, 600.0),
            )),
            ..Default::default()
        },
        |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let top = ui.cursor().min.y;
                let _ = capsule_frame(ui, 0, &due);
                capsule_height = ui.cursor().min.y - top;
            });
        },
    );
    output.textures_delta.clear();
    assert!(
        capsule_height > 20.0 && capsule_height < 80.0,
        "capsule height was {capsule_height}, expected compact row rather than filling ScrollArea"
    );
}

#[test]
fn quick_join_keeps_the_name_field_visible_while_typing() {
    let ctx = egui::Context::default();
    let day = Date::new(2026, 12, 7).unwrap();
    let mut name = String::new();
    let mut join = QuickJoin {
        id: 1,
        day,
        invite: String::new(),
        problem: None,
        ask_name: true,
        focus: true,
    };
    let run = |name: &mut String, join: &mut QuickJoin, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(640.0, 480.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let (open, _) = quick_join_dialog(ui, "Standup", name, join);
                assert!(open);
            },
        );
        output.textures_delta.clear();
    };
    run(&mut name, &mut join, Vec::new());
    run(
        &mut name,
        &mut join,
        vec![egui::Event::Text(String::from("A"))],
    );
    assert_eq!(name, "A");
    assert!(
        join.ask_name,
        "name input must remain visible after first character"
    );
    run(
        &mut name,
        &mut join,
        vec![egui::Event::Text(String::from("lice"))],
    );
    assert_eq!(name, "Alice");
}

#[test]
fn countdown_uses_units_that_fit_the_time_remaining() {
    assert_eq!(countdown(0, 0), "Starting now");
    assert_eq!(countdown(31, 0), "in 1 min");
    assert_eq!(countdown(4 * 3_600, 0), "in 4 h");
    assert_eq!(countdown(86_400, 0), "in 1 day");
    assert_eq!(countdown(86_460, 0), "in 1 day");
    assert_eq!(countdown(2 * 86_400, 0), "in 2 days");
    assert_eq!(countdown(0, 5), "Just started");
    assert_eq!(countdown(0, 7 * 60 + 20), "Started 7 min ago");
    assert_eq!(countdown(0, 10 * 60), "Started 10 min ago");
}

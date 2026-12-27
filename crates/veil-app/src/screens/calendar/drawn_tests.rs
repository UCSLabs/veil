//! Draws the calendar with no window, in English and Hebrew, at the sizes and text scales it
//! has to fit.

use eframe::egui::{Key, Rect, Role, Ui, vec2};
use mailcraft_model::Id;
use mailcraft_time::{Date, Weekday, month_name, month_short};

use super::{Days, dialogs, open_details, page, reminder, words};
use crate::app::{Screen, VeilApp};
use crate::calendar::{self, Draft};
use crate::i18n::{Lang, set_current, tr};
use crate::parts::layout::Form;
use crate::parts::missed;
use crate::parts::testing::{Bench, Node, named, painted};

struct Drawn {
    bench: Bench,
    app: VeilApp,
}

impl Drawn {
    fn new(hebrew: bool) -> Self {
        let bench = Bench::new(Form::Desktop, hebrew);
        let mut app = VeilApp::open(&bench.ctx, None, None, false);
        set_current(if hebrew { Lang::He } else { Lang::En });
        app.name = String::from("Jo");
        app.screen = Screen::Calendar;
        app.calendar_view.days = Days::Day;
        // A Tuesday that is never today, so no test depends on when it runs.
        app.calendar_view.date = Date::new(2031, 12, 9).unwrap();
        Self { bench, app }
    }

    /// A meeting on the day in view.
    fn meeting(&mut self, title: &str, hour: i64, minutes: i64) -> Id {
        let day = self.app.calendar_view.date;
        let draft = Draft {
            title: title.into(),
            start: mailcraft_time::DateTime::at_midnight(day).add_minutes(hour * 60),
            minutes,
            people: vec![String::from("דנה")],
            notes: String::new(),
            reminder: Some(5),
        };
        self.app.calendar.put(None, &draft, "Jo").unwrap()
    }

    /// The same meeting as its guest has it, in a calendar with nothing else.
    fn received(&mut self, title: &str) -> Id {
        let id = self.meeting(title, 10, 60);
        let file = self.app.calendar.export(id).unwrap();
        self.app.calendar.remove(id).unwrap();
        self.app.calendar.import(file.as_bytes()).unwrap();
        let day = self.app.calendar_view.date;
        self.app.calendar.between(day, day)[0].event.id
    }

    fn nodes(&mut self) -> Vec<Node> {
        let app = &mut self.app;
        self.bench.nodes(|ui| draw(app, ui))
    }

    fn click(&mut self, name: &str) -> Vec<Node> {
        let at = named(&self.nodes(), name).rect.center();
        self.bench.click(at);
        self.nodes()
    }
}

/// The page over the whole window, and its dialogs.
fn draw(app: &mut VeilApp, ui: &mut Ui) {
    let window = Rect::from_min_size(eframe::egui::Pos2::ZERO, ui.ctx().content_rect().size());
    let mut whole = ui.new_child(eframe::egui::UiBuilder::new().max_rect(window));
    page(app, &mut whole);
    dialogs::show(app, &whole);
}

fn starting<'a>(nodes: &'a [Node], name: &str) -> &'a Node {
    nodes
        .iter()
        .find(|node| node.name.starts_with(name))
        .unwrap_or_else(|| panic!("nothing starts {name:?} in {nodes:#?}"))
}

#[test]
fn every_word_put_together_has_hebrew() {
    set_current(Lang::He);
    let names = Weekday::ALL
        .iter()
        .flat_map(|day| [day.name(), day.short()])
        .chain((1..=12).flat_map(|month| [month_name(month), month_short(month)]));
    for name in names.chain(words::MESSAGES) {
        assert_ne!(tr(name), name, "no Hebrew for {name:?}");
    }
    set_current(Lang::En);
}

/// The store and the reader of files keep their messages in English, so each has a row here.
#[test]
fn the_calendars_own_messages_are_known() {
    let sources = concat!(
        include_str!("../../calendar.rs"),
        include_str!("../../calendar/store.rs"),
        include_str!("../../calendar/sharing.rs"),
        include_str!("files.rs"),
    );
    let joined: String = sources.split("\\\n").map(str::trim_start).collect();
    for message in words::MESSAGES {
        // Names of values are ours, so only the words between them have to match.
        for part in message.split(['{', '}']).step_by(2) {
            assert!(joined.contains(part), "{part:?} is not said any more");
        }
    }
}

#[test]
fn a_message_keeps_its_values_in_hebrew() {
    set_current(Lang::He);
    let said = words::said("Your calendar could not be saved: disk full");
    assert!(said.contains("disk full"), "{said}");
    assert!(!said.contains("Your calendar"), "{said}");
    assert_eq!(words::said("Something new."), "Something new.");
    set_current(Lang::En);
    let plain = "Your calendar could not be saved: disk full";
    assert_eq!(words::said(plain), plain);
}

#[test]
fn hebrew_says_everything_but_the_names() {
    let mut drawn = Drawn::new(true);
    let id = drawn.meeting("סקירה", 10, 60);
    let day = drawn.app.calendar_view.date;
    missed::take();
    drawn.nodes();
    drawn.app.calendar_view.days = Days::Week;
    drawn.nodes();
    open_details(&mut drawn.app, id, day);
    drawn.nodes();
    drawn.app.calendar_view.open = None;
    let start = mailcraft_time::DateTime::at_midnight(day);
    dialogs::open_editor(&mut drawn.app, start);
    drawn.nodes();
    drawn.app.calendar_view.editor = None;
    drawn.app.calendar_view.settings = Some(drawn.app.calendar.settings.clone());
    drawn.nodes();
    let left: Vec<_> = missed::take()
        .into_iter()
        .filter(|words| words != "Jo")
        .collect();
    assert!(left.is_empty(), "still English: {left:?}");
}

#[test]
fn hebrew_turns_the_page_round() {
    let places = |hebrew| {
        let mut drawn = Drawn::new(hebrew);
        drawn.meeting("Standup", 10, 60);
        let nodes = drawn.nodes();
        let month = starting(&nodes, tr("Previous month")).rect.center().x;
        let block = starting(&nodes, "Standup").rect.center().x;
        (month, block)
    };
    let (month, block) = places(false);
    assert!(month < block);
    let (month, block) = places(true);
    assert!(block < month);
}

#[test]
fn a_meeting_is_read_out_with_its_time_and_host() {
    let mut drawn = Drawn::new(false);
    drawn.meeting("Standup", 10, 60);
    let nodes = drawn.nodes();
    let block = starting(&nodes, "Standup, ");
    assert_eq!(block.role, Role::Button);
    assert!(block.name.contains("10:00 – 11:00"), "{}", block.name);
    assert!(block.name.contains("You host"), "{}", block.name);
}

#[test]
fn a_free_time_offers_to_book_only_when_it_is_reached() {
    let mut drawn = Drawn::new(false);
    let nodes = drawn.nodes();
    let slot = starting(&nodes, "New meeting, ").rect.center();
    let app = &mut drawn.app;
    let offers = |output: &eframe::egui::FullOutput| {
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, eframe::egui::Shape::Text(text)
                if text.galley.job.text.starts_with("Book "))
        })
    };
    assert!(!offers(&drawn.bench.frame(|ui| draw(app, ui))));
    drawn.bench.click(slot);
    drawn.bench.frame(|ui| draw(app, ui));
    assert!(app.calendar_view.editor.is_some(), "a click books there");
    app.calendar_view.editor = None;
    drawn.bench.frame(|ui| draw(app, ui));
    assert!(offers(&drawn.bench.frame(|ui| draw(app, ui))));
}

#[test]
fn the_page_fits_the_smallest_window_and_large_text() {
    for hebrew in [false, true] {
        for (size, scale) in [(vec2(880.0, 600.0), 1.0), (vec2(1280.0, 800.0), 1.5)] {
            let mut drawn = Drawn::new(hebrew);
            drawn.bench.size = size;
            drawn.bench.ctx.all_styles_mut(|style| {
                for font in style.text_styles.values_mut() {
                    font.size *= scale;
                }
            });
            drawn.meeting(&"A long name for a meeting ".repeat(4), 10, 60);
            let window = Rect::from_min_size(eframe::egui::Pos2::ZERO, size);
            let nodes = drawn.nodes();
            let mut seen = Vec::new();
            let views = ["Day", "Week"].map(|view| format!("{}, {}", tr("Days in view"), tr(view)));
            let names = ["Home", "Calendar settings", "New meeting"].map(tr);
            for name in names.into_iter().chain(views.iter().map(String::as_str)) {
                let rect = nodes.iter().find(|node| node.name == name).unwrap().rect;
                assert!(
                    window.contains_rect(rect),
                    "{name} is at {rect:?} in {size:?}"
                );
                seen.push((name, rect));
            }
            for (i, (name, rect)) in seen.iter().enumerate() {
                for (other, place) in &seen[i + 1..] {
                    let shared = rect.shrink(0.5).intersect(place.shrink(0.5));
                    assert!(!shared.is_positive(), "{name} is over {other}");
                }
            }
        }
    }
}

#[test]
fn a_dialog_fits_the_smallest_window() {
    let mut drawn = Drawn::new(false);
    drawn.bench.size = vec2(880.0, 600.0);
    let day = drawn.app.calendar_view.date;
    let id = drawn.meeting("Standup", 10, 60);
    open_details(&mut drawn.app, id, day);
    let nodes = drawn.nodes();
    let window = Rect::from_min_size(eframe::egui::Pos2::ZERO, drawn.bench.size);
    for name in ["Close", "Edit meeting", "Start call", "Delete meeting"] {
        let rect = named(&nodes, name).rect;
        assert!(window.contains_rect(rect), "{name} is at {rect:?}");
    }
}

#[test]
fn a_received_meeting_is_joined_with_the_hosts_link() {
    let mut drawn = Drawn::new(false);
    let id = drawn.received("Standup");
    let day = drawn.app.calendar_view.date;
    open_details(&mut drawn.app, id, day);
    let nodes = drawn.nodes();
    assert!(named(&nodes, "Join").disabled, "nothing to join yet");
    starting(&nodes, "Remind me");
    assert!(nodes.iter().all(|node| node.name != "Edit meeting"));
    drawn.app.calendar_view.invite = String::from("veil://x");
    assert!(!named(&drawn.nodes(), "Join").disabled);
}

#[test]
fn deleting_asks_first() {
    let mut drawn = Drawn::new(false);
    let id = drawn.meeting("Standup", 10, 60);
    let day = drawn.app.calendar_view.date;
    open_details(&mut drawn.app, id, day);
    drawn.click("Delete meeting");
    assert_eq!(drawn.app.calendar.len(), 1);
    let nodes = drawn.click("Cancel");
    named(&nodes, "Start call");
    drawn.click("Delete meeting");
    drawn.click("Delete meeting");
    assert_eq!(drawn.app.calendar.len(), 0);
}

#[test]
fn the_keyboard_reaches_the_new_meeting_button() {
    let mut drawn = Drawn::new(false);
    drawn.nodes();
    for _ in 0..12 {
        drawn.bench.press(Key::Tab);
        let nodes = drawn.nodes();
        if named(&nodes, "New meeting").focused {
            drawn.bench.press(Key::Enter);
            drawn.nodes();
            assert!(drawn.app.calendar_view.editor.is_some());
            return;
        }
    }
    panic!("Tab never reached New meeting");
}

#[test]
fn the_time_of_a_meeting_about_to_start_is_said_in_hebrew() {
    let mut bench = Bench::new(Form::Desktop, true);
    let due = calendar::Due {
        id: 1,
        day: Date::new(2031, 12, 9).unwrap(),
        title: String::from("סקירה"),
        start: mailcraft_time::DateTime::at_midnight(Date::new(2031, 12, 9).unwrap()),
        starts_at: 300,
        hosting: true,
    };
    missed::take();
    let output = bench.frame(|ui| {
        reminder::draw_capsule(ui, 0, &due);
    });
    assert!(painted(&output, "סקירה").is_some());
    assert!(missed::take().is_empty());
}

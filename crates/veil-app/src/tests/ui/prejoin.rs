//! The desktop pre-join screen: the picture with nothing on it, the devices, the name and the
//! call's settings beside it, the effects under it, the firewall and the demo.

use eframe::egui::{self, Key, Modifiers, Rect, vec2};
use veil_media::{Blur, Filter};

use super::{Folder, Page};
use crate::app::{Screen, VeilApp};
use crate::data_use::DataUse;
use crate::devices::Device as Listed;
use crate::firewall::{Profile, State};
use crate::i18n::{Lang, set_current};
use crate::model::CallStatus;
use crate::parts::missed;
use crate::screens::prejoin::draw;
use crate::screens::prejoin::preview::{Device, Devices};

fn pre_join(host: bool) -> Page {
    let mut page = Page::desktop();
    page.app.screen = Screen::PreJoin { host };
    page.settle();
    page
}

/// The microphone's row, while it is off and the computer's default.
const MIC: &str = "Microphone off, System default";

fn devices(camera: Device, mic: Device) -> Devices {
    Devices {
        camera,
        mic,
        ask: false,
    }
}

fn failed() -> Device {
    Device::Failed(String::from("capture failed: open"))
}

/// The screen with devices or a firewall this computer does not have.
fn drawn(show: fn(&mut VeilApp, &mut eframe::egui::Ui)) -> Page {
    let mut page = pre_join(true);
    page.draw = show;
    page.settle();
    page
}

/// A window tall enough to show everything in the column without scrolling it.
fn tall() -> Page {
    let mut page = pre_join(true);
    page.size = vec2(1280.0, 1600.0);
    page.settle();
    page
}

fn listed(id: &str, name: &str) -> Listed {
    Listed {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn the_demo_goes_from_home_to_a_simulated_call() {
    let mut page = Page::desktop();
    page.click("Settings");
    page.click("Demo call");
    page.expect("Other people are simulated.");
    page.click("Start call");
    let view = page.view();
    assert!(view.call.demo && view.call.is_host);
    let you = view.call.you().expect("you");
    assert!(you.muted && !you.camera, "as chosen before joining");
    page.expect("Demo");
}

#[test]
fn back_and_escape_return_home() {
    let mut page = pre_join(false);
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));

    let mut page = pre_join(false);
    page.press(Modifiers::NONE, Key::Escape);
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn escape_closes_the_top_layer_before_it_leaves_the_page() {
    let mut page = pre_join(false);
    page.app.diagnostics.open();
    page.settle();
    page.press(Modifiers::NONE, Key::Escape);
    assert!(!page.app.diagnostics.open);
    assert!(matches!(page.app.screen, Screen::PreJoin { .. }));

    page.click(MIC);
    page.expect("Noise suppression");
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Noise suppression");
    assert!(matches!(page.app.screen, Screen::PreJoin { .. }));

    page.click("Your name");
    page.press(Modifiers::NONE, Key::Escape);
    assert!(matches!(page.app.screen, Screen::PreJoin { .. }));
    page.press(Modifiers::NONE, Key::Escape);
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn devices_that_are_off_say_so_in_words_and_state() {
    let page = pre_join(false);
    page.expect("Microphone off");
    page.expect("Camera off");
    assert!(!page.is_on("Microphone") && !page.is_on("Camera"));
}

#[test]
fn devices_in_use_are_named() {
    let mut page = drawn(|app, ui| {
        draw(app, ui, false, &devices(Device::On, Device::On), None);
    });
    assert!(page.is_on("Microphone") && page.is_on("Camera"));
    page.app.devices = crate::devices::DeviceLists::default();
    page.settle();
    for name in ["Microphone, System default", "Speaker, System default", "Camera, Default camera"]
    {
        page.centre(name);
    }
    page.expect("Starting camera…");
    page.app.devices.mics = vec![listed("m1", "Headset")];
    page.app.media.choose_mic(Some("m1".into()));
    page.app.devices.cameras = vec![listed("c1", "Webcam")];
    page.settle();
    page.centre("Microphone, Headset");
    page.centre("Camera, Webcam");
}

#[test]
fn devices_that_do_not_work_look_off_and_you_can_still_join() {
    let mut page = drawn(|app, ui| {
        draw(app, ui, true, &devices(failed(), failed()), None);
    });
    assert!(!page.is_on("Microphone") && !page.is_on("Camera"));
    page.expect("Veil can't use your camera or microphone");
    page.expect("Veil can't use your microphone");
    page.expect("Camera unavailable");
    page.hover("Veil can't use your camera or microphone");
    page.expect("capture failed: open");
    // The demo, so that no engine starts.
    page.app.demo = true;
    (page.app.want_camera, page.app.want_mic) = (true, true);
    page.settle();
    page.click("Start call");
    let you = page.view().call.you().expect("you").clone();
    assert!(you.muted && !you.camera, "as the screen showed");
    assert!(
        page.app.want_camera && page.app.want_mic,
        "kept for next time"
    );
}

#[test]
fn one_broken_device_does_not_blame_the_other() {
    let page = drawn(|app, ui| {
        draw(app, ui, true, &devices(Device::On, failed()), None);
    });
    page.expect("Veil can't use your microphone");
    page.expect_none("Veil can't use your camera");
    assert!(page.is_on("Camera"));

    let page = drawn(|app, ui| {
        draw(app, ui, true, &devices(failed(), Device::On), None);
    });
    page.expect("Veil can't use your camera");
    page.expect("Camera unavailable");
    assert!(page.is_on("Microphone"));
}

#[test]
fn a_call_needs_a_name() {
    let mut page = pre_join(true);
    page.app.name.clear();
    page.settle();
    page.expect("Enter your name first.");
    assert!(page.is_disabled("Start call"));
    page.click("Your name, Enter your name first.");
    page.type_text("Sam");
    assert_eq!(page.app.name, "Sam");
    assert!(!page.is_disabled("Start call"));
}

#[test]
fn the_lobby_is_explained_on_the_main_button() {
    for (host, button, hint) in [
        (true, "Start call", "You let people in from the lobby."),
        (false, "Join now", "The host lets you in."),
    ] {
        let mut page = pre_join(host);
        page.hover(button);
        page.expect(hint);
    }
}

#[test]
fn a_blocked_host_is_told_and_offered_one_fix() {
    let page = drawn(|app, ui| {
        let blocked = (State::Blocked(Profile::Private), Some(Profile::Private));
        draw(
            app,
            ui,
            true,
            &devices(Device::Off, Device::Off),
            Some(&blocked),
        );
    });
    page.expect("Your firewall may block guests");
    let (words, fix) = (
        page.centre("Your firewall may block guests"),
        page.centre("Allow guests"),
    );
    assert!((words.y - fix.y).abs() < 2.0, "one row");
    assert!(page.centre("Start call").y > fix.y);

    let page = drawn(|app, ui| {
        let public = (State::Blocked(Profile::Public), Some(Profile::Public));
        draw(
            app,
            ui,
            true,
            &devices(Device::Off, Device::Off),
            Some(&public),
        );
    });
    page.expect("This network is set to Public");
    page.expect("Allow on Public networks");
}

#[test]
fn checking_the_firewall_does_not_move_the_main_button() {
    let still = pre_join(true).centre("Start call");
    let page = drawn(|app, ui| {
        let checking = (State::Checking, None);
        draw(
            app,
            ui,
            true,
            &devices(Device::Off, Device::Off),
            Some(&checking),
        );
    });
    page.expect("Checking your firewall…");
    assert!((page.centre("Start call").y - still.y).abs() < 1.0);
    let page = drawn(|app, ui| {
        let allowed = (State::Allowed, None);
        let off = devices(Device::Off, Device::Off);
        draw(app, ui, true, &off, Some(&allowed));
    });
    assert!((page.centre("Start call").y - still.y).abs() < 1.0);
}

#[test]
fn a_host_is_asked_once_about_the_router() {
    for size in [vec2(1280.0, 800.0), vec2(360.0, 900.0)] {
        for (answer, opens) in [("Allow", true), ("Not now", false)] {
            let mut page = pre_join(true);
            page.size = size;
            page.settle();
            assert!(!page.app.connection.saved.open_port, "off until yes");
            page.expect("Open a port on your router?");
            page.hover("Not now");
            page.expect("Change it any time in Settings > Connection.");
            page.click(answer);
            let saved = &page.app.connection.saved;
            assert!(saved.asked_open_port);
            assert_eq!(saved.open_port, opens, "{answer}");
            page.expect_none("Open a port on your router?");
        }
    }
}

#[test]
fn the_router_question_explains_itself() {
    let mut page = pre_join(true);
    for name in ["Open a port on your router?", "Allow"] {
        page.hover(name);
        page.expect(crate::screens::connection::ROUTER_HELP);
    }
}

#[test]
fn an_answer_that_cannot_be_saved_still_counts_for_this_run() {
    let mut page = pre_join(true);
    page.app.connection.saved.port = "not a port".into();
    page.click("Allow");
    let saved = &page.app.connection.saved;
    assert!(saved.open_port && saved.asked_open_port);
    page.expect_none("Open a port on your router?");
}

#[test]
fn a_local_only_host_and_the_demo_are_not_asked_about_the_router() {
    let mut page = pre_join(true);
    page.app.connection.saved.local_only = true;
    page.settle();
    page.expect("Start call");
    page.expect_none("Open a port on your router?");

    page.app.connection.saved.local_only = false;
    page.app.demo = true;
    page.settle();
    page.expect_none("Open a port on your router?");
}

#[test]
fn the_router_question_stands_above_the_firewall_warning() {
    let page = drawn(|app, ui| {
        let blocked = (State::Blocked(Profile::Private), Some(Profile::Private));
        let off = devices(Device::Off, Device::Off);
        draw(app, ui, true, &off, Some(&blocked));
    });
    let question = page.centre("Open a port on your router?").y;
    let warning = page.centre("Your firewall may block guests").y;
    assert!((question - page.centre("Not now").y).abs() < 2.0, "one row");
    assert!(question < warning && warning < page.centre("Start call").y);
}

#[test]
fn a_guest_sees_none_of_the_hosts_choices() {
    let page = pre_join(false);
    page.expect_none("Open a port on your router?");
    page.expect("Data use, Auto");
    page.expect_none("Keep going if I leave");
}

#[test]
fn the_calls_settings_are_on_the_page() {
    let mut page = pre_join(true);
    assert!(!page.is_on("Keep going if I leave"));
    page.click("Keep going if I leave");
    assert!(page.is_on("Keep going if I leave") && page.app.persistent_call);
    page.hover("Data use, Saver");
    page.expect(DataUse::Saver.help());
    page.click("Data use, Audio");
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    assert!(page.is_on("Data use, Audio"));
}

#[test]
fn each_device_opens_its_list_under_it() {
    let mut page = tall();
    // Opening a menu reads the real devices, so these replace them.
    page.click(MIC);
    page.app.devices.mics = vec![listed("m1", "Desk mic")];
    page.settle();
    page.click("Desk mic");
    assert_eq!(page.app.media.choice().mic.as_deref(), Some("m1"));
    assert!(!page.app.media.mic_on(), "choosing one does not open it");
    page.press(Modifiers::NONE, Key::Escape);

    page.click("Speaker, System default");
    page.app.devices.speakers = vec![listed("s1", "Headphones")];
    page.settle();
    page.click("Headphones");
    assert_eq!(page.app.media.choice().speaker.as_deref(), Some("s1"));
    page.press(Modifiers::NONE, Key::Escape);

    page.app.devices.cameras.clear();
    page.settle();
    page.click("Camera off, Default camera");
    page.app.devices.cameras = vec![listed("c1", "Webcam")];
    page.settle();
    page.click("Webcam");
    assert_eq!(page.app.media.choice().camera.as_deref(), Some("c1"));
    assert!(!page.app.media.camera_on());
}

#[test]
fn effects_are_in_the_open() {
    let mut page = tall();
    page.click("Light");
    assert_eq!(page.app.media.blur(), Blur::Light);
    page.click("Cool");
    assert_eq!(page.app.media.filter(), Filter::Cool);
    page.expect("Import LUT…");
    let (mirror, framing) = (page.app.media.mirror(), page.app.framing.enabled());
    page.click("Mirror my camera");
    page.click("Face framing");
    assert_eq!(page.app.media.mirror(), !mirror);
    assert_eq!(page.app.framing.enabled(), !framing);
}

/// Shows a camera picture, and finds where it is drawn.
fn picture(page: &mut Page) -> Rect {
    let image = egui::ColorImage::filled([640, 360], egui::Color32::GRAY);
    let camera = page.ctx.load_texture("camera", image, Default::default());
    let id = camera.id();
    page.app.preview = Some(camera);
    page.settle();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, page.size)),
        ..Default::default()
    };
    let (app, draw) = (&mut page.app, page.draw);
    let output = page.ctx.run_ui(input, |ui| draw(app, ui));
    let found = output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Rect(rect) if rect.fill_texture_id() == id => Some(rect.rect),
        _ => None,
    });
    page.settle();
    found.expect("the picture is drawn")
}

#[test]
fn nothing_stands_on_the_picture() {
    for size in [
        vec2(1920.0, 1040.0),
        vec2(1280.0, 800.0),
        vec2(880.0, 600.0),
        vec2(480.0, 900.0),
    ] {
        let mut page = drawn(|app, ui| {
            draw(app, ui, true, &devices(Device::On, Device::On), None);
        });
        page.size = size;
        page.settle();
        let picture = picture(&mut page);
        assert!((picture.aspect_ratio() - 16.0 / 9.0).abs() < 0.02);
        for node in &page.nodes {
            let (Some(name), Some(b)) = (super::name_of(node), node.bounds()) else {
                continue;
            };
            let at = Rect::from_min_max(
                egui::pos2(b.x0 as f32, b.y0 as f32),
                egui::pos2(b.x1 as f32, b.y1 as f32),
            );
            assert!(!picture.shrink(1.0).intersects(at), "{name} at {size:?}");
        }
        // Opening a device's list does not cover it either.
        page.click("Microphone, System default");
        let list = page.rect("Noise suppression");
        assert!(!picture.intersects(list), "{list:?} at {size:?}");
    }
}

#[test]
fn a_wide_window_puts_the_picture_beside_the_controls_and_a_narrow_one_above() {
    let mut page = drawn(|app, ui| {
        draw(app, ui, true, &devices(Device::On, Device::On), None);
    });
    page.size = vec2(1280.0, 800.0);
    page.settle();
    let wide = picture(&mut page);
    assert!(wide.width() > 1280.0 * 0.6, "{wide:?}");
    for name in ["Your name", "Microphone", "Camera", "Start call"] {
        assert!(page.rect(name).left() > wide.right(), "{name}");
    }
    assert!(page.rect("Light").top() > wide.bottom());

    page.size = vec2(560.0, 900.0);
    page.settle();
    let narrow = picture(&mut page);
    for name in ["Your name", "Microphone", "Start call"] {
        assert!(page.rect(name).top() > narrow.bottom(), "{name}");
    }
}

#[test]
fn a_low_window_scrolls_to_the_last_setting_and_keeps_the_main_button() {
    for size in [vec2(880.0, 600.0), vec2(1100.0, 440.0), vec2(480.0, 700.0)] {
        let mut page = pre_join(true);
        page.size = size;
        page.settle();
        let join = page.rect("Start call");
        let over = join.center_top() - vec2(0.0, 40.0);
        page.scroll_at(over);
        assert!(page.rect("Keep going if I leave").bottom() <= join.top());
        assert_eq!(page.rect("Start call"), join, "it does not move");
    }
}

#[test]
fn large_text_keeps_the_main_button_in_reach() {
    let mut page = pre_join(true);
    page.ctx.set_zoom_factor(1.5);
    page.settle();
    for name in ["Home", "Microphone", "Start call"] {
        page.centre(name);
    }
}

#[test]
fn joining_with_no_link_goes_home_and_says_so() {
    let mut page = pre_join(false);
    page.click("Join now");
    assert!(matches!(page.app.screen, Screen::Home));
    page.expect("Paste the invite link you were sent.");
}

#[test]
fn small_windows_keep_everything_in_reach() {
    for size in [vec2(1280.0, 800.0), vec2(1024.0, 640.0), vec2(480.0, 900.0)] {
        for show in [
            (|app, ui| draw(app, ui, true, &devices(Device::Off, Device::Off), None))
                as super::Draw,
            |app, ui| draw(app, ui, true, &devices(failed(), failed()), None),
        ] {
            let mut page = drawn(show);
            page.size = size;
            page.settle();
            // `centre` fails for anything off the page.
            for name in ["Home", "Microphone", "Start call"] {
                page.centre(name);
            }
            let join = page.rect("Start call");
            assert!(Rect::from_min_size(Default::default(), size).contains_rect(join));
        }
    }
}

#[test]
fn tab_goes_down_the_column_then_to_the_effects() {
    let mut page = pre_join(true);
    page.app.devices = crate::devices::DeviceLists::default();
    page.settle();
    let names = [
        "Home",
        "Your name",
        "Microphone",
        MIC,
        "Mic volume",
        "Speaker, System default",
        "Speaker volume",
        "Camera",
        "Camera off, Default camera",
        "Mirror my camera",
        "Face framing",
        "Data use, Auto",
        "Data use, Saver",
        "Data use, Audio",
        "Keep going if I leave",
        "Allow",
        "Not now",
        "Start call",
        "Off",
        "Light",
        "Strong",
        "Import LUT…",
        "No filter",
    ];
    let mut order = Vec::new();
    for _ in 0..names.len() {
        page.press(Modifiers::NONE, Key::Tab);
        let focused = page.ctx.memory(|m| m.focused()).expect("something");
        let at = page
            .ctx
            .read_response(focused)
            .expect("drawn")
            .rect
            .center();
        order.push(at);
    }
    for (at, name) in order.iter().zip(names) {
        assert!(at.distance(page.centre(name)) < 30.0, "{name}: {order:?}");
    }
}

#[test]
fn a_meeting_names_the_screen() {
    let folder = Folder::new("prejoin-meeting");
    let mut page = Page::desktop_in(&folder);
    let day = crate::calendar::today();
    let start = mailcraft_time::DateTime::at_midnight(day);
    let title = "Design review ".repeat(12);
    let draft = crate::calendar::Draft {
        title: title.trim().to_owned(),
        start,
        minutes: 30,
        people: Vec::new(),
        notes: String::new(),
        reminder: None,
    };
    let id = page.app.calendar.put(None, &draft, "Jo").expect("saved");
    page.app.calendar_view.pending_call = Some((id, day));
    page.app.screen = Screen::PreJoin { host: true };
    page.settle();
    page.expect("You host");
    page.expect_none("New call");
    page.hover(title.trim());
}

#[test]
fn hebrew_says_everything_from_the_right() {
    let mut page = drawn(|app, ui| {
        let blocked = (State::Blocked(Profile::Private), Some(Profile::Private));
        draw(app, ui, true, &devices(failed(), failed()), Some(&blocked));
    });
    set_current(Lang::He);
    missed::take();
    page.settle();
    let tr = crate::i18n::tr;
    assert!(page.centre(tr("Home")).x > page.size.x * 0.8);
    let name = page.centre(tr("Your name")).x;
    assert!(page.centre(tr("Background blur")).x > name, "the picture is first");
    assert!(page.centre(tr("Microphone")).x > name, "and so is the switch");
    let words = page.centre(tr("Your firewall may block guests"));
    let fix = page.centre(tr("Allow guests"));
    assert!(fix.x < words.x || fix.y > words.y, "after the words, or under");
    page.expect(tr("Keep going if I leave"));
    assert_eq!(missed::take(), Vec::<String>::new());
    set_current(Lang::En);
}

#[test]
fn a_demo_call_is_live_at_once() {
    let mut page = Page::desktop();
    page.app.demo = true;
    page.app.go_call(false);
    assert_eq!(page.view().call.status, CallStatus::Live);
    assert!(!page.view().call.is_host);
}

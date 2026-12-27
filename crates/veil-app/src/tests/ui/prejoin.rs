//! The desktop pre-join screen: the preview with its two buttons, the name, Options, the
//! firewall and the demo.

use eframe::egui::{Key, Modifiers, vec2};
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

/// A window tall enough to show a whole page of Options without scrolling it.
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
    page.expect("Demo: other people are simulated.");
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

    page.click("Options");
    page.expect("Speaker");
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Speaker");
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
    page.expect("Microphone off · Camera off");
    assert!(!page.is_on("Microphone") && !page.is_on("Camera"));
}

#[test]
fn devices_in_use_are_named_in_one_line() {
    let mut page = drawn(|app, ui| {
        draw(app, ui, false, &devices(Device::On, Device::On), None);
    });
    assert!(page.is_on("Microphone") && page.is_on("Camera"));
    page.expect("Default microphone · Default camera");
    page.expect("Starting camera…");
    page.app.devices.mics = vec![listed("m1", "Headset")];
    page.app.media.choose_mic(Some("m1".into()));
    page.app.devices.cameras = vec![listed("c1", "Webcam")];
    page.settle();
    page.expect("Headset · Webcam");
}

#[test]
fn devices_that_do_not_work_look_off_and_you_can_still_join() {
    let mut page = drawn(|app, ui| {
        draw(app, ui, true, &devices(failed(), failed()), None);
    });
    assert!(!page.is_on("Microphone") && !page.is_on("Camera"));
    page.expect("Veil can't use your camera or microphone");
    page.expect("No camera or microphone");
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
    page.expect("Default microphone · Camera unavailable");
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
    let mut page = pre_join(false);
    page.expect_none("Open a port on your router?");
    page.click("Options");
    page.expect("Speaker");
    page.expect_none("Keep going if I leave");
}

#[test]
fn options_keep_the_call_going_and_set_data_use() {
    let mut page = pre_join(true);
    page.expect_none("Keep going if I leave");
    page.click("Options");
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
fn effects_are_a_page_of_options() {
    let mut page = tall();
    page.click("Options");
    page.click("Effects, None");
    page.click("Light");
    assert_eq!(page.app.media.blur(), Blur::Light);
    page.click("Cool");
    assert_eq!(page.app.media.filter(), Filter::Cool);
    let (mirrored, framing) = (page.app.media.mirror(), page.app.framing.enabled());
    // The longest page scrolls.
    page.scroll_at(page.centre("Cool"));
    page.click("Mirror my camera");
    page.click("Face framing");
    assert_eq!(page.app.media.mirror(), !mirrored);
    assert_eq!(page.app.framing.enabled(), !framing);
    // A closed menu opens on its first page again.
    page.press(Modifiers::NONE, Key::Escape);
    page.click("Options");
    page.expect("Data use, Auto");
    page.expect("Effects, Cool");
}

#[test]
fn each_device_has_a_page_of_options() {
    let mut page = tall();
    page.click("Options");
    // The button on the preview has the same name, so take the row. Opening a page reads the
    // real devices, so these replace them.
    page.click_last("Microphone");
    page.app.devices.mics = vec![listed("m1", "Desk mic")];
    page.settle();
    page.click("Desk mic");
    assert_eq!(page.app.media.choice().mic.as_deref(), Some("m1"));
    let echo = page.app.media.cancel_echo();
    page.click("Cancel echo");
    assert_eq!(page.app.media.cancel_echo(), !echo);
    assert!(!page.app.media.mic_on(), "choosing one does not open it");
    page.click("Back, Microphone");
    page.expect("Microphone, Desk mic");

    page.click("Speaker");
    page.app.devices.speakers = vec![listed("s1", "Headphones")];
    page.settle();
    page.click("Headphones");
    assert_eq!(page.app.media.choice().speaker.as_deref(), Some("s1"));
    page.click("Remove noise from others");
    page.click("Back, Speaker");

    page.click_last("Camera");
    page.app.devices.cameras = vec![listed("c1", "Webcam")];
    page.settle();
    page.click("Webcam");
    assert_eq!(page.app.media.choice().camera.as_deref(), Some("c1"));
    assert!(!page.app.media.camera_on());
}

#[test]
fn the_keyboard_goes_into_a_page_of_options_and_back() {
    let mut page = pre_join(true);
    page.click("Options");
    let focused = |page: &Page, name: &str| {
        let id = page.ctx.memory(|m| m.focused()).expect("a focus");
        let at = page.ctx.read_response(id).expect("drawn").rect.center();
        assert!((at.y - page.centre(name).y).abs() < 4.0, "{name}");
    };
    for _ in 0..20 {
        page.press(Modifiers::NONE, Key::Tab);
        let id = page.ctx.memory(|m| m.focused());
        let at = id.and_then(|id| page.ctx.read_response(id));
        if at.is_some_and(|r| r.rect.center().distance(page.centre("Effects, None")) < 1.0) {
            break;
        }
    }
    page.press(Modifiers::NONE, Key::Enter);
    focused(&page, "Back, Effects");
    page.press(Modifiers::NONE, Key::Enter);
    focused(&page, "Effects, None");
}

#[test]
fn large_text_keeps_the_main_button_in_reach() {
    let mut page = pre_join(true);
    page.ctx.set_zoom_factor(1.5);
    page.settle();
    for name in ["Home", "Microphone", "Start call", "Options"] {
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
            for name in ["Home", "Microphone", "Camera", "Start call", "Options"] {
                page.centre(name);
            }
            assert!(page.centre("Camera").y + 23.0 < page.centre("Your name").y);
        }
    }
}

#[test]
fn tab_goes_through_the_page_in_reading_order() {
    let mut page = pre_join(true);
    let mut order = Vec::new();
    for _ in 0..8 {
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
    let names = [
        "Home",
        "Microphone",
        "Camera",
        "Your name",
        "Allow",
        "Not now",
        "Start call",
        "Options",
    ];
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
    assert!(page.centre(tr("Microphone")).x > page.centre(tr("Camera")).x);
    let words = page.centre(tr("Your firewall may block guests"));
    assert!(page.centre(tr("Allow guests")).x < words.x);
    page.click(tr("Options"));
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

//! What the call bar opens: the Audio and Video panels and More, and the menu on a person. How they fit the
//! window, the keyboard and Hebrew is in `call_menus/reach.rs`.
//! The microphone and camera stay off throughout.

mod reach;

use std::sync::atomic::Ordering;

use eframe::egui::{Key, Modifiers, PointerButton, Ui, vec2};

use super::{Page, live};
use crate::app::{Screen, VeilApp};
use crate::data_use::DataUse;
use crate::devices::{Device, DeviceLists};
use crate::model::Action;
use crate::screens::bar_menus;
use crate::screens::call::View;

fn device(id: &str, name: &str) -> Device {
    Device {
        id: id.into(),
        name: name.into(),
    }
}

fn in_call(is_host: bool) -> Page {
    let mut page = Page::desktop();
    page.show_call(live(is_host, &["Ana Silva", "Bo"]));
    page
}

/// Right-clicks `name`'s row in the open People panel, beside the name: the name itself is
/// selectable text, which takes the click.
fn person_menu(page: &mut Page, name: &str) {
    let at = page.centre(name) + vec2(70.0, 0.0);
    page.click_at(at, PointerButton::Secondary);
}

#[test]
fn a_microphone_and_speaker_are_picked_from_the_audio_panel() {
    let mut page = in_call(false);
    page.click("Audio settings");
    // Opening reads the real devices, so these replace them.
    page.app.devices.mics = vec![device("m1", "Desk mic")];
    page.app.devices.speakers = vec![device("s1", "Headphones")];
    page.settle();
    page.click("Desk mic");
    page.click("Headphones");
    let choice = page.app.media.choice();
    assert_eq!(choice.mic.as_deref(), Some("m1"));
    assert_eq!(choice.speaker.as_deref(), Some("s1"));
    assert!(page.is_on("Desk mic") && page.is_on("Headphones"));
    assert!(!page.app.media.mic_on(), "choosing one does not open it");
}

#[test]
fn an_unplugged_microphone_shows_the_default_as_chosen() {
    let mut page = in_call(false);
    page.app.media.choose_mic(Some("gone".into()));
    page.click("Audio settings");
    page.app.devices.mics = vec![device("m1", "Desk mic")];
    page.settle();
    assert!(page.is_on("System default"));
    assert!(!page.is_on("Desk mic"));
}

#[test]
fn the_sound_switches_change_the_sound_settings() {
    let mut page = in_call(false);
    page.click("Audio settings");
    page.app.devices = DeviceLists::default();
    page.settle();
    let read = |page: &Page| {
        let media = &page.app.media;
        let clean = media.playback().clean_others.load(Ordering::Relaxed);
        [
            media.auto_gain(),
            media.noise_suppression(),
            media.cancel_echo(),
            clean,
        ]
    };
    let before = read(&page);
    let names = [
        "Auto volume",
        "Noise suppression",
        "Cancel echo",
        "Remove others' noise",
    ];
    for (i, name) in names.into_iter().enumerate() {
        assert_eq!(page.is_on(name), before[i], "{name}");
        page.click(name);
        assert_eq!(read(&page)[i], !before[i], "{name}");
        assert_eq!(page.is_on(name), !before[i], "{name}");
    }
}

#[test]
fn a_volume_slider_follows_a_click_and_the_arrow_keys() {
    let mut page = in_call(false);
    page.click("Audio settings");
    let start = page.centre("Mic volume");
    page.click_at(start - vec2(30.0, 0.0), PointerButton::Primary);
    let clicked = page.app.media.mic_volume();
    assert!(clicked < crate::volume::MIC_MAX / 2.0);
    // Clicking does not focus a slider; Tab does.
    page.click_at(start, PointerButton::Primary);
    let middle = page.app.media.mic_volume();
    assert!(middle > clicked);
}

#[test]
fn a_camera_is_remembered_while_it_is_off() {
    let mut page = in_call(false);
    page.click("Video settings");
    page.app.devices.cameras = vec![device("c1", "Webcam")];
    page.settle();
    page.click("Webcam");
    assert_eq!(page.app.media.choice().camera.as_deref(), Some("c1"));
    page.click("Default camera");
    assert_eq!(page.app.media.choice().camera, None);
    assert!(!page.app.media.camera_on());
}

#[test]
fn audio_only_is_saved_and_turns_the_camera_choice_off() {
    let mut page = in_call(false);
    page.click("More");
    page.click("Data use, Audio");
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    assert_eq!(page.app.connection.saved.data_use, DataUse::AudioOnly);
    assert!(page.is_on("Data use, Audio"));
}

#[test]
fn auto_says_when_it_is_saving_data() {
    let mut page = in_call(false);
    page.app.data_use.set_auto_saving(true);
    for button in ["More", "Video settings"] {
        page.click(button);
        page.expect("Auto: saving data");
        page.press(Modifiers::NONE, Key::Escape);
        page.expect_none("Auto: saving data");
    }
}

#[test]
fn escape_closes_a_menu_without_leaving() {
    let mut page = in_call(false);
    page.click("More");
    page.expect("Data use, Saver");
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none("Data use, Saver");
    assert_eq!(page.view().call.participants.len(), 3);
}

#[test]
fn a_data_use_option_explains_itself_under_the_pointer() {
    let mut page = in_call(false);
    page.click("More");
    page.hover("Data use, Saver");
    page.expect("For mobile data");
}

#[test]
fn the_video_panel_has_data_use_and_mirror_too() {
    let mut page = in_call(false);
    let mirror = page.app.media.mirror();
    page.click("Video settings");
    page.click("Data use, Saver");
    page.click("Mirror my camera");
    assert_eq!(page.app.data_use.get(), DataUse::Saver);
    assert_eq!(page.app.media.mirror(), !mirror);
}

#[test]
fn more_opens_the_connection_report_and_closes() {
    let mut page = in_call(false);
    page.click("More");
    page.click("Connection report");
    assert!(page.app.diagnostics.open);
    page.expect_none("Data use, Auto");
}

/// More as the call's bar will show it (#178), with the layout in it.
fn draw_more(app: &mut VeilApp, ui: &mut Ui) {
    if let Screen::Call(mut view) = std::mem::replace(&mut app.screen, Screen::Home) {
        bar_menus::more_in_call(&mut view, app, ui);
        app.screen = Screen::Call(view);
    }
}

#[test]
fn more_in_a_call_changes_the_layout() {
    let mut page = in_call(false);
    page.draw = draw_more;
    page.settle();
    page.click("More");
    assert!(page.is_on("Layout, Group"));
    page.click("Layout, Focus");
    assert!(page.view().view == View::Focus);
    assert!(page.is_on("Layout, Focus"));
}

#[test]
fn a_menu_never_passes_to_the_person_who_takes_the_place() {
    let mut page = in_call(true);
    page.click("People");
    person_menu(&mut page, "Ana Silva");
    page.expect("Remove from call");
    page.view()
        .call
        .participants
        .retain(|person| person.id != 1);
    page.settle();
    page.expect_none("Remove from call");
}

#[test]
fn a_second_right_click_moves_the_menu() {
    let mut page = in_call(true);
    page.click("People");
    person_menu(&mut page, "Ana Silva");
    let first = page.centre("Remove from call");
    let at = page.centre("Ana Silva") + vec2(50.0, -8.0);
    page.click_at(at, PointerButton::Secondary);
    assert_ne!(page.centre("Remove from call"), first);
}

#[test]
fn mute_for_me_stays_on_this_device() {
    let mut page = in_call(false);
    page.click("People");
    person_menu(&mut page, "Bo");
    page.click("Mute for me");
    assert!(page.app.media.playback().voice_level(2).muted);
    assert!(!page.app.media.playback().voice_level(1).muted);
    assert!(page.asked().is_empty(), "nobody is told");
    page.expect_none("Moderator");
    page.expect_none("Remove from call");
}

#[test]
fn a_host_names_moderators_mutes_and_removes_from_the_menu() {
    let mut page = in_call(true);
    page.click("People");
    person_menu(&mut page, "Bo");
    page.click("Moderator");
    assert_eq!(page.asked(), [Action::Moderator(2, true)]);
    page.click("Mute for everyone");
    assert_eq!(page.asked(), [Action::Mute(2)]);
    page.expect_none("Mute for everyone");
    person_menu(&mut page, "Bo");
    page.click("Remove from call");
    assert_eq!(page.asked(), [Action::Remove(2)]);
    page.expect("Removed. A new key epoch started");
}

#[test]
fn nobody_gets_moderation_controls_on_the_host() {
    let mut page = in_call(false);
    page.view().call.you_moderate = true;
    page.click("People");
    person_menu(&mut page, "Ana Silva");
    page.expect("Mute for me");
    page.expect_none("Remove from call");
}

#[test]
fn your_own_row_has_no_menu() {
    let mut page = in_call(true);
    page.click("People");
    person_menu(&mut page, "Jo (You)");
    page.expect_none("Mute for me");
}

//! The call bar's menus: sound, camera, effects and data use, and the menu on a person.
//! The microphone and camera stay off throughout.

use std::sync::atomic::Ordering;

use eframe::egui::{Key, Modifiers, PointerButton, vec2};
use veil_media::{Blur, Filter};

use super::{Page, live};
use crate::data_use::DataUse;
use crate::devices::Device;
use crate::model::Action;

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
fn a_microphone_and_speaker_are_picked_from_the_audio_menu() {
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
        "Remove noise from others",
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
    page.click_at(start, PointerButton::Primary);
    let middle = page.app.media.mic_volume();
    assert!(middle > clicked);
    // Clicking does not focus a slider; Tab does.
    page.tab_to("Mic volume");
    page.press(Modifiers::NONE, Key::ArrowLeft);
    let lower = page.app.media.mic_volume();
    assert!(lower < middle);
    page.press(Modifiers::NONE, Key::ArrowRight);
    assert!(page.app.media.mic_volume() > lower);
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
fn effects_set_blur_filter_mirror_and_framing() {
    let mut page = in_call(false);
    page.click("Effects");
    page.click("Strong");
    assert_eq!(page.app.media.blur(), Blur::Strong);
    page.click("Warm");
    assert_eq!(page.app.media.filter(), Filter::Warm);
    assert!(page.is_on("Warm") && !page.is_on("No filter"));
    let (mirror, framing) = (page.app.media.mirror(), page.app.framing.enabled());
    page.click("Mirror my camera");
    page.click("Face framing");
    assert_eq!(page.app.media.mirror(), !mirror);
    assert_eq!(page.app.framing.enabled(), !framing);
}

#[test]
fn blur_strength_shows_only_while_blur_is_on() {
    let mut page = in_call(false);
    page.click("Effects");
    let sliders = |page: &Page| page.painted.iter().filter(|t| *t == "Strength").count();
    assert_eq!(sliders(&page), 1, "the filter's");
    page.click("Light");
    assert_eq!(sliders(&page), 2);
    page.click("Off");
    assert_eq!(sliders(&page), 1);
}

#[test]
fn audio_only_is_saved_and_turns_the_camera_off() {
    let mut page = in_call(false);
    page.app.want_camera = true;
    page.app.media.pretend_camera();
    page.settle();
    assert!(page.view().call.participants[0].camera);
    page.click("Data use");
    page.click(DataUse::AudioOnly.label());
    assert_eq!(page.app.data_use.get(), DataUse::AudioOnly);
    assert_eq!(page.app.connection.saved.data_use, DataUse::AudioOnly);
    assert!(page.is_on(DataUse::AudioOnly.label()));
    assert!(!page.app.media.camera_on() && !page.app.want_camera);
    assert!(!page.view().call.participants[0].camera, "your tile shows it off");
}

#[test]
fn auto_says_when_it_is_saving_data() {
    let mut page = in_call(false);
    page.app.data_use.set_auto_saving(true);
    page.click("Data use");
    page.expect("Auto: saving data");
}

#[test]
fn escape_closes_a_menu_without_leaving() {
    let mut page = in_call(false);
    page.click("Data use");
    page.expect(DataUse::Saver.label());
    page.press(Modifiers::NONE, Key::Escape);
    page.expect_none(DataUse::Saver.label());
    assert_eq!(page.view().call.participants.len(), 3);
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
    page.expect_none("Moderator actions");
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
    page.expect_none("Moderator actions");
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

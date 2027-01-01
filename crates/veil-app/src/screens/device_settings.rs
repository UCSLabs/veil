//! What can be set about your microphone, speaker and camera: which one, how loud, and how it
//! is cleaned up. The call shows them in side panels ([`audio_panel`], [`video_panel`]), so the
//! picture stays clear. Pre-join has a row for each device, whose menu uses the same pieces
//! (`prejoin/devices.rs`).
//!
//! Invariants:
//! - Picking a device while it is off only remembers it; nothing opens (`media.rs`).
//! - Nothing here opens a pop-up, so each piece can stand in a menu or a panel.

use std::sync::atomic::Ordering;

use eframe::egui::Ui;

use crate::app::VeilApp;
use crate::devices::Device;
use crate::icons::Icon;
use crate::parts::notice;
use crate::parts::row::{Row, inset_group};
use crate::parts::text;
use crate::screens::bar_menus::{data_use, mirror, padded, volume};
use crate::theme::{S1, S2};
use crate::volume::{MIC_MAX, SPEAKER_MAX};
use crate::widgets::level_meter;

const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";

const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";

const AUTO_GAIN_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";

const CLEAN_OTHERS_HINT: &str = "Removes background sound from everyone else, on this computer. \
     Uses a little more processor for each person in the call.";

const MIC_HINT: &str =
    "Microphone volume, on top of Auto volume. Above 100% boosts a quiet microphone.";

const SPEAKER_HINT: &str = "How loud the call plays. Your system volume still applies.";

/// The call's Audio panel.
pub fn audio_panel(app: &mut VeilApp, ui: &mut Ui) {
    text::section(ui, "Microphone");
    inset_group(ui, |ui| microphones(app, ui));
    problem(ui, app.media.mic_error());
    mic_volume(app, ui, Some(Icon::Mic));
    ui.add_space(S2);

    text::section(ui, "Speaker");
    inset_group(ui, |ui| speakers(app, ui));
    speaker_volume(app, ui, Some(Icon::Volume));
    ui.add_space(S2);

    inset_group(ui, |ui| {
        mic_switches(app, ui);
        speaker_switches(app, ui);
    });
}

/// The call's Video panel.
pub fn video_panel(app: &mut VeilApp, ui: &mut Ui) {
    text::section(ui, "Camera");
    inset_group(ui, |ui| cameras(app, ui));
    problem(ui, app.media.camera_error());
    ui.add_space(S2);

    text::section(ui, "Data use");
    data_use(app, ui);
    ui.add_space(S2);

    inset_group(ui, |ui| mirror(app, ui));
}

/// The microphones, with the one in use ticked.
pub fn microphones(app: &mut VeilApp, ui: &mut Ui) {
    let chosen = app.media.choice().mic.clone();
    if let Some(id) = list(ui, &app.devices.mics, chosen.as_deref(), "System default") {
        app.media.choose_mic(id);
    }
}

pub fn speakers(app: &mut VeilApp, ui: &mut Ui) {
    let chosen = app.media.choice().speaker.clone();
    if let Some(id) = list(
        ui,
        &app.devices.speakers,
        chosen.as_deref(),
        "System default",
    ) {
        app.media.choose_speaker(id);
    }
}

pub fn cameras(app: &mut VeilApp, ui: &mut Ui) {
    let chosen = app.media.choice().camera.clone();
    if let Some(id) = list(
        ui,
        &app.devices.cameras,
        chosen.as_deref(),
        "Default camera",
    ) {
        app.media.choose_camera(id);
    }
}

/// How loud others hear you, and while the microphone is on, what it hears now.
pub fn mic_volume(app: &mut VeilApp, ui: &mut Ui, icon: Option<Icon>) {
    let mut mic = app.media.mic_volume();
    if volume(ui, icon, "Mic volume", &mut mic, MIC_MAX, MIC_HINT) {
        app.media.set_mic_volume(mic);
    }
    if app.media.mic_on() {
        padded(ui, S1, |ui| {
            level_meter(ui, app.level, ui.available_width())
        });
    }
}

pub fn speaker_volume(app: &mut VeilApp, ui: &mut Ui, icon: Option<Icon>) {
    let mut gain = app.media.speaker_volume();
    if volume(
        ui,
        icon,
        "Speaker volume",
        &mut gain,
        SPEAKER_MAX,
        SPEAKER_HINT,
    ) {
        app.media.set_speaker_volume(gain);
    }
}

/// How your microphone is cleaned up.
pub fn mic_switches(app: &mut VeilApp, ui: &mut Ui) {
    let mut noise = app.media.noise_suppression();
    let row = Row::new("Noise suppression").hint(NOISE_HINT);
    if row.switch(ui, &mut noise).changed() {
        app.media.set_noise_suppression(noise);
    }
    let mut echo = app.media.cancel_echo();
    let row = Row::new("Cancel echo").hint(ECHO_HINT);
    if row.switch(ui, &mut echo).changed() {
        app.media.set_cancel_echo(echo);
    }
    let mut auto = app.media.auto_gain();
    let row = Row::new("Auto volume").hint(AUTO_GAIN_HINT);
    if row.switch(ui, &mut auto).changed() {
        app.media.set_auto_gain(auto);
    }
}

/// How the sound of others is cleaned up.
pub fn speaker_switches(app: &mut VeilApp, ui: &mut Ui) {
    let playback = app.media.playback();
    let mut clean = playback.clean_others.load(Ordering::Relaxed);
    let row = Row::new("Remove others' noise").hint(CLEAN_OTHERS_HINT);
    if row.switch(ui, &mut clean).changed() {
        playback.clean_others.store(clean, Ordering::Relaxed);
    }
}

/// Why a device did not open, under its list.
pub fn problem(ui: &mut Ui, error: Option<String>) {
    if let Some(error) = error {
        padded(ui, S1, |ui| notice::error(ui, &error));
    }
}

/// A list of devices with `default` first. Returns the new choice when one was picked
/// (`Some(None)` for the default).
fn list(
    ui: &mut Ui,
    devices: &[Device],
    chosen: Option<&str>,
    default: &str,
) -> Option<Option<String>> {
    // A choice that was unplugged shows the default as ticked.
    let known = chosen.filter(|id| devices.iter().any(|device| device.id == *id));
    let mut picked = None;
    if Row::new(default).tick(ui, known.is_none()).clicked() && chosen.is_some() {
        picked = Some(None);
    }
    for device in devices {
        let this = known == Some(device.id.as_str());
        if Row::new(&device.name).tick(ui, this).clicked() && !this {
            picked = Some(Some(device.id.clone()));
        }
    }
    picked
}

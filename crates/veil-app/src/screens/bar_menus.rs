//! The call bar's menus: Audio and Video (each opened by the arrow beside its button) and
//! Data use. The buttons themselves are in `controls.rs`, the menus' pieces in `call_menus.rs`
//! and Effects in `effects.rs`.
//!
//! Invariants:
//! - Picking a device while it is off only remembers it; nothing opens (`media.rs`).
//! - The device lists are read again each time a menu button is clicked, so a headset
//!   plugged in during the call shows up.
//! - A menu never opens a pop-up of its own (see `call_menus`).

use eframe::egui::{self, CornerRadius, Sense, Stroke, pos2, vec2};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::screens::call_menus;
use crate::theme::{self, RAISED, RAISED_HOVER};
use crate::volume::{MIC_MAX, SPEAKER_MAX};
use crate::widgets::{ControlState, chevron, control, device_error, level_meter};

/// Width of the arrow beside Mute and Stop video. It joins its button with no gap.
pub const MENU_W: f32 = 22.0;
const MENU_INNER: f32 = 280.0;

/// Tooltips for the switches in the audio menu.
/// Tooltips for the switches in the audio menu.
const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";

const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";

const AUTO_GAIN_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";

const CLEAN_OTHERS_HINT: &str = "Removes background sound from everyone else, on this computer. \
     Uses a little more processor for each person in the call.";

/// The Auto row while Auto is saving data because the connection is slow.
const AUTO_SAVING: &str = "Auto: saving data";

const AUTO_SAVING_HINT: &str = "Your connection is slow, so Veil sends and asks for a smaller \
     picture, as Data saver does. It goes back to the best picture by itself when the \
     connection has been steady for a while.";

/// The arrow beside Mute, and the Audio menu it opens.
pub fn audio(app: &mut VeilApp, ui: &mut egui::Ui) {
    let audio = menu_button(
        ui,
        crate::i18n::tr("Audio settings"),
        crate::i18n::tr("Microphone, speaker and volume"),
    );
    reload_on_open(app, &audio);
    menu(&audio, |ui| audio_menu(app, ui));
}

/// The arrow beside Stop video, and the Video menu it opens.
pub fn video(app: &mut VeilApp, ui: &mut egui::Ui) {
    let video = menu_button(
        ui,
        crate::i18n::tr("Video settings"),
        crate::i18n::tr("Choose a camera"),
    );
    reload_on_open(app, &video);
    menu(&video, |ui| video_menu(app, ui));
}

/// The bar's last menu button: Data use today.
pub fn more(app: &mut VeilApp, ui: &mut egui::Ui) {
    let data = control(
        ui,
        Icon::Signal,
        crate::i18n::tr("Data use"),
        crate::i18n::tr("How much picture and sound Veil sends and asks for"),
        ControlState::default(),
    );
    menu(&data, |ui| data_menu(app, ui));
}

/// A pop-up above the bar, opened and closed by `button`. Its contents must not open a
/// pop-up of their own (see `call_menus`).
pub(super) fn menu(button: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::from_toggle_button_response(button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP)
        .gap(8.0)
        .frame(call_menus::frame())
        .show(|ui| {
            ui.set_width(MENU_INNER);
            ui.spacing_mut().item_spacing.y = 2.0;
            add(ui);
        });
}

/// Reads the device lists again when a menu button is clicked.
/// shortcut: listing runs on the interface thread (as the pre-join screen does when it
/// opens) and can take a moment; move it to a worker if a slow driver makes clicks stutter.
fn reload_on_open(app: &mut VeilApp, button: &egui::Response) {
    if button.clicked() {
        app.devices = crate::devices::DeviceLists::load();
    }
}

fn audio_menu(app: &mut VeilApp, ui: &mut egui::Ui) {
    let choice = app.media.choice().clone();
    call_menus::section(ui, Icon::Mic, crate::i18n::tr("Microphone"));
    let mics = &app.devices.mics;
    if let Some(id) = call_menus::device_list(
        ui,
        "mics",
        mics,
        choice.mic.as_deref(),
        crate::i18n::tr("System default"),
    ) {
        app.media.choose_mic(id);
    }
    device_error(ui, app.media.mic_error());
    let mut mic = app.media.mic_volume();
    let hint = crate::i18n::tr(
        "Microphone volume, on top of Auto volume. Above 100% boosts a quiet microphone.",
    );
    if call_menus::volume(ui, crate::i18n::tr("Mic volume"), &mut mic, MIC_MAX, hint) {
        app.media.set_mic_volume(mic);
    }
    if app.media.mic_on() {
        ui.add_space(2.0);
        level_meter(ui, app.level, ui.available_width());
    }
    ui.add_space(4.0);
    let auto = app.media.auto_gain();
    let button = call_menus::toggle_button(ui, Icon::Volume, crate::i18n::tr("Auto volume"), auto);
    if crate::i18n::hover_text(button, crate::i18n::tr(AUTO_GAIN_HINT)).clicked() {
        app.media.set_auto_gain(!auto);
    }
    ui.add_space(4.0);
    let suppress = app.media.noise_suppression();
    let button = call_menus::toggle_button(
        ui,
        Icon::Mic,
        crate::i18n::tr("Noise suppression"),
        suppress,
    );
    if crate::i18n::hover_text(button, crate::i18n::tr(NOISE_HINT)).clicked() {
        app.media.set_noise_suppression(!suppress);
    }
    ui.add_space(4.0);
    let echo = app.media.cancel_echo();
    let button = call_menus::toggle_button(ui, Icon::Mic, crate::i18n::tr("Cancel echo"), echo);
    if crate::i18n::hover_text(button, crate::i18n::tr(ECHO_HINT)).clicked() {
        app.media.set_cancel_echo(!echo);
    }
    call_menus::divider(ui);
    call_menus::section(ui, Icon::Volume, crate::i18n::tr("Speaker"));
    let speakers = &app.devices.speakers;
    if let Some(id) = call_menus::device_list(
        ui,
        "speakers",
        speakers,
        choice.speaker.as_deref(),
        crate::i18n::tr("System default"),
    ) {
        app.media.choose_speaker(id);
    }
    let mut speaker = app.media.speaker_volume();
    let hint = crate::i18n::tr("How loud the call plays. Your system volume still applies.");
    if call_menus::volume(
        ui,
        crate::i18n::tr("Speaker volume"),
        &mut speaker,
        SPEAKER_MAX,
        hint,
    ) {
        app.media.set_speaker_volume(speaker);
    }
    ui.add_space(4.0);
    let playback = app.media.playback();
    let clean = playback
        .clean_others
        .load(std::sync::atomic::Ordering::Relaxed);
    let button = call_menus::toggle_button(
        ui,
        Icon::Volume,
        crate::i18n::tr("Remove noise from others"),
        clean,
    );
    if crate::i18n::hover_text(button, crate::i18n::tr(CLEAN_OTHERS_HINT)).clicked() {
        playback
            .clean_others
            .store(!clean, std::sync::atomic::Ordering::Relaxed);
    }
}

fn video_menu(app: &mut VeilApp, ui: &mut egui::Ui) {
    let chosen = app.media.choice().camera.clone();
    call_menus::section(ui, Icon::Video, crate::i18n::tr("Camera"));
    let cameras = &app.devices.cameras;
    if let Some(id) = call_menus::device_list(
        ui,
        "cameras",
        cameras,
        chosen.as_deref(),
        crate::i18n::tr("Default camera"),
    ) {
        app.media.choose_camera(id);
    }
    device_error(ui, app.media.camera_error());
}

fn data_menu(app: &mut VeilApp, ui: &mut egui::Ui) {
    call_menus::section(ui, Icon::Signal, crate::i18n::tr("Data use"));
    let current = app.data_use.get();
    let saving = app.data_use.auto_saving();
    for choice in crate::data_use::DataUse::ALL {
        let (label, help) = match choice {
            crate::data_use::DataUse::Auto if saving => (
                crate::i18n::tr(AUTO_SAVING),
                crate::i18n::tr(AUTO_SAVING_HINT),
            ),
            _ => (
                crate::i18n::tr(choice.label()),
                crate::i18n::tr(choice.help()),
            ),
        };
        let row = call_menus::choice(ui, label, choice == current);
        if crate::i18n::hover_text(row, help).clicked() && choice != current {
            app.set_data_use(choice);
        }
    }
}

/// The arrow beside a control that opens its device menu: the trailing half of a split
/// button, joined to the control just drawn (`ControlState::split` leaves no gap after it).
fn menu_button(ui: &mut egui::Ui, label: &str, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(MENU_W, 58.0), Sense::click());
    let response = crate::i18n::hover_text(response, hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.hovered() {
            RAISED_HOVER
        } else {
            RAISED
        };
        let (corners, divider_x) = menu_button_geometry(rect);
        painter.rect_filled(rect, corners, fill);
        painter.line_segment(
            [
                pos2(divider_x, rect.top() + 14.0),
                pos2(divider_x, rect.bottom() - 14.0),
            ],
            Stroke::new(1.0, theme::LINE),
        );
        if response.has_focus() {
            let stroke = Stroke::new(2.0, theme::LINK);
            painter.rect_stroke(rect, corners, stroke, egui::StrokeKind::Inside);
        }
        // An upward chevron, centred on the divider: the menu opens above the bar.
        chevron(painter, rect.center(), true, theme::MUTED);
    }
    response
}

pub(crate) fn menu_button_geometry(rect: egui::Rect) -> (CornerRadius, f32) {
    if crate::i18n::is_rtl() {
        (
            CornerRadius {
                nw: theme::RADIUS,
                sw: theme::RADIUS,
                ne: 0,
                se: 0,
            },
            rect.right(),
        )
    } else {
        (
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: theme::RADIUS,
                se: theme::RADIUS,
            },
            rect.left(),
        )
    }
}

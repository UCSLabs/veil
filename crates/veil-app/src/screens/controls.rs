//! The call bar's own controls: microphone and camera (each with a device menu), Effects,
//! Data use, Share (`share.rs`) and Raise. The panel buttons and Leave stay in `call.rs`.
//!
//! Purpose: during a call you can pick another microphone, speaker or camera and set the
//! microphone and speaker volume without leaving, from the small arrow beside Mute and beside
//! Stop video, as in Zoom or Teams. The menus are tick lists built from
//! `call_menus` (drop-downs cannot open inside a pop-up), and the choice goes through
//! `LocalMedia`, so the call follows. The pre-join dock uses the same buttons (`media`):
//! a new microphone or camera reopens its capture thread (the engine's taps stay), and a new
//! speaker or speaker volume reaches the playback thread through `volume::Playback`.
//!
//! Invariants:
//! - Muting closes the microphone and stopping video closes the camera (`media.rs`); picking
//!   a device while it is off only remembers it, nothing opens.
//! - The device lists are read again each time a menu button is clicked, so a headset
//!   plugged in during the call shows up.

use eframe::egui::{self, CornerRadius, Sense, Stroke, pos2, vec2};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::screens::call::CallView;
use crate::screens::call_menus;
use crate::screens::share::SharePicker;
use crate::shortcuts;
use crate::theme::{self, RAISED, RAISED_HOVER};
use crate::volume::{MIC_MAX, SPEAKER_MAX};
use crate::widgets::{ControlState, chevron, control, device_error, level_meter};

/// Width of the arrow beside Mute and Stop video. It joins its button with no gap.
pub const MENU_W: f32 = 22.0;
/// The width of [`media`] with 6 between buttons: four buttons and two arrows, the arrows
/// joined to their buttons with no gap.
pub const MEDIA_W: f32 = 4.0 * 68.0 + 2.0 * MENU_W + 3.0 * 6.0;
/// The bar's buttons drawn here: Mute, Stop video, Effects, Data use, Share, Raise.
pub const CONTROLS: usize = 6;
/// The arrows drawn here.
pub const MENUS: usize = 2;
const MENU_INNER: f32 = 280.0;
/// Tooltips for the switches in the audio menu.
const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";
const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";
const AUTO_GAIN_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";
const CLEAN_OTHERS_HINT: &str = "Removes background sound from everyone else, on this computer. \
     Uses a little more processor for each person in the call.";
/// Shown wherever mirroring can be turned on or off.
pub const MIRROR_HINT: &str =
    "Flips your camera left to right, for you and everyone in the call. Your choice is remembered.";
/// Shown wherever face framing can be turned on or off.
pub const FRAMING_HINT: &str = "Keeps faces in view when a tile crops a picture to fill it.      Faces are found on this device and nothing is sent. Off keeps every crop centred.";
/// The Auto row while Auto is saving data because the connection is slow.
const AUTO_SAVING: &str = "Auto: saving data";
const AUTO_SAVING_HINT: &str = "Your connection is slow, so Veil sends and asks for a smaller \
     picture, as Data saver does. It goes back to the best picture by itself when the \
     connection has been steady for a while.";

pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    media(app, ui);
    let sharing = app.share.is_sharing();
    let state = ControlState {
        selected: sharing,
        ..Default::default()
    };
    let (label, hint) = if sharing {
        (
            crate::i18n::tr("Stop share"),
            crate::i18n::tr("Stop sharing your screen"),
        )
    } else {
        (
            crate::i18n::tr("Share"),
            crate::i18n::tr("Share a screen, a window or part of one"),
        )
    };
    if control(ui, Icon::Share, label, hint, state).clicked() {
        if sharing {
            app.share.stop();
        } else {
            view.picker = Some(SharePicker::open(app));
        }
    }
    let raised = view.call.you().is_some_and(|p| p.hand_raised);
    let state = ControlState {
        selected: raised,
        ..Default::default()
    };
    let label = if raised {
        crate::i18n::tr("Lower")
    } else {
        crate::i18n::tr("Raise")
    };
    if control(
        ui,
        Icon::Hand,
        label,
        crate::i18n::tr("Raise or lower your hand"),
        state,
    )
    .clicked()
    {
        view.call.raise_hand(!raised);
    }
}

/// Mute and Stop video, each with its device menu, then Effects and Data use. Shared by the call bar and
/// the pre-join dock, so both look and work the same.
pub fn media(app: &mut VeilApp, ui: &mut egui::Ui) {
    let mic_on = app.media.mic_on();
    let state = ControlState {
        off: !mic_on,
        split: true,
        ..Default::default()
    };
    let label = if mic_on {
        crate::i18n::tr("Mute")
    } else {
        crate::i18n::tr("Unmute")
    };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Microphone"), &shortcuts::MUTE);
    if control(ui, Icon::Mic, label, &tip, state).clicked() {
        toggle_mic(app);
    }
    let audio = menu_button(
        ui,
        crate::i18n::tr("Audio settings"),
        crate::i18n::tr("Microphone, speaker and volume"),
    );
    reload_on_open(app, &audio);
    menu(&audio, |ui| audio_menu(app, ui));

    let cam_on = app.media.camera_on();
    let state = ControlState {
        off: !cam_on,
        split: true,
        ..Default::default()
    };
    let label = if cam_on {
        crate::i18n::tr("Stop video")
    } else {
        crate::i18n::tr("Start video")
    };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Camera"), &shortcuts::VIDEO);
    if control(ui, Icon::Video, label, &tip, state).clicked() {
        toggle_camera(app);
    }
    let video = menu_button(
        ui,
        crate::i18n::tr("Video settings"),
        crate::i18n::tr("Choose a camera"),
    );
    reload_on_open(app, &video);
    menu(&video, |ui| video_menu(app, ui));

    let effects = control(
        ui,
        Icon::Effects,
        crate::i18n::tr("Effects"),
        crate::i18n::tr("Filters, background blur and mirror"),
        ControlState::default(),
    );
    menu(&effects, |ui| effects_menu(app, ui));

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
fn menu(button: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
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

fn effects_menu(app: &mut VeilApp, ui: &mut egui::Ui) {
    call_menus::section(ui, Icon::Effects, crate::i18n::tr("Background blur"));
    crate::screens::effects::blur_menu(app, ui);
    call_menus::divider(ui);
    call_menus::section(ui, Icon::Effects, crate::i18n::tr("Filter"));
    crate::screens::effects::look_menu(app, ui);
    call_menus::divider(ui);
    let mirrored = app.media.mirror();
    let mirror = call_menus::toggle_button(
        ui,
        Icon::Mirror,
        crate::i18n::tr("Mirror my camera"),
        mirrored,
    );
    if crate::i18n::hover_text(mirror, crate::i18n::tr(MIRROR_HINT)).clicked() {
        app.media.set_mirror(!mirrored);
    }
    ui.add_space(4.0);
    let framing = app.framing.enabled();
    let button =
        call_menus::toggle_button(ui, Icon::People, crate::i18n::tr("Face framing"), framing);
    if crate::i18n::hover_text(button, crate::i18n::tr(FRAMING_HINT)).clicked() {
        app.framing.set_enabled(!framing);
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
            let stroke = Stroke::new(2.0, theme::ACCENT);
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

pub fn toggle_mic(app: &mut VeilApp) {
    let on = !app.media.mic_on();
    app.want_mic = on;
    app.media.set_mic(on);
}

pub fn toggle_camera(app: &mut VeilApp) {
    let on = !app.media.camera_on();
    app.want_camera = on;
    app.media.set_camera(on);
}

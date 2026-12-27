//! The call bar's own controls: microphone and camera (each with a device menu), Effects,
//! Data use, Share (`share.rs`) and Raise. The panel buttons and Leave stay in `call.rs`.
//!
//! Purpose: during a call you can pick another microphone, speaker or camera and set the
//! microphone and speaker volume without leaving, from the small arrow beside Mute and beside
//! Stop video, as in Zoom or Teams. The menus are in `bar_menus.rs`, and the choice goes through
//! `LocalMedia`, so the call follows. The pre-join dock uses the same buttons (`media`):
//! a new microphone or camera reopens its capture thread (the engine's taps stay), and a new
//! speaker or speaker volume reaches the playback thread through `volume::Playback`.
//!
//! Invariants:
//! - Muting closes the microphone and stopping video closes the camera (`media.rs`); picking
//!   a device while it is off only remembers it, nothing opens.

use eframe::egui;

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::screens::call::CallView;
use crate::screens::share::SharePicker;
use crate::screens::{bar_menus, effects};
use crate::shortcuts;
use crate::widgets::{ControlState, control};

/// The width of [`media`] with 6 between buttons: four buttons and two arrows, the arrows
/// joined to their buttons with no gap.
pub const MEDIA_W: f32 = 4.0 * 68.0 + 2.0 * bar_menus::MENU_W + 3.0 * 6.0;
/// The bar's buttons drawn here: Mute, Stop video, Effects, Data use, Share, Raise.
pub const CONTROLS: usize = 6;
/// The arrows drawn here.
pub const MENUS: usize = 2;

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
    bar_menus::audio(app, ui);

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
    bar_menus::video(app, ui);

    effects::button(app, ui);
    bar_menus::more(app, ui);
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

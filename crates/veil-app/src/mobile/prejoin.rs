//! The phone Start a call and Join a call screen.
//!
//! The camera preview takes all the space the controls leave, so the screen never scrolls.
//! Below it sit four round controls (mute, video, mirror, data use) and the main action.
//! Nothing explains itself on screen: detail lives in tooltips. Spacing keeps an 8/16 rhythm.
use super::{EDGE, action, app_bar, call::flip, more::data_menu, widgets as w};
use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::icons::Icon;
use crate::screens::{controls, effects};
use crate::theme;
use crate::widgets::{self as shared, Tile, Tone};
use eframe::egui::{self, Margin, Rect, Sense, UiBuilder, vec2};
use std::time::Duration;

fn margin(top: i8, bottom: i8) -> Margin {
    Margin {
        left: EDGE,
        right: EDGE,
        top,
        bottom,
    }
}

pub fn prejoin(app: &mut VeilApp, ui: &mut egui::Ui, host: bool) {
    let (back, _) = app_bar(
        ui,
        "mobile-prejoin-bar",
        crate::i18n::tr(if host { "Start a call" } else { "Join a call" }),
        true,
        false,
    );
    if back {
        app.go_home();
        return;
    }
    #[cfg(target_os = "android")]
    if veil_media::ffi::android::resumed() {
        let (camera, mic) = veil_media::ffi::android::permission_state();
        app.media.set_camera(app.want_camera && camera);
        app.media.set_mic(app.want_mic && mic);
    }
    egui::Panel::bottom("mobile-join-action")
        .frame(
            egui::Frame::new()
                .fill(theme::PAGE)
                .inner_margin(margin(8, 16)),
        )
        .show_separator_line(false)
        .show(ui, |ui| {
            if let Some(why) = app.connection.config().conflict() {
                w::label(ui, crate::i18n::tr(why), 13.0, false, theme::WARN);
            } else if action(
                ui,
                Some(Icon::Video),
                crate::i18n::tr(if host { "Start call" } else { "Join now" }),
                Tone::Primary,
            ) {
                app.go_call(host);
            }
        });
    // The controls sit in their own panel above the action, so the preview takes only the
    // space left over.
    egui::Panel::bottom("mobile-prejoin-controls")
        .frame(
            egui::Frame::new()
                .fill(theme::PAGE)
                .inner_margin(margin(16, 8)),
        )
        .show_separator_line(false)
        .show(ui, |ui| controls_row(app, ui));
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::PAGE)
                .inner_margin(margin(8, 0)),
        )
        .show(ui, |ui| {
            let tile = Tile {
                name: &app.name,
                video: app.preview_video(),
                muted: !app.media.mic_on(),
                speaking: false,
                hand_raised: false,
                is_you: true,
            };
            let rect = preview_card(ui, &tile);
            let flip_pos = if crate::i18n::is_rtl() {
                rect.left_top() + vec2(8.0, 8.0)
            } else {
                rect.right_top() + vec2(-56.0, 8.0)
            };
            let mut overlay = ui.new_child(
                UiBuilder::new()
                    .id_salt("mobile-camera-flip")
                    .max_rect(Rect::from_min_size(flip_pos, vec2(48.0, 48.0))),
            );
            if w::icon(
                &mut overlay,
                Icon::Refresh,
                crate::i18n::tr("Switch camera"),
                true,
            )
            .clicked()
            {
                flip(app);
            }
        });
    ui.ctx().request_repaint_after(Duration::from_millis(100));
}

/// Mute (ringed by the microphone level), video, mirror and data use, then any errors.
fn controls_row(app: &mut VeilApp, ui: &mut egui::Ui) {
    let (c_mic, c_cam, c_mirror, c_data) = if crate::i18n::is_rtl() {
        (3, 2, 1, 0)
    } else {
        (0, 1, 2, 3)
    };
    ui.columns(4, |columns| {
        let mic = app.media.mic_on();
        let mute = crate::i18n::hover_text(
            w::call_control(
                &mut columns[c_mic],
                Icon::Mic,
                crate::i18n::tr(if mic { "Mute" } else { "Unmute" }),
                !mic,
                false,
            ),
            crate::i18n::tr("The ring shows your microphone level"),
        );
        if mic {
            w::level_ring(&columns[c_mic], &mute, app.level);
        }
        if mute.clicked() {
            controls::toggle_mic(app);
        }
        let camera = app.media.camera_on();
        if w::call_control(
            &mut columns[c_cam],
            Icon::Video,
            crate::i18n::tr(if camera { "Stop video" } else { "Start video" }),
            !camera,
            false,
        )
        .clicked()
        {
            controls::toggle_camera(app);
        }
        let mirrored = app.media.mirror();
        if crate::i18n::hover_text(
            w::call_control(
                &mut columns[c_mirror],
                Icon::Mirror,
                crate::i18n::tr(if mirrored { "Mirrored" } else { "Mirror" }),
                false,
                false,
            ),
            crate::i18n::tr(effects::MIRROR_HINT),
        )
        .clicked()
        {
            app.media.set_mirror(!mirrored);
        }
        let data = crate::i18n::hover_text(
            w::call_control(
                &mut columns[c_data],
                Icon::Signal,
                crate::i18n::tr(data_label(app.data_use.get())),
                false,
                false,
            ),
            crate::i18n::tr("Data use"),
        );
        data_menu(app, &data);
    });
    // shortcut: the effects rows (main's FX-01) keep their form layout; restyle them as
    // round controls or a sheet in the next phone polish pass.
    ui.add_space(16.0);
    super::effects::section(app, ui);
    if let Some(error) = app.media.camera_error() {
        ui.add_space(8.0);
        w::label(ui, crate::i18n::tr(&error), 13.0, false, theme::WARN);
    }
    if let Some(error) = app.media.mic_error() {
        ui.add_space(8.0);
        w::label(ui, crate::i18n::tr(&error), 13.0, false, theme::WARN);
    }
    #[cfg(target_os = "android")]
    if !veil_media::ffi::android::permissions_ready() {
        ui.add_space(8.0);
        if action(
            ui,
            None,
            crate::i18n::tr("Allow camera and microphone"),
            Tone::Quiet,
        ) {
            veil_media::ffi::android::request_permissions();
        }
    }
}

/// The short label under the data use control.
fn data_label(choice: DataUse) -> &'static str {
    match choice {
        DataUse::Auto => "Auto data",
        DataUse::Saver => "Data saver",
        DataUse::AudioOnly => "Audio only",
    }
}

/// The camera preview: the video fills the card, with an equal mild border on every side
/// and the name over the picture. Returns the video's rect, for controls laid over it.
fn preview_card(ui: &mut egui::Ui, tile: &Tile<'_>) -> Rect {
    let (available, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    video_card(ui, available, tile)
}

/// Paints `tile` as a video card within `available` without allocating space: the shared
/// card rule in `widgets::tile_card`, so the preview and the call look the same.
pub(super) fn video_card(ui: &egui::Ui, available: Rect, tile: &Tile<'_>) -> Rect {
    shared::tile_card(ui, available, tile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_labels_stay_short() {
        for choice in DataUse::ALL {
            assert!(data_label(choice).len() <= 10, "{choice:?}");
        }
    }
}

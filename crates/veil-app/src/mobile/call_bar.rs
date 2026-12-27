//! The phone call screen's control bar: mute, video, share, flip and leave. What Share opens,
//! and the strip that shows a share's sound, are in `share.rs`.

use eframe::egui::{self, Margin};

use super::share;
use super::widgets as w;
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::screens::{call::CallView, controls};
use crate::theme;

/// Draws the control bar and the share sheet. False once Leave is pressed.
pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
    let ctx = ui.ctx().clone();
    let mut sheet = share::current(view, app, &ctx);
    let mut stay = true;
    egui::Panel::bottom("mobile-call-controls")
        .frame(
            egui::Frame::new()
                .fill(theme::SURFACE)
                .inner_margin(Margin::same(12)),
        )
        .show(ui, |ui| {
            share::strip(app, ui);
            let rtl = crate::i18n::is_rtl();
            ui.columns(5, |columns| {
                let slot = |idx: usize| if rtl { 4 - idx } else { idx };
                let mic = app.media.mic_on();
                let label = crate::i18n::tr(if mic { "Mute" } else { "Unmute" });
                if w::call_control(&mut columns[slot(0)], Icon::Mic, label, !mic, false).clicked() {
                    controls::toggle_mic(app);
                }
                let camera = app.media.camera_on();
                let label = crate::i18n::tr(if camera { "Stop video" } else { "Start video" });
                if w::call_control(&mut columns[slot(1)], Icon::Video, label, !camera, false)
                    .clicked()
                {
                    controls::toggle_camera(app);
                }
                let sharing = app.share.is_sharing();
                let label = crate::i18n::tr(if sharing { "Stop share" } else { "Share" });
                if w::call_control(&mut columns[slot(2)], Icon::Share, label, false, sharing)
                    .clicked()
                {
                    if sharing {
                        app.share.stop();
                        view.notify(crate::i18n::tr("Screen sharing stopped."));
                    } else if sheet.is_none() {
                        sheet = Some(share::Sheet::Asking { with_sound: false });
                    }
                }
                if w::call_control(
                    &mut columns[slot(3)],
                    Icon::Refresh,
                    crate::i18n::tr("Flip"),
                    false,
                    false,
                )
                .clicked()
                {
                    super::call::flip(app);
                }
                if w::call_control(
                    &mut columns[slot(4)],
                    Icon::Leave,
                    crate::i18n::tr("Leave"),
                    false,
                    true,
                )
                .clicked()
                {
                    stay = false;
                }
            });
        });
    if !stay {
        sheet = None;
    }
    share::remember(&ctx, sheet);
    stay
}

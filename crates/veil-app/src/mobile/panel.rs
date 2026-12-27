//! People, Chat and Security on the phone: the open panel takes the stage, with a way back.

use super::{people, widgets as w};
use crate::app::VeilApp;
use crate::screens::call::CallView;
use crate::screens::panels::{self, Panel};
use crate::theme;
use eframe::egui::{self, Align, vec2};
use std::time::Instant;

/// Draws `panel` where the stage was.
pub fn show(view: &mut CallView, app: &VeilApp, ui: &mut egui::Ui, panel: Panel) {
    let page_id = match panel {
        Panel::People => "mobile-people",
        Panel::Chat => "mobile-chat",
        Panel::Security => "mobile-security",
    };
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 48.0),
        crate::i18n::row_layout(Align::Center),
        |ui| {
            if w::back(ui).clicked() {
                view.panel = None;
            }
            w::label(
                ui,
                crate::i18n::tr(match panel {
                    Panel::People => "People",
                    Panel::Chat => "Chat",
                    Panel::Security => "Security",
                }),
                22.0,
                true,
                theme::TEXT,
            );
        },
    );
    ui.add_space(8.0);
    if panel == Panel::People {
        egui::ScrollArea::vertical()
            .id_salt(page_id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                people::show(view, &app.media.playback(), ui, Instant::now());
            });
    } else if panel == Panel::Chat {
        panels::mobile_content(view, &app.media.playback(), ui, panel, Instant::now());
    } else {
        egui::ScrollArea::vertical()
            .id_salt(page_id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                panels::mobile_content(
                    view,
                    &app.media.playback(),
                    ui,
                    panel,
                    Instant::now(),
                )
            });
    }
}

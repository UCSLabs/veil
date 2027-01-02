//! Android layouts share the desktop call state, security panels and media engine. One file
//! per screen or sheet under `mobile/`; the page, bar and row helpers they share are here.

// shortcut: the redesign (UI-01) leaves these old controls without users one screen at a time.
// The clean-up at the end of its stack removes them, and this line with them.
#![allow(dead_code)]

mod call;
mod call_bar;
mod effects;
mod focus;
mod home;
mod invite;
pub(crate) mod leave;
mod more;
mod panel;
mod people;
mod prejoin;
mod share;
pub mod sheet;
mod waiting;
pub(crate) mod widgets;

use crate::icons::Icon;
use crate::theme;
use crate::widgets::Tone;
use eframe::egui::{self, Align, Layout, Margin, Rect, Sense, vec2};
use widgets as w;

pub use call::show as call;
pub use home::home;
pub use prejoin::prejoin;

const EDGE: i8 = 20;

/// The phone keeps its own Body size until its screens are redesigned (UI-01).
#[cfg(any(all(test, windows), target_os = "android"))]
const BODY: f32 = 16.0;

#[cfg(any(all(test, windows), target_os = "android"))]
pub fn apply_style(ctx: &egui::Context, scale: f32) {
    theme::set_body_base(ctx, BODY);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        // Labels keep their natural height. Only interactive controls reserve touch space.
        style.spacing.interact_size = vec2(48.0, 24.0);
        style.spacing.button_padding = vec2(12.0, 8.0);
        style.spacing.combo_height = 280.0;
        for (role, size) in [
            (egui::TextStyle::Body, BODY),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 13.0),
            (egui::TextStyle::Heading, 22.0),
        ] {
            style
                .text_styles
                .insert(role, egui::FontId::proportional(size * scale));
        }
        style.visuals.widgets.inactive.corner_radius = 12.into();
        style.visuals.widgets.hovered.corner_radius = 12.into();
        style.visuals.widgets.active.corner_radius = 12.into();
    });
}

pub fn page(ui: &mut egui::Ui, id: &str, draw: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(EDGE))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, draw);
        });
}

/// The same app bar is used for Home, pre-join and settings.
pub fn app_bar(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    back: bool,
    settings: bool,
) -> (bool, bool) {
    let mut result = (false, false);
    egui::Panel::top(id)
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(Margin {
            left: 12,
            right: 12,
            top: 4,
            bottom: 4,
        }))
        // No hairline under the bar: the page colour already separates it.
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if back {
                    result.0 = w::back(ui).clicked();
                } else {
                    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 48.0), Sense::hover());
                    crate::logo::animated(
                        ui,
                        Rect::from_center_size(rect.center(), vec2(32.0, 32.0)),
                        theme::PAGE,
                    );
                }
                let width = (ui.available_width() - if settings { 56.0 } else { 0.0 }).max(1.0);
                ui.allocate_ui_with_layout(
                    vec2(width, 48.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        w::label(ui, title, 22.0, true, theme::TEXT);
                    },
                );
                if settings {
                    result.1 = w::icon(ui, Icon::Signal, "Connection settings", false).clicked();
                }
            });
        });
    result
}

pub fn action(ui: &mut egui::Ui, icon: Option<Icon>, label: &str, tone: Tone) -> bool {
    w::action(ui, icon, label, tone, ui.available_width()).clicked()
}

pub fn setting(ui: &mut egui::Ui, value: &mut bool, title: &str, detail: &str) -> egui::Response {
    w::switch(ui, value, title, detail)
}

pub fn copy(ctx: &egui::Context, value: &str) {
    #[cfg(target_os = "android")]
    veil_media::ffi::android::copy_text(value);
    #[cfg(not(target_os = "android"))]
    ctx.copy_text(value.to_owned());
    let _ = ctx;
}

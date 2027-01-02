//! Android layouts share the desktop call state, security panels and media engine. One file
//! per screen or sheet under `mobile/`; the few helpers they share are here.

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
mod waiting;

#[cfg(any(all(test, windows), target_os = "android"))]
use crate::theme;
use eframe::egui;
#[cfg(any(all(test, windows), target_os = "android"))]
use eframe::egui::vec2;

pub use call::show as call;
pub use home::home;
pub use prejoin::prejoin;

#[cfg(any(all(test, windows), target_os = "android"))]
pub fn apply_style(ctx: &egui::Context, scale: f32) {
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        // Labels keep their natural height. Only interactive controls reserve touch space.
        style.spacing.interact_size = vec2(48.0, 24.0);
        style.spacing.button_padding = vec2(12.0, 8.0);
        style.spacing.combo_height = 280.0;
        for (role, size) in [
            (egui::TextStyle::Body, theme::Type::Body.size()),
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

pub fn copy(ctx: &egui::Context, value: &str) {
    #[cfg(target_os = "android")]
    veil_media::ffi::android::copy_text(value);
    #[cfg(not(target_os = "android"))]
    ctx.copy_text(value.to_owned());
    let _ = ctx;
}

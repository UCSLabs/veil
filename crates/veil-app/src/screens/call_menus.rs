//! The frame around chat's pop-ups. The call bar's own menus are in `bar_menus.rs`, and their rows
//! and slider in `parts/`.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

use crate::theme::{LINE, SURFACE};

/// The frame around a pop-up of the Chat panel.
pub fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(8))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

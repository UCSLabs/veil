//! The screen after a call: why it ended, how long it lasted, and the ways on.
//!
//! Invariant: the reason is always shown in full. It may be a security state, such as being
//! removed from the call or a host who did not let you in.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, RichText};

use crate::app::{Screen, VeilApp};
use crate::model::{Call, CallStatus, clock};
use crate::theme::{self, MUTED};
use crate::widgets::{Tone, pill};

const COLUMN: f32 = 440.0;

/// What the screen shows about the call that ended.
pub struct Ended {
    pub title: String,
    pub lasted: Duration,
    pub reason: String,
}

impl Ended {
    pub fn of(call: &Call, now: Instant) -> Self {
        let reason = match &call.status {
            CallStatus::Ended(reason) => reason.clone(),
            _ => String::from("You left the call"),
        };
        Self {
            title: call.title.clone(),
            lasted: call.elapsed(now),
            reason,
        }
    }
}

/// After leaving: how long the call lasted, and the way back.
pub fn show(app: &mut VeilApp, ui: &mut egui::Ui) {
    let Screen::Ended(Ended {
        title,
        lasted,
        reason,
    }) = &app.screen
    else {
        return;
    };
    let (title, lasted, reason) = (title.clone(), *lasted, reason.clone());
    page(ui, "ended", |ui| {
        ui.label(RichText::new(reason).font(theme::bold(28.0)));
        ui.label(RichText::new(format!("{title} · {}", clock(lasted))).color(MUTED));
        ui.add_space(20.0);
        if pill(ui, None, "Back to home", Tone::Primary, 220.0).clicked() {
            app.go_home();
        }
        if ui.link("Connection report").clicked() {
            app.diagnostics.open();
        }
    });
}

/// A column on the page background, centred both ways. `id` names the screen: the column's
/// height is remembered from the last frame, so a screen settles one frame after it first
/// shows or changes height.
fn page(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE))
        .show(ui, |ui| {
            let key = ui.make_persistent_id(("page", id));
            let last: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
            ui.add_space(top_space(ui.available_height(), last));
            let height = ui
                .with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.set_max_width(COLUMN);
                    add(ui);
                })
                .response
                .rect
                .height();
            if (height - last).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(key, height));
                ui.ctx().request_repaint();
            }
        });
}

/// Space above a column `content` high on a page `available` high: a little above centre,
/// which reads as centred, and never less than a small margin.
fn top_space(available: f32, content: f32) -> f32 {
    ((available - content) * 0.45).max(24.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_column_sits_just_above_centre() {
        // 800 high page, 400 high column: 200 each side if centred, a little less above.
        assert_eq!(top_space(800.0, 400.0), 180.0);
    }

    #[test]
    fn a_tall_column_keeps_a_small_margin() {
        assert_eq!(top_space(500.0, 900.0), 24.0);
    }
}

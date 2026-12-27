//! The row of actions under the share picker: Cancel, the step's own button, computer sound, a
//! thin divider, then Share (or Switch) at the end.
//!
//! Invariants:
//! - The buttons are one width. The row is centred, and becomes two rows where it does not fit,
//!   such as with large text.
//! - Where this computer cannot capture its sound, the switch is off, cannot be pressed, and a
//!   line under the row says why.

use eframe::egui::{Response, Sense, Ui, vec2};
use veil_media::screen;

use super::{Clicked, SharePicker, Step, centred};
use crate::parts::button::Button;
use crate::parts::layout::{across, bar, column, form, rtl};
use crate::parts::switch::{self, SWITCH};
use crate::parts::text::{self, Place};
use crate::share::SoundSupport;
use crate::theme::{self, MUTED, S2, S3, S4, TEXT, Type};

const BUTTON_W: f32 = 140.0;
const BUTTON_H: f32 = 44.0;
const DIVIDER_H: f32 = 32.0;
const SOUND: &str = "Computer sound";

impl SharePicker {
    /// The hint for the area step, then the row of actions.
    pub(super) fn dock(
        &mut self,
        ui: &mut Ui,
        sharing: bool,
        sound: Option<&SoundSupport>,
        clicked: &mut Clicked,
    ) {
        if self.step == Step::SelectArea {
            text::centred(ui, self.area_hint(), Type::Small, MUTED);
        }
        let step = self.step_button();
        let share = Button::primary(if sharing { "Switch" } else { "Share" })
            .hint(if self.selected.is_none() {
                "Choose what to share"
            } else {
                ""
            })
            .enabled(self.selected.is_some());
        let why = match sound {
            Some(SoundSupport::Ready) => None,
            Some(SoundSupport::Unavailable(why)) => Some(*why),
            None => Some("Checking…"),
        };
        if why.is_some() {
            self.with_sound = false;
        }

        let labels = [
            "Cancel",
            step.map_or("", |step| step.0),
            if sharing { "Switch" } else { "Share" },
        ];
        let widest = labels.iter().fold(BUTTON_W, |widest, label| {
            widest.max(button_width(ui, crate::i18n::tr(label)))
        });
        let buttons = if step.is_some() { 3.0 } else { 2.0 };
        let sound_w = sound_width(ui, crate::i18n::tr(SOUND));
        let whole = buttons * widest + sound_w + 1.0 + (buttons + 1.0) * S3;
        let one_row = whole <= ui.available_width();
        if !one_row {
            centred(ui, sound_w, |ui| self.sound(ui, why));
        }
        let room = ui.available_width() - (buttons - 1.0) * S3;
        let each = if one_row { widest } else { room / buttons };
        let height = labels.iter().fold(BUTTON_H, |height, label| {
            height.max(button_height(ui, crate::i18n::tr(label), each))
        });
        let wide =
            |ui: &mut Ui, button: Button<'_>| slot(ui, each, height, |ui| button.wide().show(ui));
        let row = if one_row { whole } else { ui.available_width() };
        centred(ui, row, |ui| {
            bar(ui, height, |ui| {
                ui.spacing_mut().item_spacing.x = S3;
                clicked.close |= wide(ui, Button::secondary("Cancel")).clicked();
                if let Some((label, hint, next)) = step {
                    let button = Button::secondary(label)
                        .hint(hint)
                        .enabled(next != Step::SelectArea || self.selected.is_some());
                    if wide(ui, button).clicked() {
                        clicked.step = Some(next);
                    }
                }
                if one_row {
                    slot(ui, sound_w, form(ui.ctx()).target(), |ui| {
                        self.sound(ui, why)
                    });
                    divider(ui, DIVIDER_H);
                }
                clicked.share |= wide(ui, share).clicked();
            });
        });
        if let Some(SoundSupport::Unavailable(why)) = sound {
            let words = [crate::i18n::tr(SOUND), crate::i18n::tr(why)].join(" · ");
            text::centred(ui, &words, Type::Small, MUTED);
        }
    }

    /// Select area on the grid; Back or Choose again while selecting an area. The label, the
    /// tooltip and where it goes.
    fn step_button(&self) -> Option<(&'static str, &'static str, Step)> {
        const AREA: &str = "Share only part of this. It stays the same when you switch to \
                            another app.";
        match self.step {
            Step::Choose if self.crop.is_some() => Some(("Change area", AREA, Step::SelectArea)),
            Step::Choose => Some(("Select area", AREA, Step::SelectArea)),
            Step::SelectArea if screen::uses_system_chooser() => {
                Some(("Choose again", "", Step::Desktop))
            }
            Step::SelectArea => Some(("Back", "", Step::Choose)),
            Step::Desktop => None,
        }
    }

    /// The computer sound switch. `why` it cannot be used, if it cannot.
    fn sound(&mut self, ui: &mut Ui, why: Option<&str>) {
        ui.add_enabled_ui(why.is_none(), |ui| {
            let response = sound_switch(ui, crate::i18n::tr(SOUND), &mut self.with_sound);
            let hint = why.unwrap_or(
                "Include what your computer plays, such as a video. Call sound is left out, so \
                 nobody hears an echo.",
            );
            let hint = crate::i18n::tr(hint);
            let response = crate::i18n::hover_text(response, hint);
            crate::i18n::disabled_hover_text(response, hint);
        });
    }
}

/// How wide a button is for its translated `label`.
pub(crate) fn button_width(ui: &Ui, label: &str) -> f32 {
    let words = text::line(ui, label, Type::Button, f32::INFINITY);
    (words.size().x + 2.0 * S4).ceil()
}

/// How wide [`sound_switch`] is for its translated `label`.
pub(crate) fn sound_width(ui: &Ui, label: &str) -> f32 {
    let words = text::line(ui, label, Type::Secondary, f32::INFINITY);
    words.size().x.ceil() + S2 + SWITCH.x
}

/// A switch for the computer's sound with its translated `label` before it. A press on either
/// changes it.
pub(crate) fn sound_switch(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let words = text::line(ui, label, Type::Secondary, f32::INFINITY);
    let height = form(ui.ctx()).target().max(words.size().y);
    let size = vec2(sound_width(ui, label), height);
    ui.allocate_ui_with_layout(size, across(rtl()), |ui| {
        ui.spacing_mut().item_spacing.x = S2;
        // Not a stop of its own for the keyboard: the switch is.
        let sense = if ui.is_enabled() {
            Sense::CLICK
        } else {
            Sense::hover()
        };
        let size = vec2(words.size().x.ceil(), height);
        let (rect, name) = ui.allocate_exact_size(size, sense);
        let ink = if ui.is_enabled() { TEXT } else { MUTED };
        text::paint(ui, rect, words, Place::Start, ink);
        if name.clicked() {
            *on = !*on;
        }
        switch::switch(ui, on, SOUND) | name
    })
    .inner
}

/// Runs `add` in a part of a row, `width` wide and `height` tall.
pub(crate) fn slot<R>(ui: &mut Ui, width: f32, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(vec2(width, height), column(rtl()), |ui| {
        ui.set_width(width);
        add(ui)
    })
    .inner
}

/// How tall a button is for its translated `label` at `width`, where the label may wrap.
fn button_height(ui: &Ui, label: &str, width: f32) -> f32 {
    let words = text::wrapped(ui, label, Type::Button, width - 2.0 * S4);
    BUTTON_H.max(words.size().y + 2.0 * S2)
}

/// The thin upright line between two groups.
pub(crate) fn divider(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::LINE);
}

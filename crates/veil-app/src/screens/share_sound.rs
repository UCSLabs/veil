//! The sound controls of a shared screen, in a small strip over its top corner.
//!
//! Purpose: on your own share the strip says whether your computer's sound goes with it, and
//! while it does, gives your level and mute, which change what everyone hears. On someone
//! else's share, while its sound is arriving, it gives your own volume and mute for it, which
//! change only what you hear (`volume::ShareLevel`).
//!
//! Invariants:
//! - Nothing is drawn on someone else's share without sound. Your own always says which it is.
//! - On a small picture the volume goes first, then the whole strip.
//! - On the phone your own share has its strip over the call's bar instead (`mobile/share.rs`).
//! - Changes apply to the next 20 ms frame of sound.

use eframe::egui::{self, Rect, Ui, UiBuilder, vec2};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{Form, Lane, across, form, rtl};
use crate::parts::{switch, text};
use crate::screens::call_menus::percent;
use crate::screens::share::dock::slot;
use crate::share::{SoundState, SoundSupport};
use crate::theme::{ON_FILL, OVERLAY_LABEL, R_SM, S1, S2, S3, Type};
use crate::volume::{SPEAKER_MAX, ShareLevel};

const LEVEL_W: f32 = 100.0;
/// The call window has no Change button: that is on the floating bar, which may be hidden.
const AGAIN: &str =
    "Your computer's sound is not shared. To include it, stop and share again.";

/// Said wherever your share goes out without sound.
pub(crate) const SOUND_OFF: &str = "Sound off";

/// Whose share a stage shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    You,
    /// Someone else, and whether their share's sound is arriving.
    Them {
        id: u32,
        sounding: bool,
    },
}

/// What the strip shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    /// Your share, without your computer's sound, and how to include it or why it cannot be.
    Silent(&'static str),
    Yours(ShareLevel),
    Theirs(ShareLevel),
}

/// Draws the sound controls over the shared picture in `rect`.
pub fn overlay(ui: &mut Ui, rect: Rect, app: &VeilApp, owner: Owner) {
    let state = app.share.sound.state();
    let playback = app.media.playback();
    let shown = match owner {
        Owner::You if form(ui.ctx()) == Form::Phone => return,
        Owner::You => yours(&state, why_silent(app.share.sound.known_support(), AGAIN)),
        Owner::Them {
            sounding: false, ..
        } => return,
        Owner::Them { id, .. } => Shown::Theirs(playback.share_level(id)),
    };
    let Some(changed) = strip(ui, rect, shown) else {
        return;
    };
    match owner {
        Owner::You => {
            state.set_muted(changed.muted);
            state.set_level(changed.volume);
        }
        Owner::Them { id, .. } => playback.set_share_level(id, changed),
    }
}

/// Why no sound goes out: the reason this computer cannot send it, or else `include`, which
/// says how to.
pub(crate) fn why_silent(
    support: Option<SoundSupport>,
    include: &'static str,
) -> &'static str {
    match support {
        Some(SoundSupport::Unavailable(why)) => why,
        Some(SoundSupport::Ready) | None => include,
    }
}

fn yours(state: &SoundState, silent: &'static str) -> Shown {
    state.sent().map_or(Shown::Silent(silent), Shown::Yours)
}

/// The strip in the top corner of `rect`, at the end of the line. Returns a changed level.
fn strip(ui: &mut Ui, rect: Rect, shown: Shown) -> Option<ShareLevel> {
    let target = form(ui.ctx()).target();
    let says = match shown {
        Shown::Silent(_) => SOUND_OFF,
        Shown::Yours(level) if level.muted => "Sound muted",
        Shown::Yours(_) => "Sending sound",
        Shown::Theirs(_) => "",
    };
    let words = text::line(ui, says, Type::Small, f32::INFINITY);
    let silent = matches!(shown, Shown::Silent(_));
    let words_w = if says.is_empty() {
        0.0
    } else {
        S3 + words.size().x.ceil() + if silent { S3 } else { S2 }
    };
    let button_w = if silent { 0.0 } else { target };
    let level_w = if silent {
        0.0
    } else {
        S1 + LEVEL_W + S2
    };
    let height = target.max(words.size().y + 2.0 * S1);
    let room = rect.width() - 2.0 * S3;
    let all = words_w + button_w + level_w;
    let with_level = all <= room;
    let width = if with_level { all } else { words_w + button_w };
    if width > room || rect.height() < 3.0 * height {
        return None;
    }
    let mut top = rect;
    top.min.y += S3;
    top.max.y = top.min.y + height;
    let place = Lane::new(ui, top, S3).end(width);
    ui.painter().rect_filled(place, R_SM, OVERLAY_LABEL);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("share-sound")
            .max_rect(place)
            .layout(across(rtl(ui))),
    );
    let ui = &mut child;
    ui.spacing_mut().item_spacing.x = 0.0;
    if !says.is_empty() {
        ui.add_space(S3);
        said(ui, says, words, shown);
        ui.add_space(S2);
    }
    let (Shown::Yours(level) | Shown::Theirs(level)) = shown else {
        return None;
    };
    controls(ui, level, matches!(shown, Shown::Yours(_)), with_level)
}

/// The words that say whether your computer's sound goes out, with the detail as a tooltip.
fn said(ui: &mut Ui, says: &str, words: std::sync::Arc<egui::Galley>, shown: Shown) {
    let size = vec2(words.size().x.ceil(), ui.available_height());
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, says));
    text::paint(ui, rect, words, text::Place::Start, ON_FILL);
    let hint = match shown {
        Shown::Silent(why) => why,
        _ => "Your computer's sound goes out with your share. Call sound is left out.",
    };
    response.on_hover_text(hint);
}

/// Mute, and the volume where there is room for it. `yours` changes what everyone hears;
/// otherwise only what you hear changes.
fn controls(ui: &mut Ui, level: ShareLevel, yours: bool, with_level: bool) -> Option<ShareLevel> {
    let mut changed = None;
    let name = if yours {
        "Computer sound"
    } else {
        "Shared sound"
    };
    let hint = match (yours, level.muted) {
        (true, true) => "Send your computer's sound again",
        (true, false) => "Stop sending your computer's sound. Your screen stays shared.",
        (false, _) => "Sound from this share. Your settings change only what you hear.",
    };
    let button = IconButton::device(Icon::Volume, name, !level.muted)
        .place(Place::Inline)
        .hint(hint);
    if button.show(ui).clicked() {
        changed = Some(ShareLevel {
            muted: !level.muted,
            ..level
        });
    }
    if !with_level {
        return changed;
    }
    ui.add_space(S1);
    let mut volume = level.volume;
    let slider = slot(ui, LEVEL_W, form(ui.ctx()).target(), |ui| {
        let name = if yours {
            "Share sound level"
        } else {
            "Share volume"
        };
        switch::level(ui, name, &mut volume, SPEAKER_MAX)
    });
    let pct = percent(volume);
    let hint = if yours {
        format!("How loud your computer's sound is for everyone: {pct}%")
    } else {
        format!("How loud this share plays for you: {pct}%")
    };
    if slider.on_hover_text(&hint).changed() {
        // Mute may have been pressed in this same frame.
        let now = changed.unwrap_or(level);
        changed = Some(ShareLevel { volume, ..now });
    }
    changed
}

#[cfg(all(test, windows))]
mod tests;

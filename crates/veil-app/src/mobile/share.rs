//! Screen sharing on the phone (SHARE-02): the sheet Share opens, and the strip for its sound.
//!
//! Purpose: Share opens a short sheet with the phone sound choice and what Android will not
//! capture, then Android's own consent prompt, which picks the whole screen or one app where
//! the phone supports that. While you share, a strip above the control bar says so and whether
//! phone sound goes with it, with its level and mute, and stops the share. The share itself runs
//! on the desktop share path (`share.rs`), so encoding, sealing and the wire format are the same
//! as desktop.
//!
//! Invariants:
//! - Nothing is shared until Android's consent prompt says yes. Saying no changes nothing.
//! - "Include phone sound" starts off for every share and is greyed out, with the reason,
//!   where it cannot work.
//! - Android does not say whether you picked the screen or one app, so the strip does not claim
//!   either.
//! - Stop on the strip, Stop share on the bar, Stop sharing in the notification and Android's own indicator all
//!   end the share. Leaving the call ends it too (`app.rs`).

use eframe::egui::{self, Margin, Stroke, Ui, UiBuilder, vec2};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{bar, form};
use crate::parts::row::{Row, inset_group};
use crate::parts::{menu, overlay, switch, text};
use crate::screens::call::CallView;
use crate::screens::share::dock::button_width;
use crate::screens::share::what::What;
use crate::screens::share_bar::{live, quiet};
use crate::share::{SoundState, SoundSupport};
use crate::theme::{self, MUTED, R_LG, S1, S2, S3, Type};
use crate::volume::SPEAKER_MAX;

const NOT_CAPTURED: &str = "Apps that block capture stay silent, and protected screens show as \
                            black. Locking your phone stops sharing.";

/// Where starting a share stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// The sheet is open, before Android's prompt.
    Asking { with_sound: bool },
    /// Android's consent prompt is open.
    Waiting { with_sound: bool },
}

fn sheet_id() -> egui::Id {
    egui::Id::unique("mobile-share-sheet")
}

/// Moves the share sheet on by one frame. `None` once it is closed.
fn step(
    sheet: Sheet,
    view: &mut CallView,
    app: &mut VeilApp,
    ctx: &egui::Context,
) -> Option<Sheet> {
    match sheet {
        Sheet::Waiting { with_sound } => match app.share.take_chosen() {
            Some(Ok(Some(source))) => {
                app.share.start(source, None, with_sound);
                None
            }
            Some(Ok(None)) => {
                app.share.close_picker();
                view.notify("Screen sharing was not started.");
                None
            }
            Some(Err(())) => {
                app.share.close_picker();
                view.notify("Android could not start screen sharing.");
                None
            }
            None => Some(sheet),
        },
        Sheet::Asking { mut with_sound } => {
            let support = app.share.sound.support();
            let why = sound_unavailable(support.as_ref());
            // The sheet stands over the whole screen, whatever is drawn when it is asked for.
            let ui = Ui::new(
                ctx.clone(),
                egui::Id::unique("share-sheet-over"),
                UiBuilder::new(),
            );
            match asking(&ui, &mut with_sound, why) {
                Asked::Nothing => Some(Sheet::Asking { with_sound }),
                Asked::Cancel => None,
                Asked::Start => {
                    app.share.choose_on_desktop();
                    Some(Sheet::Waiting { with_sound })
                }
            }
        }
    }
}

/// What was pressed on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Nothing,
    Cancel,
    Start,
}

/// The sheet before Android's prompt. `why` phone sound cannot be included, if it cannot.
fn asking(ui: &Ui, with_sound: &mut bool, why: Option<&str>) -> Asked {
    if why.is_some() {
        *with_sound = false;
    }
    let mut start = false;
    let open = overlay::overlay(
        ui,
        "share-sheet",
        "Share your screen",
        "Cancel",
        overlay::DIALOG,
        |ui| {
            let size = vec2(ui.available_width(), theme::S8);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            Icon::Share.paint(ui.painter(), rect.center(), 30.0, theme::LINK);
            let line = text::centred(
                ui,
                "Android asks next: the whole screen, or one app where your phone offers it. \
                 Some apps block capture.",
                Type::Secondary,
                MUTED,
            );
            line.on_hover_text(NOT_CAPTURED);
            ui.add_space(S2);
            inset_group(ui, |ui| {
                Row::new("Include phone sound")
                    .detail(why.unwrap_or(""))
                    .hint("Send what other apps play. Call sound is left out.")
                    .enabled(why.is_none())
                    .switch(ui, with_sound);
            });
            ui.add_space(S2);
            start = Button::primary("Start sharing").wide().show(ui).clicked();
        },
    );
    match (start, open) {
        (true, _) => Asked::Start,
        (false, true) => Asked::Nothing,
        (false, false) => Asked::Cancel,
    }
}

/// Why phone sound cannot be included, if it cannot.
fn sound_unavailable(support: Option<&SoundSupport>) -> Option<&'static str> {
    match support {
        Some(SoundSupport::Ready) => None,
        Some(SoundSupport::Unavailable(why)) => Some(why),
        None => Some("Checking…"),
    }
}

/// The phone sound going out with the share.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sound {
    muted: bool,
    level: f32,
}

impl Sound {
    /// `None` where the share does not include sound.
    fn of(state: &SoundState) -> Option<Self> {
        state.is_on().then(|| Self {
            muted: state.muted(),
            level: state.level(),
        })
    }
}

/// What was pressed on the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pressed {
    Mute(bool),
    Level(f32),
    Stop,
}

/// Says that you are sharing and whether phone sound goes with it, with the level and mute
/// everyone hears, and Stop.
fn sharing(ui: &mut Ui, sound: Option<Sound>) -> Option<Pressed> {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(R_LG)
        .inner_margin(Margin::symmetric(S3 as i8, S1 as i8))
        .show(ui, |ui| {
            let target = form(ui.ctx()).target();
            let stop = button_width(ui, "Stop");
            let off = "Sound off";
            let sound_w = match sound {
                Some(_) => target + S1 + switch::SWITCH.x,
                None => text::line(ui, off, Type::Small, f32::INFINITY)
                    .size()
                    .x
                    .ceil(),
            };
            let room = (ui.available_width() - stop - sound_w - 2.0 * S3).max(target);
            let words = What::Unknown.words();
            let wrapped = text::wrapped(ui, words, Type::Button, room - 2.0 * S3);
            let height = target.max(wrapped.size().y + S2);
            bar(ui, height, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(room, height), egui::Sense::hover());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
                live(ui, rect, words);
                ui.add_space(S3);
                let mut pressed = None;
                match sound {
                    Some(sound) => pressed = sound_controls(ui, sound),
                    None => quiet(
                        ui,
                        vec2(sound_w, height),
                        "Sound off",
                        Type::Small,
                        "Your phone's sound is not shared. To include it, stop and share \
                             again.",
                    ),
                }
                ui.add_space(S3);
                let stopped = Button::danger("Stop")
                    .hint("Stop sharing")
                    .size(Size::Compact)
                    .show(ui);
                if stopped.clicked() {
                    pressed = Some(Pressed::Stop);
                }
                pressed
            })
        })
        .inner
}

/// The volume, in a menu so the strip stays one line, and the switch that mutes for everyone.
fn sound_controls(ui: &mut Ui, sound: Sound) -> Option<Pressed> {
    let mut pressed = None;
    let hint = "How loud your phone's sound is for everyone";
    let anchor = IconButton::new(Icon::Volume, "Phone sound level")
        .hint(hint)
        .show(ui);
    let mut level = sound.level;
    menu::menu(ui, &anchor, "Phone sound level", menu::WIDTH, |ui| {
        if switch::level(ui, "Phone sound level", &mut level, SPEAKER_MAX).changed() {
            pressed = Some(Pressed::Level(level));
        }
    });
    ui.add_space(S1);
    let mut on = !sound.muted;
    if switch::switch(ui, &mut on, "Phone sound").changed() {
        pressed = Some(Pressed::Mute(!on));
    }
    pressed
}

/// The open sheet, moved on by one frame. `None` while closed.
pub fn current(view: &mut CallView, app: &mut VeilApp, ctx: &egui::Context) -> Option<Sheet> {
    ctx.data(|data| data.get_temp::<Sheet>(sheet_id()))
        .and_then(|sheet| step(sheet, view, app, ctx))
}

/// Keeps `sheet` for the next frame, or closes it.
pub fn remember(ctx: &egui::Context, sheet: Option<Sheet>) {
    ctx.data_mut(|data| match sheet {
        Some(sheet) => {
            data.insert_temp(sheet_id(), sheet);
        }
        None => data.remove::<Sheet>(sheet_id()),
    });
}

/// The strip above the bar while you share.
pub fn strip(app: &VeilApp, ui: &mut egui::Ui) {
    if !app.share.is_sharing() {
        return;
    }
    let sound = app.share.sound.state();
    match sharing(ui, Sound::of(&sound)) {
        None => {}
        Some(Pressed::Mute(muted)) => sound.set_muted(muted),
        Some(Pressed::Level(level)) => sound.set_level(level),
        // The same way as the desktop's floating bar: the call then says that it stopped.
        Some(Pressed::Stop) => app.share.bar().stop(),
    }
    ui.add_space(S2);
}

#[cfg(test)]
mod reasons {
    use super::*;

    #[test]
    fn phone_sound_is_offered_only_when_it_can_work() {
        assert_eq!(sound_unavailable(Some(&SoundSupport::Ready)), None);
        let why = SoundSupport::Unavailable("Needs microphone permission");
        assert_eq!(
            sound_unavailable(Some(&why)),
            Some("Needs microphone permission")
        );
        assert_eq!(
            sound_unavailable(None),
            Some("Checking…"),
            "not offered until known"
        );
    }
}

#[cfg(all(test, windows))]
mod tests;

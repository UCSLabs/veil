//! The call's floating bar (BAR-01 to BAR-05): microphone, camera, share and hand, then chat,
//! people and more, with Leave apart at the end. The menu under More is in `controls/more.rs`.
//!
//! Purpose: during a call you can pick another microphone, speaker or camera and set the
//! microphone and speaker volume without leaving, from the small arrow beside Mute and beside
//! Stop video, as in Zoom or Teams. The menus are in `bar_menus.rs`, and the choice goes through
//! `LocalMedia`, so the call follows. The pre-join dock has buttons of its own (`media`):
//! a new microphone or camera reopens its capture thread (the engine's taps stay), and a new
//! speaker or speaker volume reaches the playback thread through `volume::Playback`.
//!
//! Invariants:
//! - The bar is as wide as its buttons, whatever the menu buttons of other files measure: it
//!   remembers its size from the frame before.
//! - Muting closes the microphone and stopping video closes the camera (`media.rs`); picking
//!   a device while it is off only remembers it, nothing opens.

use eframe::egui::{self, Frame, Margin, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::chip::Meaning;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{across, rtl};
use crate::screens::call::{CallView, toggle};
use crate::screens::panels::Panel;
use crate::screens::share::SharePicker;
use crate::screens::{bar_menus, effects};
use crate::shortcuts;
use crate::theme::{LINE, PAGE, R_LG, S2, S4, S5, SURFACE};
use crate::widgets::{ControlState, control};

pub mod more;

/// The bar's height with nothing in it taller than its buttons.
const ROW: f32 = 64.0;

/// The width of [`media`] with 6 between buttons: four buttons and two arrows, the arrows
/// joined to their buttons with no gap.
pub const MEDIA_W: f32 = 4.0 * 68.0 + 2.0 * bar_menus::MENU_W + 3.0 * 6.0;

/// The bar and Leave, in the middle at the bottom. Returns false when you leave.
pub fn bar(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
    let id = egui::Id::unique("call-bar-size");
    let size = ui.ctx().data(|data| data.get_temp::<Vec2>(id));
    let size = size.unwrap_or(vec2(520.0, ROW));
    egui::Panel::bottom("call_controls")
        .exact_size(S4 + size.y + S5)
        .show_separator_line(false)
        .frame(Frame::new().fill(PAGE))
        .show(ui, |ui| {
            let room = ui.max_rect();
            let middle = pos2(room.center().x, room.top() + S4 + size.y / 2.0);
            // From where the bar starts to the end of the window, so a first guess that is too
            // small never squeezes Leave.
            let mut place = Rect::from_center_size(middle, size);
            if rtl() {
                place.min.x = room.left();
            } else {
                place.max.x = room.right();
            }
            let mut row = ui.new_child(UiBuilder::new().max_rect(place).layout(across(rtl())));
            row.spacing_mut().item_spacing.x = S2;
            group(&mut row, |ui| {
                media_group(view, app, ui);
                divider(ui);
                talk_group(view, app, ui);
            });
            let leave = Button::danger("Leave").icon(Icon::Leave).size(Size::Panel);
            let leave = leave.show(&mut row).clicked();
            let drawn = row.min_rect().size();
            if (drawn - size).length() > 0.5 {
                ui.ctx().data_mut(|data| data.insert_temp(id, drawn));
                ui.ctx().request_discard("the call bar changed size");
            }
            !leave || crate::handover_ui::leave_clicked(view)
        })
        .inner
}

/// The bar's own surface (BAR-01), shared with the phone.
pub fn group<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(R_LG)
        .inner_margin(Margin::same(S2 as i8))
        .show(ui, add)
        .inner
}

/// A thin upright line between two kinds of button.
fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 32.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, LINE);
}

/// What you send: microphone and camera, each joined to its menu, your screen and your hand.
fn media_group(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.x);
    mic(app, ui);
    bar_menus::audio(app, ui);
    ui.add_space(gap);
    camera(app, ui);
    bar_menus::video(app, ui);
    ui.add_space(gap);
    ui.spacing_mut().item_spacing.x = gap;
    share(view, app, ui);
    hand(view, ui);
    effects::button(app, ui);
}

/// The people you are with: chat, who is here, and everything else.
fn talk_group(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    chat(view, "Chat", ui);
    people(view, "People", ui);
    bar_menus::more(app, ui);
    more::button(view, app, ui);
}

/// Mute, on the desktop's bar and the phone's.
pub fn mic(app: &mut VeilApp, ui: &mut egui::Ui) {
    let on = app.media.mic_on();
    let name = if on { "Mute" } else { "Unmute" };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Microphone"), &shortcuts::MUTE);
    let button = IconButton::device(Icon::Mic, name, on).hint(&tip);
    if button.show(ui).clicked() {
        toggle_mic(app);
    }
}

/// Stop video, on the desktop's bar and the phone's.
pub fn camera(app: &mut VeilApp, ui: &mut egui::Ui) {
    let on = app.media.camera_on();
    let name = if on { "Stop video" } else { "Start video" };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Camera"), &shortcuts::VIDEO);
    let button = IconButton::device(Icon::Video, name, on).hint(&tip);
    if button.show(ui).clicked() {
        toggle_camera(app);
    }
}

fn share(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    let sharing = app.share.is_sharing();
    let button = if sharing {
        IconButton::new(Icon::Share, "Stop share").hint("Stop sharing your screen")
    } else {
        IconButton::new(Icon::Share, "Share").hint("Share a screen, a window or part of one")
    };
    if button
        .place(Place::Bar)
        .selected(sharing)
        .show(ui)
        .clicked()
    {
        if sharing {
            app.share.stop();
        } else {
            view.picker = Some(SharePicker::open(app));
        }
    }
}

fn hand(view: &mut CallView, ui: &mut egui::Ui) {
    let raised = view.call.you().is_some_and(|p| p.hand_raised);
    let button = IconButton::new(Icon::Hand, if raised { "Lower" } else { "Raise" })
        .hint("Raise or lower your hand")
        .place(Place::Bar)
        .selected(raised);
    if button.show(ui).clicked() {
        view.call.raise_hand(!raised);
    }
}

/// Opens and closes Chat, with a dot while something is unread (VEIL-02).
pub fn chat(view: &mut CallView, name: &str, ui: &mut egui::Ui) {
    let button = IconButton::new(Icon::Chat, name)
        .place(Place::Bar)
        .selected(view.panel == Some(Panel::Chat))
        .dot((view.call.unread > 0).then_some((Meaning::New, "unread")));
    if button.show(ui).clicked() {
        view.panel = toggle(view.panel, Panel::Chat);
    }
}

/// Opens and closes People, with a dot while someone is in the lobby (VEIL-02).
pub fn people(view: &mut CallView, name: &str, ui: &mut egui::Ui) {
    let waiting = !view.call.lobby.is_empty();
    let button = IconButton::new(Icon::People, name)
        .place(Place::Bar)
        .selected(view.panel == Some(Panel::People))
        .dot(waiting.then_some((Meaning::Warn, "someone waiting")));
    if button.show(ui).clicked() {
        view.panel = toggle(view.panel, Panel::People);
    }
}

/// Mute and Stop video, each with its device menu, then Effects and Data use, for the pre-join
/// dock.
pub fn media(app: &mut VeilApp, ui: &mut egui::Ui) {
    let mic_on = app.media.mic_on();
    let state = ControlState {
        off: !mic_on,
        split: true,
        ..Default::default()
    };
    let label = if mic_on {
        crate::i18n::tr("Mute")
    } else {
        crate::i18n::tr("Unmute")
    };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Microphone"), &shortcuts::MUTE);
    if control(ui, Icon::Mic, label, &tip, state).clicked() {
        toggle_mic(app);
    }
    bar_menus::audio(app, ui);

    let cam_on = app.media.camera_on();
    let state = ControlState {
        off: !cam_on,
        split: true,
        ..Default::default()
    };
    let label = if cam_on {
        crate::i18n::tr("Stop video")
    } else {
        crate::i18n::tr("Start video")
    };
    let tip = shortcuts::label(ui.ctx(), crate::i18n::tr("Camera"), &shortcuts::VIDEO);
    if control(ui, Icon::Video, label, &tip, state).clicked() {
        toggle_camera(app);
    }
    bar_menus::video(app, ui);

    effects::button(app, ui);
    bar_menus::more(app, ui);
}

pub fn toggle_mic(app: &mut VeilApp) {
    let on = !app.media.mic_on();
    app.want_mic = on;
    app.media.set_mic(on);
}

pub fn toggle_camera(app: &mut VeilApp) {
    let on = !app.media.camera_on();
    app.want_camera = on;
    app.media.set_camera(on);
}

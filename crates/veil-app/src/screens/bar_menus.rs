//! The call bar's menus: Audio and Video (each opened by the arrow beside its button) and
//! More. The bar's buttons are in `controls.rs` and Effects in `effects.rs`. The phone's More
//! sheet (`mobile/more.rs`) and the menu on a person (`person_menu.rs`) use the pieces here.
//!
//! Invariants:
//! - Picking a device while it is off only remembers it; nothing opens (`media.rs`).
//! - The device lists are read again each time a menu button is clicked, so a headset
//!   plugged in during the call shows up.
//! - A menu never opens a pop-up of its own (see `parts::menu`).
//! - While Auto is saving data, every data use control says so in words.
//! - Escape gives the keyboard back to the button that opened the menu.

use std::sync::atomic::Ordering;

use eframe::egui::{
    self, CornerRadius, Frame, Key, Margin, Popup, Response, ScrollArea, Sense, Stroke, Ui,
};
use eframe::egui::{pos2, vec2};

use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::devices::Device;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{Lane, bar};
use crate::parts::row::Row;
use crate::parts::switch::{level, segmented};
use crate::parts::{menu, notice, text};
use crate::screens::call::{CallView, View};
use crate::screens::{call_menus, effects};
use crate::shortcuts;
use crate::theme::{self, MUTED, RAISED, RAISED_HOVER, S1, S3, Type};
use crate::volume::{MIC_MAX, SPEAKER_MAX};
use crate::widgets::{chevron, level_meter};

/// Width of the arrow beside Mute and Stop video. It joins its button with no gap.
pub const MENU_W: f32 = 22.0;
/// Audio and Video hold long device names, so they are wider than `menu::WIDTH`.
const DEVICES_W: f32 = 320.0;
/// Rows a device list shows before it scrolls: the half row says there is more. Both lists and
/// everything under them then fit the smallest usual window.
const DEVICE_ROWS: f32 = 3.5;

/// Tooltips for the switches in the audio menu.
const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";

const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";

const AUTO_GAIN_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";

const CLEAN_OTHERS_HINT: &str = "Removes background sound from everyone else, on this computer. \
     Uses a little more processor for each person in the call.";

const MIC_HINT: &str =
    "Microphone volume, on top of Auto volume. Above 100% boosts a quiet microphone.";

const SPEAKER_HINT: &str = "How loud the call plays. Your system volume still applies.";

/// Shown under the data use choice while Auto saves data because the connection is slow.
const AUTO_SAVING: &str = "Auto: saving data";

const AUTO_SAVING_HINT: &str = "Your connection is slow, so Veil sends and asks for a smaller \
     picture, as Data saver does. It goes back to the best picture by itself when the \
     connection has been steady for a while.";

/// The arrow beside Mute, and the Audio menu it opens.
pub fn audio(app: &mut VeilApp, ui: &mut Ui) {
    let button = menu_button(
        ui,
        crate::i18n::tr("Audio settings"),
        crate::i18n::tr("Microphone, speaker and volume"),
    );
    reload_on_open(app, &button);
    open(ui, &button, "Audio", DEVICES_W, |ui| audio_menu(app, ui));
}

/// The arrow beside Stop video, and the Video menu it opens.
pub fn video(app: &mut VeilApp, ui: &mut Ui) {
    let button = menu_button(
        ui,
        crate::i18n::tr("Video settings"),
        crate::i18n::tr("Choose a camera"),
    );
    reload_on_open(app, &button);
    open(ui, &button, "Video", DEVICES_W, |ui| video_menu(app, ui));
}

/// The bar's More button where there is no call yet, and its menu.
pub fn more(app: &mut VeilApp, ui: &mut Ui) {
    more_button(app, None, ui);
}

/// The bar's More button in a call, whose menu also changes the layout.
pub fn more_in_call(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) {
    more_button(app, Some(view), ui);
}

fn more_button(app: &mut VeilApp, view: Option<&mut CallView>, ui: &mut Ui) {
    let button = IconButton::new(Icon::More, "More")
        .place(Place::Bar)
        .show(ui);
    open(ui, &button, "More", menu::WIDTH, |ui| {
        menu::heading(ui, "Data use");
        data_use(app, ui);
        if let Some(view) = view {
            menu::heading(ui, "Layout");
            layout(view, ui);
            menu::separator(ui);
            let tip = shortcuts::label(
                ui.ctx(),
                crate::i18n::tr("Call stats: delay, loss, bit rate"),
                &shortcuts::STATS,
            );
            Row::new("Call stats")
                .hint(&tip)
                .switch(ui, &mut view.stats);
        } else {
            menu::separator(ui);
        }
        if Row::new("Connection report").nav(ui).clicked() {
            app.diagnostics.open();
            ui.close();
        }
    });
}

/// Shows the menu of `button`. Escape closes it and puts the keyboard back on `button`.
pub(crate) fn open<R>(
    ui: &Ui,
    button: &Response,
    name: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let was_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(button));
    let shown = menu::menu(ui, button, name, width, |ui| {
        let shown = add(ui);
        follow_keyboard(ui);
        shown
    });
    if was_open && ui.input(|input| input.key_pressed(Key::Escape)) {
        button.request_focus();
    }
    shown
}

/// Scrolls the menu or sheet to what the keyboard has just moved to. Call it after the content.
pub(crate) fn follow_keyboard(ui: &Ui) {
    let focused = ui.ctx().memory(|memory| memory.focused());
    if let Some(response) = focused.and_then(|id| ui.ctx().read_response(id))
        && response.layer_id == ui.layer_id()
        && response.gained_focus()
    {
        ui.scroll_to_rect(response.rect, None);
    }
}

/// The older pop-up, for the Effects menu only (#179). Its contents must not open a pop-up of
/// their own (see `call_menus`).
pub(super) fn menu(button: &Response, add: impl FnOnce(&mut Ui)) {
    egui::Popup::from_toggle_button_response(button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP)
        .gap(8.0)
        .frame(call_menus::frame())
        .show(|ui| {
            ui.set_width(menu::WIDTH);
            ui.spacing_mut().item_spacing.y = 2.0;
            add(ui);
        });
}

/// Reads the device lists again when a menu button is clicked.
/// shortcut: listing runs on the interface thread (as the pre-join screen does when it
/// opens) and can take a moment; move it to a worker if a slow driver makes clicks stutter.
fn reload_on_open(app: &mut VeilApp, button: &Response) {
    if button.clicked() {
        app.devices = crate::devices::DeviceLists::load();
    }
}

fn audio_menu(app: &mut VeilApp, ui: &mut Ui) {
    let choice = app.media.choice().clone();
    menu::heading(ui, "Microphone");
    if let Some(id) = devices(
        ui,
        "mics",
        &app.devices.mics,
        choice.mic.as_deref(),
        "System default",
    ) {
        app.media.choose_mic(id);
    }
    problem(ui, app.media.mic_error());
    let mut mic = app.media.mic_volume();
    if volume(ui, "Mic volume", &mut mic, MIC_MAX, MIC_HINT) {
        app.media.set_mic_volume(mic);
    }
    if app.media.mic_on() {
        padded(ui, S1, |ui| {
            level_meter(ui, app.level, ui.available_width())
        });
    }
    menu::separator(ui);

    menu::heading(ui, "Speaker");
    let speakers = &app.devices.speakers;
    if let Some(id) = devices(
        ui,
        "speakers",
        speakers,
        choice.speaker.as_deref(),
        "System default",
    ) {
        app.media.choose_speaker(id);
    }
    let mut speaker = app.media.speaker_volume();
    if volume(
        ui,
        "Speaker volume",
        &mut speaker,
        SPEAKER_MAX,
        SPEAKER_HINT,
    ) {
        app.media.set_speaker_volume(speaker);
    }
    menu::separator(ui);

    let mut noise = app.media.noise_suppression();
    let row = Row::new("Noise suppression").hint(NOISE_HINT);
    if row.switch(ui, &mut noise).changed() {
        app.media.set_noise_suppression(noise);
    }
    let playback = app.media.playback();
    let mut clean = playback.clean_others.load(Ordering::Relaxed);
    let row = Row::new("Remove others' noise").hint(CLEAN_OTHERS_HINT);
    if row.switch(ui, &mut clean).changed() {
        playback.clean_others.store(clean, Ordering::Relaxed);
    }
    let mut echo = app.media.cancel_echo();
    let row = Row::new("Cancel echo").hint(ECHO_HINT);
    if row.switch(ui, &mut echo).changed() {
        app.media.set_cancel_echo(echo);
    }
    let mut auto = app.media.auto_gain();
    let row = Row::new("Auto volume").hint(AUTO_GAIN_HINT);
    if row.switch(ui, &mut auto).changed() {
        app.media.set_auto_gain(auto);
    }
}

fn video_menu(app: &mut VeilApp, ui: &mut Ui) {
    let chosen = app.media.choice().camera.clone();
    menu::heading(ui, "Camera");
    let cameras = &app.devices.cameras;
    if let Some(id) = devices(ui, "cameras", cameras, chosen.as_deref(), "Default camera") {
        app.media.choose_camera(id);
    }
    problem(ui, app.media.camera_error());
    menu::separator(ui);

    menu::heading(ui, "Data use");
    data_use(app, ui);
    menu::separator(ui);

    mirror(app, ui);
}

/// The switch that mirrors your camera, in the Video menu and the phone's More sheet.
pub(crate) fn mirror(app: &mut VeilApp, ui: &mut Ui) {
    let mut mirrored = app.media.mirror();
    let row = Row::new("Mirror my camera").hint(effects::MIRROR_HINT);
    if row.switch(ui, &mut mirrored).changed() {
        app.media.set_mirror(mirrored);
    }
}

/// A list of devices with `default` first. Returns the new choice when one was picked
/// (`Some(None)` for the default).
fn devices(
    ui: &mut Ui,
    id: &str,
    list: &[Device],
    chosen: Option<&str>,
    default: &str,
) -> Option<Option<String>> {
    // A choice that was unplugged shows the default as ticked.
    let known = chosen.filter(|id| list.iter().any(|device| device.id == *id));
    let mut picked = None;
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(DEVICE_ROWS * ui.spacing().interact_size.y)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if Row::new(default).tick(ui, known.is_none()).clicked() && chosen.is_some() {
                picked = Some(None);
            }
            for device in list {
                let this = known == Some(device.id.as_str());
                if Row::named(&device.name).tick(ui, this).clicked() && !this {
                    picked = Some(Some(device.id.clone()));
                }
            }
            follow_keyboard(ui);
        });
    picked
}

/// Why a device did not open, under its list.
fn problem(ui: &mut Ui, error: Option<String>) {
    if let Some(error) = error {
        padded(ui, S1, |ui| notice::error(ui, &error));
    }
}

/// The data use choices with their full names, for a menu that has only them. True when one
/// was picked.
pub(crate) fn data_use_list(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let current = app.data_use.get();
    let mut picked = false;
    for choice in DataUse::ALL {
        let row = Row::new(choice.label()).hint(choice.help());
        if row.tick(ui, choice == current).clicked() {
            app.set_data_use(choice);
            picked = true;
        }
    }
    saving_line(app, ui);
    picked
}

/// Says that Auto is saving data, while it is.
fn saving_line(app: &VeilApp, ui: &mut Ui) {
    if app.data_use.auto_saving() {
        padded(ui, S1, |ui| {
            let line = text::muted(ui, AUTO_SAVING, Type::Small);
            crate::i18n::hover_text(line, crate::i18n::tr(AUTO_SAVING_HINT));
        });
    }
}

/// Auto, Saver or Audio, and a line that says so while Auto is saving data. True when the
/// choice changed.
pub(crate) fn data_use(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let current = app.data_use.get();
    let mut index = DataUse::ALL
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0);
    let shown = padded(ui, S1, |ui| {
        let shown = ui.scope(|ui| {
            // In the order of `DataUse::ALL`.
            segmented(ui, "Data use", &["Auto", "Saver", "Audio"], &mut index)
        });
        let mut lane = Lane::new(shown.response.rect, S1);
        let each = lane.rest().width() / DataUse::ALL.len() as f32;
        for choice in DataUse::ALL {
            // Over the option but not in the way of a press: it only adds the tooltip.
            let id = ui.scope_id().with(("data-use-help", choice.label()));
            let over = ui.interact(lane.start(each), id, Sense::hover());
            crate::i18n::hover_text(over, crate::i18n::tr(choice.help()));
        }
        shown.inner
    });
    saving_line(app, ui);
    if shown {
        app.set_data_use(DataUse::ALL[index]);
    }
    shown
}

/// Everyone at once, or the person speaking large. True when the choice changed.
pub(crate) fn layout(view: &mut CallView, ui: &mut Ui) -> bool {
    const VIEWS: [View; 2] = [View::Group, View::Focus];
    let mut index = usize::from(view.view == View::Focus);
    let changed = padded(ui, S1, |ui| {
        segmented(ui, "Layout", &["Group", "Focus"], &mut index)
    });
    if changed {
        view.view = VIEWS[index];
    }
    changed
}

/// A volume: the speaker icon and a level, with the percentage in the tooltip. True when it
/// moved.
pub(crate) fn volume(ui: &mut Ui, name: &str, gain: &mut f32, max: f32, hint: &str) -> bool {
    padded(ui, 0.0, |ui| {
        let height = ui.spacing().interact_size.y;
        bar(ui, height, |ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let (icon, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            Icon::Volume.paint(ui.painter(), icon.center(), 18.0, MUTED);
            let moved = level(ui, name, gain, max);
            let percent = call_menus::percent(*gain);
            let tip = format!("{percent}%\n{}", crate::i18n::tr(hint));
            crate::i18n::hover_text(moved, &tip).changed()
        })
    })
}

/// Content that is not a row: in line with the words of the rows in a menu, and as wide as
/// the groups in a sheet.
pub(crate) fn padded<R>(ui: &mut Ui, above: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let in_menu = ui.stack().contained_in(egui::UiKind::Menu);
    let side = if in_menu { S3 } else { 0.0 };
    Frame::new()
        .inner_margin(Margin::symmetric(side as i8, above as i8))
        .show(ui, add)
        .inner
}

/// The arrow beside a control that opens its device menu: the trailing half of a split
/// button, joined to the control just drawn (`ControlState::split` leaves no gap after it).
fn menu_button(ui: &mut Ui, label: &str, hint: &str) -> Response {
    // As tall as the button it joins, which is the tallest thing in the bar so far.
    let height = ui.min_rect().height().max(MENU_W);
    let (rect, response) = ui.allocate_exact_size(vec2(MENU_W, height), Sense::click());
    let response = crate::i18n::hover_text(response, hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.hovered() {
            RAISED_HOVER
        } else {
            RAISED
        };
        let (corners, divider_x) = menu_button_geometry(rect);
        painter.rect_filled(rect, corners, fill);
        painter.line_segment(
            [
                pos2(divider_x, rect.top() + 14.0),
                pos2(divider_x, rect.bottom() - 14.0),
            ],
            Stroke::new(1.0, theme::LINE),
        );
        if response.has_focus() {
            let stroke = Stroke::new(2.0, theme::LINK);
            painter.rect_stroke(rect, corners, stroke, egui::StrokeKind::Inside);
        }
        // An upward chevron, centred on the divider: the menu opens above the bar.
        chevron(painter, rect.center(), true, MUTED);
    }
    response
}

pub(crate) fn menu_button_geometry(rect: egui::Rect) -> (CornerRadius, f32) {
    if crate::i18n::is_rtl() {
        (
            CornerRadius {
                nw: theme::RADIUS,
                sw: theme::RADIUS,
                ne: 0,
                se: 0,
            },
            rect.right(),
        )
    } else {
        (
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: theme::RADIUS,
                se: theme::RADIUS,
            },
            rect.left(),
        )
    }
}

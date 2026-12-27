//! What pre-join keeps out of the way until asked: data use, keeping the call going, effects
//! and devices. On the desktop it is one menu with pages; the phone uses [`data_use`] in a
//! sheet of its own.
//!
//! Invariants:
//! - The pages are pages of one menu, never a second pop-up beside it (`parts::menu`). Each
//!   has its own id, because egui keeps a pop-up at the height it first had, so a longer page
//!   would scroll in a short box.
//! - Picking a device while it is off only remembers it; nothing opens (`media.rs`).
//! - The device lists are read again when a device page opens, so a headset plugged in since
//!   shows up.

use std::sync::atomic::Ordering;

use eframe::egui::{Frame, Id, Margin, Popup, Rect, Response, Sense, Ui, vec2};
use veil_media::{Blur, Filter};

use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::devices::{Device, DeviceLists};
use crate::parts::layout::rtl;
use crate::parts::menu;
use crate::parts::notice;
use crate::parts::row::Row;
use crate::parts::switch::{level, segmented};
use crate::screens::{call_menus, effects};
use crate::volume::{MIC_MAX, SPEAKER_MAX};

const WIDTH: f32 = 300.0;

// The same words as the call's Audio menu (`bar_menus.rs`).
const MIC_VOLUME_HINT: &str =
    "Microphone volume, on top of Auto volume. Above 100% boosts a quiet microphone.";
const AUTO_GAIN_HINT: &str = "Turns your voice up or down to a steady level, so a quiet \
     microphone is easy to hear. Learns only from speech.";
const NOISE_HINT: &str = "Removes fans, typing, traffic and other background sound from your \
     microphone. It runs on this computer, so your sound goes nowhere else.";
const ECHO_HINT: &str = "Stops others hearing themselves through your speakers.";
const SPEAKER_VOLUME_HINT: &str = "How loud the call plays. Your system volume still applies.";
const CLEAN_OTHERS_HINT: &str = "Removes background sound from everyone else, on this computer. \
     Uses a little more processor for each person in the call.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Page {
    #[default]
    First,
    Effects,
    Microphone,
    Camera,
    Speaker,
}

/// Where the menu is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct At {
    page: Page,
    /// The page the keyboard just left, so the focus goes on from there.
    from: Option<Page>,
}

/// The Options menu, opened by `link` and centred on it. `host` adds what only a host chooses.
pub fn menu(app: &mut VeilApp, ui: &Ui, link: &Response, host: bool) {
    let key = Id::unique("prejoin-options-page");
    let before: At = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
    let anchor = |page| {
        let rect = Rect::from_center_size(link.rect.center(), vec2(WIDTH, link.rect.height()));
        let mut anchor = match page {
            Page::First => link.clone(),
            _ => ui.interact(rect, key.with(page), Sense::hover()),
        };
        (anchor.rect, anchor.interact_rect) = (rect, rect);
        anchor
    };
    let shown = menu::menu(ui, &anchor(before.page), "Options", WIDTH, |ui| {
        let mut page = before.page;
        let entered = before.from == Some(Page::First);
        match before.page {
            Page::First => first(app, ui, host, before.from, &mut page),
            Page::Effects => effects_page(app, ui, entered, &mut page),
            Page::Microphone => microphone(app, ui, entered, &mut page),
            Page::Camera => camera(app, ui, entered, &mut page),
            Page::Speaker => speaker(app, ui, entered, &mut page),
        }
        let keyboard = !ui.input(|i| i.pointer.any_click());
        At {
            page,
            from: if page != before.page {
                keyboard.then_some(before.page)
            } else {
                // The first pass of a page only measures it, so the focus is asked for again.
                before.from.filter(|_| ui.is_sizing_pass())
            },
        }
    });
    // A closed menu opens on its first page again.
    let open = shown.is_some();
    let now = shown.unwrap_or_default();
    if now != before {
        ui.ctx().data_mut(|d| d.insert_temp(key, now));
        if open && now.page != before.page {
            Popup::open_id(ui.ctx(), Popup::default_response_id(&anchor(now.page)));
        }
        ui.ctx().request_repaint();
    }
}

fn first(app: &mut VeilApp, ui: &mut Ui, host: bool, from: Option<Page>, page: &mut Page) {
    menu::heading(ui, "Data use");
    Frame::new()
        .inner_margin(Margin::symmetric(6, 0))
        .show(ui, |ui| data_use(app, ui));
    menu::separator(ui);
    if host && !app.demo {
        Row::new("Keep going if I leave")
            .hint(crate::handover_ui::PERSISTENT_TIP)
            .switch(ui, &mut app.persistent_call);
        menu::separator(ui);
    }
    let effects = Row::new("Effects").value(&effects_value(app)).nav(ui);
    if from == Some(Page::Effects) {
        effects.request_focus();
    }
    if effects.clicked() {
        *page = Page::Effects;
    }
    let choice = app.media.choice().clone();
    let lists = &app.devices;
    for (label, list, id, to) in [
        ("Microphone", &lists.mics, &choice.mic, Page::Microphone),
        ("Camera", &lists.cameras, &choice.camera, Page::Camera),
        ("Speaker", &lists.speakers, &choice.speaker, Page::Speaker),
    ] {
        let chosen = list.iter().find(|device| Some(&device.id) == id.as_ref());
        let value = chosen.map_or("", |device| device.name.as_str());
        let row = Row::new(label).value(value).nav(ui);
        if from == Some(to) {
            row.request_focus();
        }
        if row.clicked() {
            *page = to;
        }
    }
    if matches!(page, Page::Microphone | Page::Camera | Page::Speaker) {
        // shortcut: listing runs on the interface thread, as opening this screen does; move it
        // to a worker if a slow driver makes the menu stutter.
        app.devices = DeviceLists::load();
    }
}

/// Data use as three short options. Resting the pointer on one explains it.
pub fn data_use(app: &mut VeilApp, ui: &mut Ui) {
    let current = app.data_use.get();
    let all = DataUse::ALL;
    let mut chosen = all.iter().position(|one| *one == current).unwrap_or(0);
    let shown = ui.scope(|ui| segmented(ui, "Data use", &["Auto", "Saver", "Audio"], &mut chosen));
    if shown.inner {
        app.set_data_use(all[chosen]);
    }
    let rect = shown.response.rect;
    let over = ui.interact(rect, ui.scope_id().with("data-use-help"), Sense::hover());
    if let Some(at) = over.hover_pos() {
        let along = ((at.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 0.999);
        let along = if rtl() { 0.999 - along } else { along };
        let option = all[(along * all.len() as f32) as usize];
        crate::i18n::hover_text(over, crate::i18n::tr(option.help()));
    }
}

/// The one word that says which effects are on.
fn effects_value(app: &VeilApp) -> String {
    let look = app.media.lut().is_some() || app.media.filter() != Filter::None;
    if app.media.blur() != Blur::Off && !look {
        String::from("Blur")
    } else {
        effects::look_label(&app.media)
    }
}

/// The top of a page. Someone who came by keyboard starts here.
fn top(ui: &mut Ui, title: &str, entered: bool, page: &mut Page) {
    let back = menu::back(ui, title, "Back");
    if entered {
        back.request_focus();
    }
    if back.clicked() {
        *page = Page::First;
    }
}

fn effects_page(app: &mut VeilApp, ui: &mut Ui, entered: bool, page: &mut Page) {
    top(ui, "Effects", entered, page);
    menu::heading(ui, "Background blur");
    padded(ui, |ui| effects::blur_menu(app, ui));
    menu::heading(ui, "Filter");
    padded(ui, |ui| effects::look_menu(app, ui));
    menu::separator(ui);
    mirror(app, ui);
    let mut framing = app.framing.enabled();
    if Row::new("Face framing")
        .hint(effects::FRAMING_HINT)
        .switch(ui, &mut framing)
        .changed()
    {
        app.framing.set_enabled(framing);
    }
}

/// The switch that flips your camera left to right.
pub fn mirror(app: &VeilApp, ui: &mut Ui) {
    let mut mirrored = app.media.mirror();
    if Row::new("Mirror my camera")
        .hint(effects::MIRROR_HINT)
        .switch(ui, &mut mirrored)
        .changed()
    {
        app.media.set_mirror(mirrored);
    }
}

fn padded(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, add);
}

fn microphone(app: &mut VeilApp, ui: &mut Ui, entered: bool, page: &mut Page) {
    top(ui, "Microphone", entered, page);
    let chosen = app.media.choice().mic.clone();
    if let Some(id) = devices(ui, "System default", &app.devices.mics, chosen.as_deref()) {
        app.media.choose_mic(id);
    }
    problem(ui, app.media.mic_error());
    menu::separator(ui);
    let mut gain = app.media.mic_volume();
    if volume(ui, "Mic volume", MIC_VOLUME_HINT, &mut gain, MIC_MAX) {
        app.media.set_mic_volume(gain);
    }
    if app.media.mic_on() {
        padded(ui, |ui| {
            crate::widgets::level_meter(ui, app.level, ui.available_width());
        });
    }
    menu::separator(ui);
    let mut auto = app.media.auto_gain();
    if Row::new("Auto volume")
        .hint(AUTO_GAIN_HINT)
        .switch(ui, &mut auto)
        .changed()
    {
        app.media.set_auto_gain(auto);
    }
    let mut suppress = app.media.noise_suppression();
    if Row::new("Noise suppression")
        .hint(NOISE_HINT)
        .switch(ui, &mut suppress)
        .changed()
    {
        app.media.set_noise_suppression(suppress);
    }
    let mut echo = app.media.cancel_echo();
    if Row::new("Cancel echo")
        .hint(ECHO_HINT)
        .switch(ui, &mut echo)
        .changed()
    {
        app.media.set_cancel_echo(echo);
    }
}

fn camera(app: &mut VeilApp, ui: &mut Ui, entered: bool, page: &mut Page) {
    top(ui, "Camera", entered, page);
    let chosen = app.media.choice().camera.clone();
    if let Some(id) = devices(
        ui,
        "Default camera",
        &app.devices.cameras,
        chosen.as_deref(),
    ) {
        app.media.choose_camera(id);
    }
    problem(ui, app.media.camera_error());
}

fn speaker(app: &mut VeilApp, ui: &mut Ui, entered: bool, page: &mut Page) {
    top(ui, "Speaker", entered, page);
    let chosen = app.media.choice().speaker.clone();
    if let Some(id) = devices(
        ui,
        "System default",
        &app.devices.speakers,
        chosen.as_deref(),
    ) {
        app.media.choose_speaker(id);
    }
    menu::separator(ui);
    let mut gain = app.media.speaker_volume();
    if volume(
        ui,
        "Speaker volume",
        SPEAKER_VOLUME_HINT,
        &mut gain,
        SPEAKER_MAX,
    ) {
        app.media.set_speaker_volume(gain);
    }
    menu::separator(ui);
    let playback = app.media.playback();
    let mut clean = playback.clean_others.load(Ordering::Relaxed);
    if Row::new("Remove noise from others")
        .hint(CLEAN_OTHERS_HINT)
        .switch(ui, &mut clean)
        .changed()
    {
        playback.clean_others.store(clean, Ordering::Relaxed);
    }
}

/// The default, then each device, the one in use ticked. Returns a new choice (`Some(None)` for
/// the default). One that was unplugged shows the default, which is what is used.
fn devices(
    ui: &mut Ui,
    default: &str,
    list: &[Device],
    chosen: Option<&str>,
) -> Option<Option<String>> {
    let known = chosen.filter(|id| list.iter().any(|device| device.id == *id));
    let mut picked = None;
    if Row::new(default).tick(ui, known.is_none()).clicked() && chosen.is_some() {
        picked = Some(None);
    }
    for device in list {
        let this = known == Some(device.id.as_str());
        if Row::named(&device.name).tick(ui, this).clicked() && !this {
            picked = Some(Some(device.id.clone()));
        }
    }
    picked
}

fn problem(ui: &mut Ui, error: Option<String>) {
    if let Some(error) = error {
        padded(ui, |ui| {
            notice::error(ui, &error);
        });
    }
}

/// A volume with its percentage. True when it moved.
fn volume(ui: &mut Ui, name: &str, hint: &str, gain: &mut f32, max: f32) -> bool {
    let shown = format!("{}%", call_menus::percent(*gain));
    Row::new(name).value(&shown).hint(hint).fact(ui);
    let mut moved = false;
    padded(ui, |ui| moved = level(ui, name, gain, max).changed());
    moved
}

//! Pre-join's devices in the open: a row each for the microphone, the speaker and the camera,
//! with its switch, the one in use and how loud it is. Pressing the name opens the list of the
//! others under it, over the settings and never over the picture.
//!
//! Invariants:
//! - A device that is off or does not work says so in words over its name, not only by its
//!   crossed icon (VEIL-01), and the reason a device failed is on the page and in its list.
//! - No menu opens from inside another.

use eframe::egui::{Color32, Frame, Margin, Response, Role, Sense, Ui, WidgetInfo, vec2};

use super::preview::{self, Device, Devices};
use crate::app::VeilApp;
use crate::devices::Device as Listed;
use crate::icons::Icon;
use crate::parts::icon_button::{Place as Corner, side};
use crate::parts::layout::{Lane, bar, fill_for, focus_ring, rtl};
use crate::parts::menu;
use crate::parts::text::{self, Place};
use crate::screens::bar_menus;
use crate::screens::device_settings as settings;
use crate::theme::{self, DANGER_TEXT, MUTED, R_SM, S1, S2, S3, S4, TEXT, Type};
use crate::widgets::chevron;

/// The height of the level under the microphone's volume, kept free while it is off so that
/// switching it on moves nothing.
const METER: f32 = 16.0;

/// The three rows.
pub fn rows(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) {
    microphone(app, ui, devices);
    ui.add_space(S2);
    speaker(app, ui);
    ui.add_space(S4);
    camera(app, ui, devices);
}

fn microphone(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) {
    let (said, ink, why) = match &devices.mic {
        Device::On => ("Microphone", MUTED, None),
        Device::Off => ("Microphone off", MUTED, None),
        Device::Failed(why) => (preview::NO_MIC, DANGER_TEXT, Some(why.as_str())),
        Device::Denied => (preview::NO_MIC, DANGER_TEXT, None),
    };
    let choice = app.media.choice().mic.clone();
    let name =
        named(&app.devices.mics, choice.as_deref()).unwrap_or_else(|| "System default".to_owned());
    let picker = row(
        ui,
        |ui| preview::mic_button(app, ui, devices),
        |ui| picker(ui, said, ink, &name, why),
    );
    bar_menus::reload_on_open(app, &picker);
    bar_menus::open(ui, &picker, "Microphone", picker.rect.width() - 2.0, |ui| {
        settings::microphones(app, ui);
        settings::problem(ui, why.map(str::to_owned));
        menu::separator(ui);
        settings::mic_switches(app, ui);
    });
    under(ui, |ui| {
        // The preview says why the camera failed.
        if let Some(why) = why {
            text::muted(ui, why, Type::Small);
        }
        settings::mic_volume(app, ui, None);
        if !app.media.mic_on() {
            ui.add_space(METER);
        }
    });
}

fn speaker(app: &mut VeilApp, ui: &mut Ui) {
    let choice = app.media.choice().speaker.clone();
    let name = named(&app.devices.speakers, choice.as_deref())
        .unwrap_or_else(|| "System default".to_owned());
    let picker = row(
        ui,
        |ui| {
            // Nothing to switch: the picture of a speaker keeps the names in one line.
            let side = side(ui.ctx(), Corner::Bar);
            let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            Icon::Volume.paint(ui.painter(), rect.center(), 20.0, MUTED);
        },
        |ui| picker(ui, "Speaker", MUTED, &name, None),
    );
    bar_menus::reload_on_open(app, &picker);
    bar_menus::open(ui, &picker, "Speaker", picker.rect.width() - 2.0, |ui| {
        settings::speakers(app, ui);
        menu::separator(ui);
        settings::speaker_switches(app, ui);
    });
    under(ui, |ui| settings::speaker_volume(app, ui, None));
}

fn camera(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) {
    let (said, ink, why) = match &devices.camera {
        Device::On => ("Camera", MUTED, None),
        Device::Off => ("Camera off", MUTED, None),
        Device::Failed(why) => ("Camera unavailable", DANGER_TEXT, Some(why.as_str())),
        Device::Denied => ("Camera unavailable", DANGER_TEXT, None),
    };
    let choice = app.media.choice().camera.clone();
    let cameras = &app.devices.cameras;
    let name = named(cameras, choice.as_deref())
        // Veil's default is the first camera.
        .or_else(|| cameras.first().map(|first| first.name.clone()))
        .unwrap_or_else(|| "Default camera".to_owned());
    let picker = row(
        ui,
        |ui| preview::camera_button(app, ui, devices),
        |ui| picker(ui, said, ink, &name, why),
    );
    bar_menus::reload_on_open(app, &picker);
    bar_menus::open(ui, &picker, "Camera", picker.rect.width() - 2.0, |ui| {
        settings::cameras(app, ui);
        settings::problem(ui, why.map(str::to_owned));
    });
}

/// The name of the device chosen, while it is plugged in.
fn named(list: &[Listed], chosen: Option<&str>) -> Option<String> {
    let device = list
        .iter()
        .find(|device| Some(device.id.as_str()) == chosen);
    device.map(|device| device.name.clone())
}

/// The device's switch, then its name across the rest.
fn row(
    ui: &mut Ui,
    switch: impl FnOnce(&mut Ui),
    picker: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let height = side(ui.ctx(), Corner::Bar);
    bar(ui, height, |ui| {
        switch(ui);
        picker(ui)
    })
}

/// What belongs to the row above, in line with its name.
fn under(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let indent = (side(ui.ctx(), Corner::Bar) + S2) as i8;
    let mut margin = Margin::ZERO;
    if rtl(ui) {
        margin.right = indent;
    } else {
        margin.left = indent;
    }
    Frame::new().inner_margin(margin).show(ui, add);
}

/// What the device is doing over the name of the one in use, and an arrow down.
fn picker(ui: &mut Ui, said: &str, ink: Color32, name: &str, why: Option<&str>) -> Response {
    let width = ui.available_width();
    let room = width - 2.0 * S3 - 14.0 - S2;
    let over = text::line(ui, said, Type::Small, room);
    let main = text::line(ui, name, Type::Body, room);
    let words = over.size().y + main.size().y;
    let height = side(ui.ctx(), Corner::Bar).max(words + 2.0 * S1);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Button, ui.is_enabled(), format!("{said}, {name}"))
    });
    let fill = fill_for(
        &response,
        theme::SURFACE,
        theme::RAISED,
        theme::RAISED_PRESSED,
    );
    ui.painter().rect_filled(rect, R_SM, fill);
    let mut lane = Lane::new(ui, rect, S3);
    chevron(ui.painter(), lane.end(14.0).center(), false, MUTED);
    lane.end(S2);
    let mut top = lane.rest().shrink2(vec2(0.0, (height - words) / 2.0));
    let mut bottom = top;
    top.max.y = top.min.y + over.size().y;
    bottom.min.y = top.max.y;
    let cut = main.elided;
    text::paint(ui, top, over, Place::Start, ink);
    text::paint(ui, bottom, main, Place::Start, TEXT);
    focus_ring(ui, &response, rect, R_SM);
    match (why, cut) {
        (Some(why), _) => response.on_hover_text(why),
        (None, true) => response.on_hover_text(name),
        (None, false) => response,
    }
}

//! The pre-join preview and what it says about your camera and microphone, for the desktop
//! and the phone.
//!
//! Invariants:
//! - A device shows as on only while it works. One that is off, or that Veil cannot use, is a
//!   crossed icon on the danger tint, and is named in words beside it (VEIL-01, COL-02).
//! - Pressing a device that failed tries it again.
//! - The phone's two permissions are separate, so each device says only what is true of it. Veil
//!   offers to ask again under the controls, where a picture does not hide it.
//! - Why a device failed is on the screen, not only in a tooltip.
//! - A device that does not work never stops you joining: [`join`] goes in with it off.

use eframe::egui::{
    Color32, Rect, Response, Role, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
    epaint::RectShape, pos2, vec2,
};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::media::LocalMedia;
use crate::parts::button::{Button, Size};
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{column, rtl};
use crate::parts::person;
use crate::parts::text::{self, Place};
use crate::screens::controls;
use crate::theme::{self, MUTED, R_MD, S1, S2, S3, S4, TEXT, TILE, Type};

const AVATAR: f32 = 112.0;
const TROUBLE_ICON: f32 = 34.0;
/// The microphone level that counts as speaking.
const SPEAKING: f32 = 0.45;

const NEITHER: &str = "No camera or microphone";
pub const NO_MIC: &str = "Veil can't use your microphone";

/// What one device is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Device {
    On,
    Off,
    /// Switched on, but it does not work. The text is the technical reason.
    Failed(String),
    /// The phone has not been given permission for it, so Veil can ask.
    Denied,
}

impl Device {
    fn of(allowed: bool, on: bool, error: Option<String>) -> Self {
        match (on, error) {
            _ if !allowed => Self::Denied,
            (false, _) => Self::Off,
            (true, Some(why)) => Self::Failed(why),
            (true, None) => Self::On,
        }
    }

    /// Whether Veil cannot use it, rather than you having switched it off.
    fn broken(&self) -> bool {
        matches!(self, Self::Failed(_) | Self::Denied)
    }

    fn why(&self) -> Option<&str> {
        match self {
            Self::Failed(why) => Some(why),
            Self::On | Self::Off | Self::Denied => None,
        }
    }
}

/// What the screen shows about your camera and microphone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Devices {
    pub camera: Device,
    pub mic: Device,
}

/// What is wrong, and what to do about it.
#[derive(Debug, PartialEq, Eq)]
struct Trouble {
    title: &'static str,
    detail: &'static str,
}

impl Devices {
    pub fn of(media: &LocalMedia) -> Self {
        #[cfg(target_os = "android")]
        let (camera, mic) = veil_media::ffi::android::permission_state();
        #[cfg(not(target_os = "android"))]
        let (camera, mic) = (true, true);
        Self {
            camera: Device::of(camera, media.camera_on(), media.camera_error()),
            mic: Device::of(mic, media.mic_on(), media.mic_error()),
        }
    }

    fn neither(&self) -> bool {
        self.camera.broken() && self.mic.broken()
    }

    /// Whether there is a permission to ask for.
    fn can_ask(&self) -> bool {
        self.camera == Device::Denied || self.mic == Device::Denied
    }

    /// What to say in place of the picture. A microphone alone is said under it instead.
    fn trouble(&self) -> Option<Trouble> {
        let both = "Veil can't use your camera or microphone";
        let camera = "Veil can't use your camera";
        let (title, detail) = match (&self.camera, &self.mic) {
            (Device::Denied, Device::Denied) => (both, "Allow them, or join with both off."),
            _ if self.neither() => (
                both,
                "Check that they are connected, allowed and not in use, or join with both off.",
            ),
            (Device::Denied, _) => (camera, "Allow it, or join with it off."),
            (Device::Failed(_), _) => (
                camera,
                "Check that it is connected, allowed and not in use, or join with it off.",
            ),
            _ => return None,
        };
        Some(Trouble { title, detail })
    }

    /// The technical reasons, one to a line.
    fn reasons(&self) -> String {
        let mut reasons: Vec<&str> = [self.camera.why(), self.mic.why()]
            .into_iter()
            .flatten()
            .collect();
        reasons.dedup();
        reasons.join("\n")
    }

    /// The phone's quiet line under the controls: who you join as, or what is missing. While there
    /// is a permission to ask for, the button that asks is under it.
    pub fn joining_line(&self, name: &str, ui: &mut Ui) {
        if self.neither() {
            one_line(ui, NEITHER, Type::Small, MUTED, Role::Label);
        } else if !self.mic_trouble(ui) {
            let line = format!("Joining as {name}", name = name.trim());
            one_line(ui, &line, Type::Small, MUTED, Role::Label);
        }
        if self.can_ask() {
            let allow = Button::secondary("Allow")
                .size(Size::Compact)
                .width(160.0)
                .centred()
                .show(ui);
            if allow.clicked() {
                ask();
            }
        }
    }

    /// Says that the microphone does not work, if so, and why.
    fn mic_trouble(&self, ui: &mut Ui) -> bool {
        if !self.mic.broken() {
            return false;
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = S1;
            one_line(ui, NO_MIC, Type::Small, theme::DANGER_TEXT, Role::Label);
            if let Some(why) = self.mic.why() {
                text::centred(ui, why, Type::Small, MUTED);
            }
        });
        true
    }
}

/// Asks the phone for its camera and microphone permissions.
fn ask() {
    #[cfg(target_os = "android")]
    veil_media::ffi::android::request_permissions();
}

/// `line` in the middle of the column, cut with "…" and whole in the tooltip when it is long.
/// It is drawn as it is, because it holds names.
pub fn one_line(ui: &mut Ui, line: &str, role: Type, ink: Color32, spoken: Role) -> Response {
    one_line_at(ui, line, role, ink, spoken, Place::Middle)
}

/// [`one_line`], in another place in the column.
pub fn one_line_at(
    ui: &mut Ui,
    line: &str,
    role: Type,
    ink: Color32,
    spoken: Role,
    place: Place,
) -> Response {
    let width = ui.available_width();
    let words = text::line(ui, line, role, width);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, words.size().y), eframe::egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(spoken, true, line));
    let cut = words.elided;
    text::paint(ui, rect, words, place, ink);
    if cut {
        response.on_hover_text(line)
    } else {
        response
    }
}

/// The microphone button.
pub fn mic_button(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) {
    let on = devices.mic == Device::On;
    let hint = if on { "Mute" } else { "Unmute" };
    let button = IconButton::device(Icon::Mic, "Microphone", on).hint(hint);
    if button.show(ui).clicked() {
        if devices.mic == Device::Denied {
            return ask();
        }
        if devices.mic.why().is_some() {
            app.media.set_mic(false);
        }
        controls::toggle_mic(app);
    }
}

/// The camera button.
pub fn camera_button(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) {
    let on = devices.camera == Device::On;
    let hint = if on { "Stop video" } else { "Start video" };
    let button = IconButton::device(Icon::Video, "Camera", on).hint(hint);
    if button.show(ui).clicked() {
        if devices.camera == Device::Denied {
            return ask();
        }
        if devices.camera.why().is_some() {
            app.media.set_camera(false);
        }
        controls::toggle_camera(app);
    }
}

/// Starts or joins the call. A device that does not work is off in the call, as the screen
/// showed; your own choice is kept for next time.
pub fn join(app: &mut VeilApp, host: bool, devices: &Devices) {
    let wanted = (app.want_camera, app.want_mic);
    if devices.camera.why().is_some() {
        app.want_camera = false;
        app.media.set_camera(false);
    }
    if devices.mic.why().is_some() {
        app.want_mic = false;
        app.media.set_mic(false);
    }
    app.go_call(host);
    (app.want_camera, app.want_mic) = wanted;
}

/// The height the message needs in a preview `width` wide, so a small one can grow.
pub fn least_height(ui: &Ui, devices: &Devices, width: f32) -> f32 {
    devices.trouble().map_or(0.0, |trouble| {
        measure(ui, &trouble, &devices.reasons(), width - 2.0 * S4) + 2.0 * S4
    })
}

/// The height of [`message`]'s words.
fn measure(ui: &Ui, trouble: &Trouble, reasons: &str, width: f32) -> f32 {
    let height = |words, role| text::wrapped(ui, words, role, width).size().y;
    let under = if reasons.is_empty() {
        0.0
    } else {
        S2 + height(reasons, Type::Small)
    };
    height(trouble.title, Type::Bar) + S1 + height(trouble.detail, Type::Secondary) + under
}

/// Draws the preview in `area`. Returns the card, which fits round the whole picture (the picture is never cropped here, so
/// you see all that you send).
pub fn card(app: &VeilApp, ui: &mut Ui, area: Rect, devices: &Devices) -> Rect {
    let picture = app.preview_video().filter(|_| devices.camera == Device::On);
    let card = match picture {
        Some((texture, size)) => {
            let card = crate::layout::contain(size, area);
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            // White leaves the picture's own colours as they are.
            let shape = RectShape::filled(card, R_MD, Color32::WHITE).with_texture(texture, whole);
            ui.painter().add(shape);
            card
        }
        None => {
            ui.painter().rect_filled(area, R_MD, TILE);
            area
        }
    };
    if devices.mic == Device::On && app.level > SPEAKING {
        let ring = Stroke::new(2.0, theme::SPEAKING);
        ui.painter()
            .rect_stroke(card, R_MD, ring, StrokeKind::Inside);
    }
    if picture.is_some() {
        return card;
    }
    let room = card.shrink(S4);
    match devices.trouble() {
        Some(trouble) => message(ui, room, devices, &trouble),
        None => empty(app, ui, room, devices),
    }
    card
}

/// No picture: your initials, and why when it is not simply off.
fn empty(app: &VeilApp, ui: &mut Ui, room: Rect, devices: &Devices) {
    let note = match devices.camera {
        Device::On => Some("Starting camera…".to_owned()),
        // The camera turned itself off because this computer is too busy to blur.
        _ => app.media.blur_notice(),
    };
    let under = if note.is_some() { S3 + 18.0 } else { 0.0 };
    let diameter = AVATAR.min((room.height() - under).max(0.0));
    let top = room.center().y - (diameter + under) / 2.0;
    let centre = pos2(room.center().x, top + diameter / 2.0);
    let name = app.name.trim();
    person::paint_avatar(ui, centre, diameter, name, name.as_bytes());
    if let Some(note) = note {
        let at = Rect::from_min_max(pos2(room.left(), top + diameter + S3), room.max);
        let mut below = ui.new_child(UiBuilder::new().max_rect(at).layout(column(rtl(ui))));
        one_line(&mut below, &note, Type::Small, MUTED, Role::Label);
    }
}

/// What is wrong with the camera, in place of the picture, and the reason it gave.
fn message(ui: &mut Ui, room: Rect, devices: &Devices, trouble: &Trouble) {
    let reasons = devices.reasons();
    let words = measure(ui, trouble, &reasons, room.width());
    let icon = TROUBLE_ICON + S4;
    let shows_icon = room.height() >= icon + words;
    let height = words + if shows_icon { icon } else { 0.0 };
    let top = (room.center().y - height / 2.0).max(room.top());
    let at = Rect::from_min_max(pos2(room.left(), top), room.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(at).layout(column(rtl(ui))));
    ui.spacing_mut().item_spacing.y = 0.0;
    if shows_icon {
        let centre = pos2(room.center().x, top + TROUBLE_ICON / 2.0);
        Icon::Video.paint(ui.painter(), centre, TROUBLE_ICON, MUTED);
        ui.add_space(icon);
    }
    text::centred(&mut ui, trouble.title, Type::Bar, TEXT);
    ui.add_space(S1);
    text::centred(&mut ui, trouble.detail, Type::Secondary, MUTED);
    if !reasons.is_empty() {
        ui.add_space(S2);
        text::centred(&mut ui, &reasons, Type::Small, MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices(camera: Device, mic: Device) -> Devices {
        Devices { camera, mic }
    }

    fn failed() -> Device {
        Device::Failed(String::from("capture failed: open"))
    }

    #[test]
    fn a_device_that_failed_is_not_on() {
        assert_eq!(Device::of(true, true, None), Device::On);
        assert_eq!(Device::of(true, false, None), Device::Off);
        // The reason stays after you switch it off, which is then your choice.
        assert_eq!(Device::of(true, false, Some("why".into())), Device::Off);
        assert_eq!(
            Device::of(true, true, Some("why".into())),
            Device::Failed("why".into())
        );
        assert_eq!(Device::of(false, false, None), Device::Denied);
    }

    #[test]
    fn only_what_is_wrong_is_said() {
        let title = |devices: Devices| devices.trouble().map(|trouble| trouble.title);
        assert_eq!(title(devices(Device::Off, Device::Off)), None);
        assert_eq!(title(devices(Device::On, failed())), None);
        assert_eq!(
            title(devices(failed(), Device::On)),
            Some("Veil can't use your camera")
        );
        let both = Some("Veil can't use your camera or microphone");
        assert_eq!(title(devices(failed(), failed())), both);
        assert_eq!(title(devices(Device::Denied, Device::Denied)), both);
        assert_eq!(title(devices(Device::Denied, failed())), both);
        assert_eq!(title(devices(Device::On, Device::Denied)), None);
        assert_eq!(
            title(devices(Device::Denied, Device::On)),
            Some("Veil can't use your camera")
        );
    }
}

//! The pre-join preview and what it says about your camera and microphone, for the desktop
//! and the phone.
//!
//! Invariants:
//! - A device shows as on only while it works. One that is off, or that Veil cannot use, is a
//!   crossed icon on the danger tint, and is named in words beside it (VEIL-01, COL-02).
//! - Pressing a device that failed tries it again.
//! - A device that does not work never stops you joining: [`join`] goes in with it off.

use eframe::egui::{
    Color32, Rect, Response, Role, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo,
    epaint::RectShape, pos2, vec2,
};

use crate::app::VeilApp;
use crate::i18n::{tr, trf};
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
const NO_MIC: &str = "Veil can't use your microphone";

/// What one device is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Device {
    On,
    Off,
    /// Switched on, but it does not work. The text is the technical reason, for a tooltip.
    Failed(String),
}

impl Device {
    fn of(on: bool, error: Option<String>) -> Self {
        match (on, error) {
            (false, _) => Self::Off,
            (true, Some(why)) => Self::Failed(why),
            (true, None) => Self::On,
        }
    }

    fn why(&self) -> Option<&str> {
        match self {
            Self::Failed(why) => Some(why),
            Self::On | Self::Off => None,
        }
    }
}

/// What the screen shows about your camera and microphone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Devices {
    pub camera: Device,
    pub mic: Device,
    /// The phone has not been given permission yet, so Veil can ask for it.
    pub ask: bool,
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
        let ask = !veil_media::ffi::android::permissions_ready();
        #[cfg(not(target_os = "android"))]
        let ask = false;
        Self {
            camera: Device::of(media.camera_on(), media.camera_error()),
            mic: Device::of(media.mic_on(), media.mic_error()),
            ask,
        }
    }

    fn neither(&self) -> bool {
        self.ask || (self.camera.why().is_some() && self.mic.why().is_some())
    }

    /// What to say in place of the picture. A microphone alone is said under it instead.
    fn trouble(&self) -> Option<Trouble> {
        if self.ask {
            Some(Trouble {
                title: "Veil can't use your camera or microphone",
                detail: "Allow them, or join with both off.",
            })
        } else if self.neither() {
            Some(Trouble {
                title: "Veil can't use your camera or microphone",
                detail: "Connect them or allow them in system settings, or join with both off.",
            })
        } else if self.camera.why().is_some() {
            Some(Trouble {
                title: "Veil can't use your camera",
                detail: "Connect it or allow it in system settings, or join with it off.",
            })
        } else {
            None
        }
    }

    /// The technical reasons, for a tooltip.
    fn reasons(&self) -> String {
        let reasons: Vec<&str> = [self.camera.why(), self.mic.why()]
            .into_iter()
            .flatten()
            .collect();
        reasons.join("\n")
    }

    /// The desktop's quiet line under the preview: the devices in use, or that they are off.
    pub fn line(&self, app: &VeilApp, ui: &mut Ui) {
        if self.neither() {
            one_line(ui, tr(NEITHER), Type::Small, MUTED, Role::Label);
        } else if !self.mic_trouble(ui) {
            let choice = app.media.choice();
            let name = |list: &[crate::devices::Device], id: &Option<String>| {
                list.iter()
                    .find(|device| Some(&device.id) == id.as_ref())
                    .map(|device| device.name.clone())
            };
            let mic = match self.mic {
                Device::Off => tr("Microphone off").to_owned(),
                _ => name(&app.devices.mics, &choice.mic)
                    .unwrap_or_else(|| tr("Default microphone").to_owned()),
            };
            let camera = match self.camera {
                Device::Off => tr("Camera off").to_owned(),
                Device::Failed(_) => tr("Camera unavailable").to_owned(),
                // Veil's default is the first camera.
                Device::On => name(&app.devices.cameras, &choice.camera)
                    .or_else(|| app.devices.cameras.first().map(|first| first.name.clone()))
                    .unwrap_or_else(|| tr("Default camera").to_owned()),
            };
            let both = format!("{mic} · {camera}");
            one_line(ui, &both, Type::Small, MUTED, Role::Label);
        }
    }

    /// The phone's quiet line under the controls: who you join as, or what is missing.
    pub fn joining_line(&self, name: &str, ui: &mut Ui) {
        if self.neither() {
            one_line(ui, tr(NEITHER), Type::Small, MUTED, Role::Label);
        } else if !self.mic_trouble(ui) {
            let line = trf("Joining as {name}", &[("name", name.trim())]);
            one_line(ui, &line, Type::Small, MUTED, Role::Label);
        }
    }

    /// Says that the microphone does not work, if so.
    fn mic_trouble(&self, ui: &mut Ui) -> bool {
        let Some(why) = self.mic.why() else {
            return false;
        };
        let said = one_line(ui, tr(NO_MIC), Type::Small, theme::DANGER_TEXT, Role::Label);
        crate::i18n::hover_text(said, why);
        true
    }
}

/// `line` in the middle of the column, cut with "…" and whole in the tooltip when it is long.
/// It is drawn as it is, because it holds names.
pub fn one_line(ui: &mut Ui, line: &str, role: Type, ink: Color32, spoken: Role) -> Response {
    let width = ui.available_width();
    let words = text::line(ui, line, role, width);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, words.size().y), eframe::egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(spoken, true, line));
    let cut = words.elided;
    text::paint(ui, rect, words, Place::Middle, ink);
    if cut {
        crate::i18n::hover_text(response, line)
    } else {
        response
    }
}

/// The microphone button, `joined` to its menu on the desktop.
pub fn mic_button(app: &mut VeilApp, ui: &mut Ui, devices: &Devices, joined: bool) {
    let on = devices.mic == Device::On;
    let hint = if on { "Mute" } else { "Unmute" };
    let button = IconButton::device(Icon::Mic, "Microphone", on)
        .hint(hint)
        .joined(joined);
    if button.show(ui).clicked() {
        if devices.mic.why().is_some() {
            app.media.set_mic(false);
        }
        controls::toggle_mic(app);
    }
}

/// The camera button, `joined` to its menu on the desktop.
pub fn camera_button(app: &mut VeilApp, ui: &mut Ui, devices: &Devices, joined: bool) {
    let on = devices.camera == Device::On;
    let hint = if on { "Stop video" } else { "Start video" };
    let button = IconButton::device(Icon::Video, "Camera", on)
        .hint(hint)
        .joined(joined);
    if button.show(ui).clicked() {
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
        let (title, detail) = measure(ui, &trouble, width - 2.0 * S4);
        title + S1 + detail + 2.0 * S4
    })
}

fn measure(ui: &Ui, trouble: &Trouble, width: f32) -> (f32, f32) {
    let title = text::wrapped(ui, tr(trouble.title), Type::Bar, width);
    let detail = text::wrapped(ui, tr(trouble.detail), Type::Secondary, width);
    (title.size().y, detail.size().y)
}

/// Draws the preview in `area`, leaving `controls` free at its foot for buttons laid over it.
/// Returns the card, which fits round the whole picture (the picture is never cropped here, so
/// you see all that you send).
pub fn card(app: &VeilApp, ui: &mut Ui, area: Rect, devices: &Devices, controls: f32) -> Rect {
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
    let mut room = card.shrink(S4);
    room.max.y -= controls;
    match devices.trouble() {
        Some(trouble) => message(ui, room, devices, &trouble),
        None => empty(app, ui, room, devices),
    }
    card
}

/// No picture: your initials, and why when it is not simply off.
fn empty(app: &VeilApp, ui: &mut Ui, room: Rect, devices: &Devices) {
    let note = match devices.camera {
        Device::On => Some(tr("Starting camera…").to_owned()),
        // The camera turned itself off because this computer is too busy to blur.
        _ => app.media.blur_notice().map(|why| tr(&why).to_owned()),
    };
    let under = if note.is_some() { S3 + 18.0 } else { 0.0 };
    let diameter = AVATAR.min((room.height() - under).max(0.0));
    let top = room.center().y - (diameter + under) / 2.0;
    let centre = pos2(room.center().x, top + diameter / 2.0);
    let name = app.name.trim();
    person::paint_avatar(ui, centre, diameter, name, name.as_bytes());
    if let Some(note) = note {
        let at = Rect::from_min_max(pos2(room.left(), top + diameter + S3), room.max);
        let mut below = ui.new_child(UiBuilder::new().max_rect(at).layout(column(rtl())));
        one_line(&mut below, &note, Type::Small, MUTED, Role::Label);
    }
}

/// What is wrong with the camera, in place of the picture.
fn message(ui: &mut Ui, room: Rect, devices: &Devices, trouble: &Trouble) {
    let (title, detail) = measure(ui, trouble, room.width());
    let words = title + S1 + detail;
    let button = if devices.ask { S4 + 44.0 } else { 0.0 };
    let icon = TROUBLE_ICON + S4;
    let shows_icon = room.height() >= icon + words + button;
    let height = words + button + if shows_icon { icon } else { 0.0 };
    let top = (room.center().y - height / 2.0).max(room.top());
    let at = Rect::from_min_max(pos2(room.left(), top), room.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(at).layout(column(rtl())));
    ui.spacing_mut().item_spacing.y = 0.0;
    if shows_icon {
        let centre = pos2(room.center().x, top + TROUBLE_ICON / 2.0);
        Icon::Video.paint(ui.painter(), centre, TROUBLE_ICON, MUTED);
        ui.add_space(icon);
    }
    let said = text::centred(&mut ui, trouble.title, Type::Bar, TEXT);
    let reasons = devices.reasons();
    if !reasons.is_empty() {
        crate::i18n::hover_text(said, &reasons);
    }
    ui.add_space(S1);
    text::centred(&mut ui, trouble.detail, Type::Secondary, MUTED);
    if devices.ask {
        ui.add_space(S4);
        let allow = Button::secondary("Allow")
            .size(Size::Compact)
            .width(160.0)
            .centred()
            .show(&mut ui);
        if allow.clicked() {
            #[cfg(target_os = "android")]
            veil_media::ffi::android::request_permissions();
        }
    }
}

/// The space under the bar laid over the desktop's preview.
pub const FOOT: f32 = S4 + S2;

#[cfg(test)]
mod tests {
    use super::*;

    fn devices(camera: Device, mic: Device) -> Devices {
        Devices {
            camera,
            mic,
            ask: false,
        }
    }

    fn failed() -> Device {
        Device::Failed(String::from("capture failed: open"))
    }

    #[test]
    fn a_device_that_failed_is_not_on() {
        assert_eq!(Device::of(true, None), Device::On);
        assert_eq!(Device::of(false, None), Device::Off);
        // The reason stays after you switch it off, which is then your choice.
        assert_eq!(Device::of(false, Some("why".into())), Device::Off);
        assert_eq!(
            Device::of(true, Some("why".into())),
            Device::Failed("why".into())
        );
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
        let mut not_asked = devices(Device::Off, Device::Off);
        not_asked.ask = true;
        assert_eq!(title(not_asked), both);
    }
}

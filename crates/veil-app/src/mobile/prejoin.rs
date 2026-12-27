//! The phone's screen before a call.
//!
//! The preview takes all the space the controls leave, so the screen never scrolls. Below it
//! sit four buttons (microphone, camera, effects, options), one quiet line and the main action,
//! in reach of a thumb. Effects and Options are sheets. The preview, the buttons and what is
//! said about a device that does not work are shared with the desktop
//! (`screens/prejoin/preview.rs`).
//!
//! Invariant: a sheet belongs to one visit. Android's Back leaves this screen from under an
//! open sheet, so a sheet not drawn in the last frame does not come back.

use std::time::Duration;

use eframe::egui::{
    self, CentralPanel, Frame, Id, Margin, Panel, Rect, Sense, Ui, UiBuilder, vec2,
};

use super::call::flip;
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{Lane, across, column, rtl};
use crate::parts::overlay::{DIALOG, overlay};
use crate::parts::page::back_link;
use crate::parts::row::inset_group;
use crate::parts::text;
use crate::screens::prejoin::options;
use crate::screens::prejoin::preview::{self, Devices};
use crate::theme::{self, S2, S3, S4, S5, S6, Type};
use crate::widgets::{self as shared, Tile};

const BUTTON: f32 = 48.0;
const BAR: f32 = 44.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sheet {
    Effects,
    Options,
}

/// The open sheet, and the pass it was last drawn in.
type Open = Option<(Sheet, u64)>;

pub fn prejoin(app: &mut VeilApp, ui: &mut Ui, host: bool) {
    #[cfg(target_os = "android")]
    if veil_media::ffi::android::resumed() {
        let (camera, mic) = veil_media::ffi::android::permission_state();
        app.media.set_camera(app.want_camera && camera);
        app.media.set_mic(app.want_mic && mic);
    }
    let devices = Devices::of(&app.media);
    draw(app, ui, host, &devices);
}

/// Draws the screen with the devices as given, so a test can show any of them.
fn draw(app: &mut VeilApp, ui: &mut Ui, host: bool, devices: &Devices) {
    let key = Id::unique("mobile-prejoin-sheet");
    let pass = ui.ctx().cumulative_pass_nr();
    let open: Open = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
    let mut sheet = open
        .filter(|(_, last)| pass.saturating_sub(*last) <= 1)
        .map(|(sheet, _)| sheet);

    if header(app, ui, host) {
        app.go_home();
        return;
    }
    let mut joining = false;
    foot("mobile-join-action", S3, S6).show(ui, |ui| {
        ui.with_layout(column(rtl()), |ui| {
            if let Some(why) = app.connection.config().conflict() {
                text::coloured(ui, why, Type::Small, theme::WARN);
            } else {
                let label = if host { "Start call" } else { "Join now" };
                joining = Button::primary(label)
                    .size(Size::Screen)
                    .wide()
                    .show(ui)
                    .clicked();
            }
        });
    });
    // The controls sit in their own panel above the action, so the preview takes only the
    // space left over.
    foot("mobile-prejoin-controls", S5, S2).show(ui, |ui| {
        ui.with_layout(column(rtl()), |ui| {
            ui.spacing_mut().item_spacing.y = S4;
            if let Some(pressed) = buttons(app, ui, devices) {
                sheet = Some(pressed);
            }
            devices.joining_line(&app.name, ui);
        });
    });
    CentralPanel::default()
        .frame(Frame::new().fill(theme::PAGE).inner_margin(margin(S2, 0.0)))
        .show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
            let card = preview::card(app, ui, area, devices, 0.0);
            let corner = Rect::from_min_size(card.min, vec2(card.width(), BAR + 2.0 * S2));
            let corner = Lane::new(corner, S2).end(BAR);
            let mut corner = ui.new_child(
                UiBuilder::new()
                    .max_rect(corner.shrink2(vec2(0.0, S2)))
                    .layout(column(rtl())),
            );
            let flipping = IconButton::new(Icon::Refresh, "Switch camera").place(Place::Corner);
            if flipping.show(&mut corner).clicked() {
                flip(app);
            }
        });
    if let Some(shown) = sheet
        && !show_sheet(app, ui, shown)
    {
        sheet = None;
    }
    let open: Open = sheet.map(|sheet| (sheet, pass));
    ui.ctx().data_mut(|d| d.insert_temp(key, open));
    if joining {
        preview::join(app, host, devices);
        return;
    }
    ui.ctx().request_repaint_after(Duration::from_millis(100));
}

fn margin(top: f32, bottom: f32) -> Margin {
    Margin {
        left: S4 as i8,
        right: S4 as i8,
        top: top as i8,
        bottom: bottom as i8,
    }
}

/// A panel at the foot of the screen, with no line above it.
fn foot(id: &str, top: f32, bottom: f32) -> Panel {
    Panel::bottom(Id::unique(id))
        .frame(
            Frame::new()
                .fill(theme::PAGE)
                .inner_margin(margin(top, bottom)),
        )
        .show_separator_line(false)
}

/// The way back at the start, and the title in the middle. True when Back was pressed.
fn header(app: &VeilApp, ui: &mut Ui, host: bool) -> bool {
    let title = match (app.demo, host) {
        (true, _) => "Demo call",
        (false, true) => "New call",
        (false, false) => "Join a call",
    };
    Panel::top("mobile-prejoin-bar")
        .frame(Frame::new().fill(theme::PAGE).inner_margin(margin(S2, 0.0)))
        .show_separator_line(false)
        .show(ui, |ui| {
            let size = vec2(ui.available_width(), BAR);
            let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut start = ui.new_child(UiBuilder::new().max_rect(bar).layout(across(rtl())));
            let back = back_link(&mut start, "Home");
            // Clear of the way back on both sides, so the title stays in the middle.
            let beside = 2.0 * (back.rect.width() + S2);
            let room = vec2((bar.width() - beside).max(1.0), BAR);
            let room = Rect::from_center_size(bar.center(), room);
            let words = text::wrapped(ui, crate::i18n::tr(title), Type::Sheet, room.width());
            let place = Rect::from_center_size(room.center(), vec2(room.width(), words.size().y));
            let mut middle = ui.new_child(UiBuilder::new().max_rect(place).layout(column(rtl())));
            text::centred_heading(&mut middle, title, Type::Sheet);
            back.clicked()
        })
        .inner
}

/// The four buttons. Returns the sheet one of them opens.
fn buttons(app: &mut VeilApp, ui: &mut Ui, devices: &Devices) -> Option<Sheet> {
    let size = vec2(ui.available_width(), BUTTON);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let row = Rect::from_center_size(row.center(), vec2(4.0 * BUTTON + 3.0 * S4, BUTTON));
    let mut ui = ui.new_child(UiBuilder::new().max_rect(row).layout(across(rtl())));
    ui.spacing_mut().item_spacing.x = S4;
    preview::mic_button(app, &mut ui, devices, false);
    preview::camera_button(app, &mut ui, devices, false);
    let mut sheet = None;
    for (icon, name, opens) in [
        (Icon::Effects, "Effects", Sheet::Effects),
        (Icon::More, "Options", Sheet::Options),
    ] {
        let button = IconButton::new(icon, name).place(Place::Bar);
        if button.show(&mut ui).clicked() {
            sheet = Some(opens);
        }
    }
    sheet
}

/// Returns false once the person closes it.
fn show_sheet(app: &mut VeilApp, ui: &Ui, sheet: Sheet) -> bool {
    match sheet {
        Sheet::Effects => overlay(ui, "prejoin-effects", "Effects", "Done", DIALOG, |ui| {
            inset_group(ui, |ui| options::mirror(app, ui));
            super::effects::section(app, ui);
        }),
        Sheet::Options => overlay(ui, "prejoin-options", "Options", "Done", DIALOG, |ui| {
            text::section(ui, "Data use");
            options::data_use(app, ui);
        }),
    }
}

/// Paints `tile` as a video card within `available` without allocating space: the shared
/// card rule in `widgets::tile_card`, for the wait before a call (`waiting.rs`).
pub(super) fn video_card(ui: &egui::Ui, available: Rect, tile: &Tile<'_>) -> Rect {
    shared::tile_card(ui, available, tile)
}

#[cfg(all(test, windows))]
mod tests;

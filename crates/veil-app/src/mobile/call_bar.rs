//! The phone's floating call bar: microphone, camera, chat, people, more and leave. Share is in
//! the header and in More. What it opens, and the strip that shows a share's sound, are in `share.rs`.
//!
//! Invariants:
//! - Six 48-point buttons fit a phone 360 points wide, so the gaps give way first.
//! - The bar is as wide as its buttons and in the middle (BAR-01), also on a wide screen.

use eframe::egui::{self, Color32, Frame, Margin, Rect, Role, Sense, UiBuilder, WidgetInfo, vec2};

use super::{more, share};
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{across, fill_for, focus_ring, rtl};
use crate::screens::{call::CallView, controls};
use crate::theme::{self, ON_FILL, PAGE, R_SM, S2, S3, S4};

const SIDE: f32 = 48.0;
const BUTTONS: f32 = 6.0;

/// Draws the control bar and the share sheet. False once Leave is pressed.
pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
    let ctx = ui.ctx().clone();
    let mut sheet = share::current(view, app, &ctx);
    let mut stay = true;
    egui::Panel::bottom("mobile-call-controls")
        .show_separator_line(false)
        .frame(Frame::new().fill(PAGE).inner_margin(Margin {
            left: S4 as i8,
            right: S4 as i8,
            top: S2 as i8,
            bottom: S4 as i8,
        }))
        .show(ui, |ui| {
            share::strip(app, ui);
            // The margins and the edge of `controls::group`.
            let around = 2.0 * (S2 + 1.0);
            let room = ui.available_width() - around - BUTTONS * SIDE;
            let gap = (room / (BUTTONS - 1.0)).clamp(0.0, S3);
            let width = BUTTONS * SIDE + (BUTTONS - 1.0) * gap + around;
            let row = vec2(ui.available_width(), SIDE + around);
            let (row, _) = ui.allocate_exact_size(row, Sense::hover());
            let bar = Rect::from_center_size(row.center(), vec2(width, row.height()));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(bar));
            controls::group(&mut ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), SIDE),
                    across(rtl(ui)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        controls::mic(app, ui, false);
                        controls::camera(app, ui, false);
                        controls::chat(view, "Chat", ui);
                        controls::people(view, "People and lobby", ui);
                        if more::button(view, app, ui) {
                            sheet = toggle_share(view, app, sheet);
                        }
                        stay = !leave(ui);
                    },
                );
            });
        });
    if !stay {
        sheet = None;
    }
    share::remember(&ctx, sheet);
    stay
}

/// Shares the screen or stops it, for the header. Starting asks about sound first.
pub fn share_button(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    let sharing = app.share.is_sharing();
    let name = if sharing { "Stop share" } else { "Share" };
    let button = IconButton::new(Icon::Share, name)
        .place(Place::Corner)
        .selected(sharing);
    if button.show(ui).clicked() {
        let ctx = ui.ctx().clone();
        let sheet = share::current(view, app, &ctx);
        let sheet = toggle_share(view, app, sheet);
        share::remember(&ctx, sheet);
    }
}

/// Stops the share, or opens the sheet that starts one. Returns the sheet to keep.
fn toggle_share(
    view: &mut CallView,
    app: &mut VeilApp,
    sheet: Option<share::Sheet>,
) -> Option<share::Sheet> {
    if app.share.is_sharing() {
        app.share.stop();
        view.notify("Screen sharing stopped.");
        return sheet;
    }
    sheet.or(Some(share::Sheet::Asking { with_sound: false }))
}

/// Leave, with only its icon. True when pressed.
///
/// shortcut: the shared icon button has no red style; use it here once it has one.
fn leave(ui: &mut egui::Ui) -> bool {
    let name = "Leave";
    let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let (rest, hovered, pressed): (Color32, _, _) =
        (theme::DANGER, theme::DANGER_HOVER, theme::DANGER_PRESSED);
    let fill = fill_for(&response, rest, hovered, pressed);
    ui.painter().rect_filled(rect, R_SM, fill);
    Icon::Leave.paint(ui.painter(), rect.center(), 20.0, ON_FILL);
    focus_ring(ui, &response, rect, R_SM);
    response.on_hover_text(name).clicked()
}

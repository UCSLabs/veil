//! The phone call: one quiet line at the top, the stage and what sits on it. The bar is
//! `call_bar.rs`, the options sheet `more.rs`, the open panel `panel.rs`, and the notes over the
//! stage are the desktop's own (`screens/call/notes.rs`).
//!
//! Invariants:
//! - The header says the same as the desktop's (VEIL-04), with Share and Flip at its end.
//! - Trouble with the connection shows above an open panel too, which covers the stage.

use super::{call_bar, focus, invite, waiting};
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::parts::icon_button::{IconButton, Place};
use crate::parts::layout::{across, bar, column, rtl};
use crate::parts::{overlay, text};
use crate::screens::call::{CallView, View, notes};
use crate::screens::{bento, call_top, panels::Panel};
use crate::theme::{LINK, PAGE, S1, S2, S3, S4, S12, Type};
use eframe::egui::{self, Frame, Margin, Sense, vec2};
use std::time::Instant;

/// The header's row: a phone target with a little air.
const HEADER: f32 = 52.0;
/// The button or message box at the foot of a panel, with the space round it.
const PANEL_FOOT: f32 = 52.0 + 2.0 * S3;

pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
    let now = Instant::now();
    let mut stay = !super::leave::confirmed_for(ui, &view.call);
    crate::handover_ui::show(view, ui);
    egui::Panel::top("mobile-call-bar")
        .show_separator_line(false)
        .frame(Frame::new().fill(PAGE).inner_margin(Margin {
            top: S2 as i8,
            ..Margin::symmetric(S4 as i8, 0)
        }))
        .show(ui, |ui| header(view, app, ui, now));
    if !call_bar::show(view, app, ui) {
        stay = false;
    }
    // The middle's panel would forget the reading direction.
    let mirrored = rtl(ui);
    egui::CentralPanel::default()
        .frame(Frame::new().fill(PAGE))
        .show(ui, |ui| {
            ui.with_layout(column(mirrored), |ui| middle(view, app, ui, now));
        });
    if view.panel == Some(Panel::Chat) {
        view.call.unread = 0;
    }
    stay
}

/// The open panel, or the stage with the Invite sheet over it.
fn middle(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui, now: Instant) {
    if let Some(panel) = view.panel {
        let floor = ui.max_rect().bottom();
        ui.spacing_mut().item_spacing.y = S2;
        Frame::new()
            .inner_margin(Margin::symmetric(S3 as i8, S2 as i8))
            .show(ui, |ui| {
                standing(view, ui);
                super::panel::show(view, app, ui, panel);
            });
        // Admitting and removing are done from a panel, so it says what came of them, above the
        // button at its foot.
        notes::news(view, ui, floor - PANEL_FOOT, now);
        return;
    }
    if view.mobile_invite && view.call.is_host {
        let sheet = |ui: &mut egui::Ui| invite::invitation(view, ui);
        view.mobile_invite =
            overlay::overlay(ui, "invite", "Invite", "Done", overlay::DIALOG, sheet);
    }
    stage(view, app, ui, now);
}

fn header(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui, now: Instant) {
    bar(ui, HEADER, |ui| {
        // Two buttons at the end, each 44 wide.
        let ends = 2.0 * 44.0 + 2.0 * S2;
        let room = ui.available_width() - ends;
        call_top::facts(view, ui, now, room);
        ui.with_layout(across(!rtl(ui)), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            let turn = IconButton::new(Icon::Refresh, "Flip").place(Place::Corner);
            if turn.show(ui).clicked() {
                flip(app);
            }
            call_bar::share_button(view, app, ui);
        });
    });
}

/// Where the connection stands, in a line of its own.
fn standing(view: &CallView, ui: &mut egui::Ui) {
    if let Some(line) = notes::standing(&view.call) {
        ui.with_layout(across(rtl(ui)), |ui| {
            ui.add(egui::Spinner::new().size(18.0).color(LINK));
            text::muted(ui, line, Type::Secondary);
        });
    }
}

fn stage(view: &mut CallView, app: &VeilApp, ui: &mut egui::Ui, now: Instant) {
    let size = ui.available_size();
    let (area, _) = ui.allocate_exact_size(vec2(size.x, size.y.max(1.0)), Sense::hover());
    let inset = area.shrink2(vec2(S4, S1));
    let focused = view.view == View::Focus && !view.sharing(app);
    let alone = view.call.participants.iter().all(|person| person.is_you);
    if alone {
        waiting::show(view, app, ui, inset);
    } else if focused {
        focus::show(view, app, ui, area);
    } else {
        bento::show(view, app, ui, inset, false);
    }
    if view.stats {
        view.show_stats(app, ui, area);
    }
    // In Focus the speaker's name is at the top, so the notes go under it.
    let down = if focused && !alone { S12 } else { S3 };
    notes::show(view, ui, area, down, !alone);
    notes::news(view, ui, area.bottom(), now);
}

pub fn flip(app: &mut VeilApp) {
    app.devices = crate::devices::DeviceLists::load();
    let current = app.media.choice().camera.as_deref();
    let cameras = &app.devices.cameras;
    if !cameras.is_empty() {
        let index = current
            .and_then(|id| cameras.iter().position(|camera| camera.id == id))
            .unwrap_or(0);
        app.media
            .choose_camera(Some(cameras[(index + 1) % cameras.len()].id.clone()));
    }
}

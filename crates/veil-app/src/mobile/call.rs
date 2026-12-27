//! The phone call: the header, the stage and what sits on it. The control bar is
//! `call_bar.rs`, the options menu `more.rs`, the open panel `panel.rs`.

use super::{action, call_bar, focus, invite, sheet, waiting, widgets as w};
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::model::CallStatus;
use crate::screens::{
    call::{CallView, View},
    panels::Panel,
};
use crate::theme;
use crate::widgets::Tone;
use eframe::egui::{self, Align, Layout, Margin, Sense, vec2};
use std::time::Duration;

pub fn show(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
    let mut stay = !super::leave::confirmed(ui);
    egui::Panel::top("mobile-call-bar")
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(Margin {
            left: 16,
            right: 12,
            top: 8,
            bottom: 8,
        }))
        .show(ui, |ui| {
            crate::i18n::row(ui, Align::Center, |ui| {
                let width = (ui.available_width() - 168.0).max(1.0);
                ui.allocate_ui_with_layout(
                    vec2(width, 48.0),
                    Layout::top_down(crate::i18n::text_align()),
                    |ui| {
                        ui.set_min_width(width);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        w::label(ui, crate::i18n::tr("Veil call"), 20.0, true, theme::TEXT);
                        let status = crate::i18n::tr(match view.call.status {
                            CallStatus::Connecting => "Connecting…",
                            CallStatus::Lobby => "Waiting for host",
                            CallStatus::Reconnecting => "Reconnecting…",
                            _ => "Encrypted",
                        });
                        w::label(ui, status, 12.0, false, theme::MUTED);
                    },
                );
                let people = w::icon(
                    ui,
                    Icon::People,
                    crate::i18n::tr("People and lobby"),
                    view.panel == Some(Panel::People),
                );
                w::badge(ui, &people, view.call.lobby.len());
                if people.clicked() {
                    view.panel = if view.panel == Some(Panel::People) {
                        None
                    } else {
                        Some(Panel::People)
                    };
                }
                let chat = w::icon(
                    ui,
                    Icon::Chat,
                    crate::i18n::tr("Chat"),
                    view.panel == Some(Panel::Chat),
                );
                w::badge(ui, &chat, view.call.unread);
                if chat.clicked() {
                    view.panel = if view.panel == Some(Panel::Chat) {
                        None
                    } else {
                        Some(Panel::Chat)
                    };
                }
                super::more::button(view, app, ui);
            });
        });
    if !call_bar::show(view, app, ui) {
        stay = false;
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(12))
        .show(ui, |ui| {
            if let Some(panel) = view.panel {
                super::panel::show(view, app, ui, panel);
                return;
            }
            if view.mobile_invite && view.call.is_host {
                let ctx = ui.ctx().clone();
                view.mobile_invite =
                    sheet::show(&ctx, "invite-sheet", crate::i18n::tr("Invite"), |ui| {
                        invite::invitation(view, ui);
                    });
            }
            if !view.call.lobby.is_empty() {
                let waiting_label =
                    crate::i18n::plural("{n} waiting|{n} waiting", view.call.lobby.len());
                if action(ui, Some(Icon::People), &waiting_label, Tone::Primary) {
                    view.panel = Some(Panel::People);
                }
                ui.add_space(8.0);
            }
            if let Some((message, at)) = &view.notice
                && at.elapsed() < Duration::from_secs(3)
            {
                w::label(ui, message, 13.0, false, w::ON_SELECTED);
            }
            stage(view, app, ui);
        });
    if view.panel == Some(Panel::Chat) {
        view.call.unread = 0;
    }
    stay
}

fn stage(view: &mut CallView, app: &VeilApp, ui: &mut egui::Ui) {
    let size = ui.available_size();
    let (area, _) = ui.allocate_exact_size(vec2(size.x, size.y.max(1.0)), Sense::hover());
    if view.call.participants.iter().all(|person| person.is_you) {
        waiting::show(view, app, ui, area);
    } else {
        if view.view == View::Focus && !view.sharing(app) {
            focus::show(view, app, ui, area);
        } else {
            crate::screens::bento::show(view, app, ui, area, false);
        }
    }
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

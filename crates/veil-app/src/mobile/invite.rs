//! The phone's Invite sheet for a host: the QR code, the full link for a guest the short one cannot
//! reach, how long links work, whether guests can reach the call, and Copy link in reach of a
//! thumb.
//!
//! Invariant: Copy link never scrolls away. On a small screen what is above it scrolls.

use super::waiting;
use crate::icons::Icon;
use crate::parts::button::{Button, centred_link};
use crate::parts::layout::{column, rtl};
use crate::parts::row::inset_group;
use crate::parts::text;
use crate::screens::call::CallView;
use crate::screens::{invite, joining};
use crate::theme::{MUTED, S3, Type};
use eframe::egui::{self, ScrollArea};

/// The QR code's widest side.
const SIDE: f32 = 280.0;
/// What the sheet needs besides the part that scrolls: its head, its margins and the button.
const AROUND: f32 = 220.0;

pub fn invitation(view: &mut CallView, ui: &mut egui::Ui) {
    let screen = ui.ctx().content_rect().height();
    let layout = column(rtl(ui));
    // The sheet remembers its last height; without this it could never grow.
    ui.set_max_height(screen);
    ui.with_layout(layout, |ui| {
        ui.spacing_mut().item_spacing.y = S3;
        if view.call.invite_full.is_empty() {
            joining::working(ui, "Preparing invite…", "");
            return;
        }
        ScrollArea::vertical()
            .id_salt("invite-sheet")
            .max_height((screen - AROUND).max(120.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.with_layout(layout, |ui| {
                    let side = SIDE.min(screen * 0.36);
                    crate::invite_qr::code(ui, &view.call.invite_full, side);
                    if view.call.invite != view.call.invite_full {
                        let full = centred_link(ui, "Copy full link");
                        if full.on_hover_text(invite::FULL_HINT).clicked() {
                            view.copy_full_invite(ui.ctx());
                        }
                    }
                    inset_group(ui, |ui| invite::until_end(view, ui, ""));
                    let life = invite::lifetime_text(&view.call, invite::now_unix());
                    text::centred(ui, &life, Type::Small, MUTED);
                    waiting::code(view, ui);
                    invite::way_in(ui, &view.call.way_in);
                });
            });
        let copy = Button::primary("Copy link")
            .icon(Icon::Copy)
            .hint(invite::COPY_HINT)
            .wide()
            .show(ui);
        if copy.clicked() {
            waiting::copy(view, ui.ctx());
        }
    });
}

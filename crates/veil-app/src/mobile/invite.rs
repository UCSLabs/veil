//! The phone's Invite sheet for a host: the QR code, the full link for a guest the short one cannot
//! reach, how long links work, whether guests can reach the call, and Copy link in reach of a
//! thumb.
//!
//! Invariant: Copy link, and the warning that guests may not reach the call, never scroll away. On
//! a small screen what is above them scrolls.

use super::waiting;
use crate::parts::button::centred_link;
use crate::parts::layout::{column, rtl};
use crate::parts::row::inset_group;
use crate::parts::text;
use crate::screens::call::CallView;
use crate::screens::{invite, joining};
use crate::theme::{MUTED, S3, Type};
use eframe::egui::{self, ScrollArea};

/// The QR code's widest side.
const SIDE: f32 = 280.0;
/// What the sheet needs besides the part that scrolls and its foot: its head and its margins.
const AROUND: f32 = 168.0;
/// The foot's height before it has been measured once.
const FOOT_GUESS: f32 = 52.0;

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
        // The foot is as tall as its words and its button, which follow the text size.
        let foot_id = ui.scope_id().with("invite-foot");
        let foot: f32 = ui.data(|d| d.get_temp(foot_id)).unwrap_or(FOOT_GUESS);
        ScrollArea::vertical()
            .id_salt("invite-sheet")
            .max_height((screen - AROUND - foot).max(80.0))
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
                });
            });
        let top = ui.next_widget_position().y;
        invite::way_in(ui, &view.call.way_in);
        let copy = invite::copy_button(&view.call, "Copy link").wide().show(ui);
        if copy.clicked() {
            waiting::copy(view, ui.ctx());
        }
        let measured = copy.rect.bottom() - top;
        if (measured - foot).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(foot_id, measured));
            ui.ctx().request_repaint();
        }
    });
}

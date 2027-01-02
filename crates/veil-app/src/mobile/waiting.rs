//! The phone's call stage while nobody else has joined: your own picture, and under it either
//! where joining stands (`screens/joining.rs`) or, for a host, the invite.
//! Few words; the detail lives in tooltips and in the Invite sheet (`invite.rs`).

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::model::CallStatus;
use crate::parts::button::{Button, pair};
use crate::parts::text;
use crate::screens::call::CallView;
use crate::screens::{bento, invite, joining};
use crate::theme::{S2, TEXT, Type};
use eframe::egui::{self, Rect};

pub(super) fn show(view: &mut CallView, app: &VeilApp, ui: &mut egui::Ui, area: Rect) {
    if !view.call.is_host || view.call.status == CallStatus::Connecting {
        joining::stage(view, app, ui, area);
        return;
    }
    let you = view.call.participants.iter().find(|p| p.is_you).cloned();
    let video = you.as_ref().and_then(|you| bento::video(app, you));
    joining::with_picture(ui, area, you.as_ref(), video, |ui| host(view, ui));
}

fn host(view: &mut CallView, ui: &mut egui::Ui) {
    text::centred_heading(ui, "Waiting for others to join", Type::Dialog);
    // The open sheet has the same buttons.
    if view.mobile_invite {
        return;
    }
    if view.call.invite_full.is_empty() {
        joining::working(ui, "Preparing invite…", "");
        return;
    }
    invite::one_each(ui);
    ui.add_space(S2);
    let (qr, copied) = pair(
        ui,
        Button::secondary("QR code").icon(Icon::Qr),
        invite::copy_button(&view.call, "Copy link"),
    );
    if copied.clicked() {
        copy(view, ui.ctx());
    }
    if qr.clicked() {
        view.mobile_invite = true;
    }
    code(view, ui);
}

/// Puts the invite link on the clipboard and says so. It is the short one when there is one, as
/// on the desktop; the QR code always holds the full invitation.
pub(super) fn copy(view: &mut CallView, ctx: &egui::Context) {
    if view.call.invite.is_empty() {
        view.notify("The invite link is not ready yet.");
        return;
    }
    super::copy(ctx, &view.call.invite);
    view.notify("Invite copied");
}

/// The nearby code on one centred line, when nearby discovery is on.
pub(super) fn code(view: &CallView, ui: &mut egui::Ui) {
    if view.call.nearby_code.is_empty() {
        return;
    }
    let words = format!("Nearby code {code}", code = view.call.nearby_code);
    text::centred(ui, &words, Type::Button, TEXT)
        .on_hover_text("Nearby devices type this code to request the invite.");
}

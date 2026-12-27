//! What the call says over its stage: where the connection stands, who is waiting to come in,
//! and short news. Shared by the desktop and the phone.
//!
//! Invariants:
//! - Reconnecting keeps the call on screen, dimmed, under one line (STA-03).
//! - Someone waiting stays on screen until they are let in, turned away or gone, unless the
//!   People panel or the reminder is already asking about them.
//! - Someone removed earlier is never let in from here: People asks twice (`handover_ui.rs`).
//! - Notes float over the people and never move them.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Frame, Margin, Order, Pos2, Rect, Sense, Stroke, Ui, vec2};

use super::CallView;
use crate::i18n::{plural, tr, trf};
use crate::model::{Call, CallStatus};
use crate::parts::button::{Button, Size};
use crate::parts::layout::{across, rtl};
use crate::parts::{notice, text};
use crate::screens::joining;
use crate::screens::panels::Panel;
use crate::theme::{LINE, LINK, PAGE, R_SM, RAISED, S2, S3, S4, TEXT, Type};

/// How long a piece of news stays.
const NEWS: Duration = Duration::from_secs(3);

/// The line that says where the call stands, if there is something to wait for.
pub fn standing(call: &Call) -> Option<&'static str> {
    match call.status {
        CallStatus::Reconnecting => Some("Reconnecting to the host…"),
        _ => joining::line(call),
    }
}

/// Draws the notes over the stage in `area`, the first one `down` from its top. `joining` is
/// false where the stage itself says how joining goes, as the phone's does.
pub fn show(view: &mut CallView, ui: &Ui, area: Rect, down: f32, joining: bool) {
    let mut top = egui::pos2(area.center().x, area.top() + down);
    let room = area.width() - 2.0 * S4;
    let reconnecting = view.call.status == CallStatus::Reconnecting;
    if reconnecting {
        ui.painter().rect_filled(area, 0, PAGE.gamma_multiply(0.45));
    }
    if let Some(line) = standing(&view.call).filter(|_| joining || reconnecting) {
        let spinner = |ui: &mut Ui| {
            ui.add(egui::Spinner::new().size(18.0).color(LINK));
        };
        let line = |ui: &mut Ui| words(ui, tr(line), room - 60.0, None);
        let (rect, ()) = floating(ui, "standing", top, spinner, line);
        top.y = rect.bottom() + S2;
    }
    waiting(view, ui, top, room);
}

/// Someone waiting to come in, with the one thing to do about it.
fn waiting(view: &mut CallView, ui: &Ui, top: Pos2, room: f32) {
    let answered = view.panel == Some(Panel::People) || view.reminder.is_open();
    let Some(first) = view.call.lobby.first().filter(|_| !answered) else {
        return;
    };
    let id = first.id;
    let several = view.call.lobby.len() > 1;
    let removed = view.call.handover.removed_earlier.contains(&id);
    let admit = !several && !removed && view.call.can_moderate();
    let line = if several {
        plural("{n} waiting|{n} waiting", view.call.lobby.len())
    } else {
        trf("{name} is waiting", &[("name", &first.name)])
    };
    let safety = (admit && !first.safety.is_empty()).then(|| {
        trf(
            "Safety number: {safety}\nCompare it with them before letting them in.",
            &[("safety", &first.safety)],
        )
    });
    let said = |ui: &mut Ui| words(ui, &line, room - 140.0, safety.as_deref());
    let (_, pressed) = floating(ui, "waiting", top, said, |ui| {
        let button = if admit {
            Button::primary("Admit").hint("Lets them into the call. A new key epoch starts.")
        } else {
            Button::secondary("View").hint("People and the lobby")
        };
        button.size(Size::Compact).show(ui).clicked()
    });
    if pressed && admit {
        view.admit(id);
    } else if pressed {
        view.panel = Some(Panel::People);
    }
}

/// The latest news, for a few seconds, just above the bar. `floor` is the bottom of the stage.
pub fn news(view: &mut CallView, ui: &Ui, floor: f32, now: Instant) {
    let Some((message, at)) = &view.notice else {
        return;
    };
    if now.saturating_duration_since(*at) < NEWS {
        let above = ui.ctx().content_rect().bottom() - floor + S3;
        notice::toast(ui, "call", message, None, above);
    } else {
        view.notice = None;
    }
}

/// A raised box hanging from `top`, as wide as `first` and then `last` in reading order.
fn floating<R>(
    ui: &Ui,
    id: &str,
    top: Pos2,
    first: impl FnOnce(&mut Ui),
    last: impl FnOnce(&mut Ui) -> R,
) -> (Rect, R) {
    let shown = egui::Area::new(egui::Id::unique(("call-note", id)))
        // Over the people, under every menu and dialog.
        .order(Order::Middle)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(top)
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(RAISED)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(R_SM)
                .inner_margin(Margin::symmetric(S4 as i8, 4))
                .show(ui, |ui| {
                    // Always laid out from the left: a row from the right would take the whole
                    // window, as it cannot tell how wide it will be.
                    ui.with_layout(across(false), |ui| {
                        ui.spacing_mut().item_spacing.x = S3;
                        if rtl() {
                            let out = last(ui);
                            first(ui);
                            out
                        } else {
                            first(ui);
                            last(ui)
                        }
                    })
                    .inner
                })
                .inner
        });
    (shown.response.rect, shown.inner)
}

/// One line, cut at `room`, read out when it appears. `hint` is what it says when pointed at.
fn words(ui: &mut Ui, line: &str, room: f32, hint: Option<&str>) {
    let laid = text::line(ui, line, Type::Secondary, room);
    let size = vec2(laid.size().x, laid.size().y.max(36.0));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, line));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
    let cut = laid.elided.then_some(line);
    text::paint(ui, rect, laid, text::Place::Start, TEXT);
    if let Some(hint) = hint.or(cut) {
        crate::i18n::hover_text(response, hint);
    }
}

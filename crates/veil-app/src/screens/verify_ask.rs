//! Asking someone to verify, on screen: your ask while it waits, the notice when someone asks
//! you, and the comparison both people see once one accepts. Desktop and phone share it.
//!
//! Purpose: verifying in a call takes one tap to ask and one to accept. Both then see the
//! whole safety number, read it aloud to each other, and each taps Same number.
//!
//! Invariants:
//! - The notice is not a dialog: the call goes on underneath, and Not now is as easy as
//!   Accept.
//! - Same number is offered only when both devices show the same number. When they differ the
//!   comparison says so plainly and the only ways on are Close and Leave call.
//! - The number is shown whole, all twelve groups. Never a shortened code (`safety.rs`).
//! - Closing the comparison verifies nobody.

use eframe::egui::{
    self, Align, Align2, CornerRadius, Frame, Margin, Role, Sense, Stroke, Ui, WidgetInfo, vec2,
};

use crate::i18n::{hover_text, tr, trf};
use crate::icons::Icon;
use crate::model::verify_ask::Stage;
use crate::parts::button::{Button, Size, pair};
use crate::parts::layout::{Form, Lane, column, form, paint_tick, rtl};
use crate::parts::overlay::{self, overlay};
use crate::parts::person::avatar;
use crate::parts::text::{self, Place};
use crate::screens::call::CallView;
use crate::screens::panels::{over, short_name};
use crate::screens::security_panel::digits;
use crate::theme::{self, LINE, MUTED, R_MD, S1, S2, S3, S4, SPEAKING, SURFACE, Type};

const NOTICE_WIDTH: f32 = 400.0;
/// Below the call's top bar.
const NOTICE_TOP: f32 = 72.0;

/// Draws whatever the open ask needs, and says what came of it. Returns false when you chose
/// Leave call.
pub fn show(view: &mut CallView, ctx: &egui::Context) -> bool {
    if let Some(note) = view.call.verify_note.take() {
        view.notify(&note);
    }
    let Some(ask) = view.call.verify_ask.clone() else {
        return true;
    };
    match ask.stage {
        Stage::Asked => {
            waiting(view, ctx, &ask.name);
            true
        }
        Stage::Incoming { .. } => {
            notice(view, ctx, &ask.name);
            true
        }
        Stage::Comparing { same } => compare(view, ctx, ask.id, &ask.name, same),
    }
}

/// A card at the top of the call that is not a dialog: their picture, `title` and `detail`,
/// then `buttons`.
fn card<R>(
    ctx: &egui::Context,
    key: &str,
    name: &str,
    (title, detail): (&str, &str),
    buttons: impl FnOnce(&mut Ui) -> R,
) -> R {
    let width = NOTICE_WIDTH.min(ctx.content_rect().width() - 2.0 * S4);
    egui::Area::new(egui::Id::unique(("verify-ask", key)))
        .anchor(Align2::CENTER_TOP, vec2(0.0, NOTICE_TOP))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(R_MD))
                .inner_margin(Margin::same(S4 as i8))
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * S4);
                    ui.spacing_mut().item_spacing = vec2(S3, S4);
                    crate::i18n::row(ui, Align::Center, |ui| {
                        avatar(ui, 40.0, name, name.as_bytes());
                        ui.with_layout(column(rtl()), |ui| {
                            ui.spacing_mut().item_spacing.y = S1;
                            let line = text::label(ui, title, Type::Bar);
                            ctx.accesskit_node_builder(line.id, |node| {
                                node.set_live(egui::accesskit::Live::Polite);
                            });
                            if !detail.is_empty() {
                                text::muted(ui, detail, Type::Small);
                            }
                        });
                    });
                    buttons(ui)
                })
                .inner
        })
        .inner
}

fn notice(view: &mut CallView, ctx: &egui::Context, name: &str) {
    let title = trf("{name} wants to verify you", &[("name", &short_name(name))]);
    let detail = tr("You'll read one number aloud to each other.");
    let (later, accept) = card(ctx, "notice", name, (&title, detail), |ui| {
        pair(
            ui,
            Button::secondary("Not now").size(Size::Dialog),
            Button::primary("Accept").size(Size::Dialog),
        )
    });
    if later.clicked() {
        view.call.answer_verify(false);
    } else if accept.clicked() {
        view.call.answer_verify(true);
    }
}

/// Your ask, still waiting for them, with a way to stop waiting.
fn waiting(view: &mut CallView, ctx: &egui::Context, name: &str) {
    let title = trf(
        "Waiting for {name} to accept",
        &[("name", &short_name(name))],
    );
    let cancel = card(ctx, "waiting", name, (&title, ""), |ui| {
        Button::secondary("Cancel")
            .size(Size::Dialog)
            .wide()
            .show(ui)
    });
    if cancel.clicked() {
        view.call.cancel_verify();
    }
}

fn compare(view: &mut CallView, ctx: &egui::Context, id: u32, name: &str, same: bool) -> bool {
    let number = view
        .call
        .participants
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.safety.clone())
        .unwrap_or_default();
    let name = short_name(name);
    let title = trf("Verify {name}", &[("name", &name)]);
    let close = match form(ctx) {
        Form::Desktop => "Close (Esc)",
        Form::Phone => "Close",
    };
    let mut tapped = None;
    let mut leave = false;
    let ui = over(ctx, "verify-compare");
    let open = overlay(
        &ui,
        "verify-compare",
        &title,
        close,
        overlay::DIALOG,
        |ui| {
            ui.spacing_mut().item_spacing.y = S3;
            if same {
                tapped = read_aloud(ui, &name, &number);
            } else {
                (leave, tapped) = differ(ui, &name);
            }
        },
    );
    if leave {
        view.call.cancel_verify();
        return false;
    }
    match tapped {
        Some(matches) if same => {
            if let Some(note) = view.call.confirm_verify(matches) {
                view.notify(&note);
            }
        }
        Some(_) => view.call.cancel_verify(),
        None if !open => view.call.cancel_verify(),
        None => {}
    }
    true
}

/// Both devices show one number. Returns whether it was the same once read aloud.
fn read_aloud(ui: &mut Ui, name: &str, number: &str) -> Option<bool> {
    let read = trf(
        "Read it aloud to each other, slowly. If nobody is in the middle, {name} sees exactly this.",
        &[("name", name)],
    );
    text::centred(ui, &read, Type::Secondary, MUTED);
    digits(ui, number, Type::Panel);
    let agree = trf("{name}'s Veil shows the same number", &[("name", name)]);
    hover_text(
        ticked(ui, &agree),
        tr(
            "Both devices agree. Someone in the middle could fake this line, so read the number aloud too.",
        ),
    );
    text::centred(
        ui,
        "Only tap Same number once you have heard every group.",
        Type::Small,
        MUTED,
    );
    ui.add_space(S1);
    let (no, yes) = pair(
        ui,
        Button::secondary("Not the same"),
        Button::primary("Same number"),
    );
    if yes.clicked() {
        Some(true)
    } else {
        no.clicked().then_some(false)
    }
}

/// The devices show different numbers. Returns whether Leave call was pressed, and Close as an
/// answer that verifies nobody.
fn differ(ui: &mut Ui, name: &str) -> (bool, Option<bool>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    Icon::Warn.paint(ui.painter(), rect.center(), 32.0, theme::DANGER_TEXT);
    text::centred_heading(ui, "These numbers don't match", Type::Dialog);
    let why = trf(
        "{name}'s Veil shows a different number, so someone may be in the middle. Nobody was marked verified.",
        &[("name", name)],
    );
    text::centred(ui, &why, Type::Secondary, MUTED);
    ui.add_space(S1);
    let (out, close) = pair(ui, Button::danger("Leave call"), Button::primary("Close"));
    (out.clicked(), close.clicked().then_some(false))
}

/// A line in the middle with a green tick before it.
fn ticked(ui: &mut Ui, line: &str) -> egui::Response {
    let width = ui.available_width();
    let mark = 14.0 + S2;
    let words = text::wrapped(ui, line, Type::Secondary, width - mark);
    let size = words.size();
    let (rect, response) = ui.allocate_exact_size(vec2(width, size.y), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, line));
    let middle = egui::Rect::from_center_size(rect.center(), vec2(size.x + mark, size.y));
    let mut lane = Lane::new(middle, 0.0);
    paint_tick(ui.painter(), lane.start(14.0).center(), SPEAKING);
    lane.start(S2);
    text::paint(ui, lane.rest(), words, Place::Start, SPEAKING);
    response
}

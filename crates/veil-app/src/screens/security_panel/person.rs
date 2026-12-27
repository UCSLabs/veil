//! One person in the Security panel: their row, and the ways to check them under it when they
//! are open. `security_panel.rs` acts on what was chosen.

use eframe::egui::{
    Align, Color32, CornerRadius, Frame, Rect, Response, Role, Sense, Ui, WidgetInfo, vec2,
};
use veil_security::safety::{CodeCheck, PASTE_LIMIT, check_code, share_code};

use super::{Status, Step, Verifying, connection_hint, digits, paste_message, said};
use crate::i18n::{hover_text, tr, trf};
use crate::icons::Icon;
use crate::model::Participant;
use crate::parts::button::{Button, Size, link};
use crate::parts::field::Field;
use crate::parts::layout::{Lane, column, fill_for, focus_ring_inside, form, paint_tick, rtl};
use crate::parts::person::paint_avatar;
use crate::parts::text::{self, Place};
use crate::screens::panels::short_name;
use crate::theme::{self, MUTED, R_MD, S1, S2, S3, TEXT, TILE, Type};

/// Draws `person`, open when `state` is given. Returns whether their row was pressed, and what
/// was done in their section.
pub fn show(
    ui: &mut Ui,
    person: &Participant,
    me: &str,
    demo: bool,
    state: Option<&mut Verifying>,
) -> (bool, Option<Step>) {
    let fill = if state.is_some() {
        TILE
    } else {
        Color32::TRANSPARENT
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(R_MD))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let pressed = row(ui, person, state.is_some()).clicked();
            let step = state.and_then(|state| details(ui, person, me, demo, state));
            (pressed, step)
        })
        .inner
}

/// Avatar, name and status. Press to open or close their section.
fn row(ui: &mut Ui, person: &Participant, open: bool) -> Response {
    let status = Status::of(person.verified, &person.safety);
    let can_open = status != Status::Connecting;
    let sense = if can_open {
        Sense::click()
    } else {
        Sense::hover()
    };
    let picture = form(ui.ctx()).pick(32.0, 40.0);
    let width = ui.available_width();
    let end = text::line(ui, status.label(), Type::Small, width / 2.0);
    let verified = status == Status::Verified;
    let mark = if verified { 14.0 + S1 } else { 0.0 };
    let arrow = 12.0 + S2;
    let room = width - 2.0 * S3 - picture - S3 - S2 - end.size().x - mark - arrow;
    // Wrapped, so the key after a shared name is never cut off.
    let words = text::wrapped(ui, &person.name, Type::Body, room);
    let least = form(ui.ctx()).pick(56.0, 60.0);
    let height = least.max(words.size().y + 2.0 * S2);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let label = format!("{}: {}", person.name, status.label());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, can_open, &label));
    if can_open {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    }
    let hint = connection_hint(person.path);
    if !ui.is_rect_visible(rect) {
        return hover_text(response, hint);
    }
    if can_open {
        let clear = Color32::TRANSPARENT;
        let fill = fill_for(&response, clear, theme::RAISED_HOVER, theme::RAISED_PRESSED);
        ui.painter().rect_filled(rect, R_MD, fill);
    }
    let mut lane = Lane::new(rect, S3);
    let at = lane.start(picture).center();
    paint_avatar(ui, at, picture, &person.name, &person.id.to_le_bytes());
    lane.start(S3);
    let at = lane.end(12.0).center();
    if can_open {
        crate::widgets::chevron(ui.painter(), at, open, MUTED);
    }
    lane.end(S2);
    let colour = if verified { theme::SPEAKING } else { MUTED };
    let at = lane.end(end.size().x);
    text::paint(ui, at, end, Place::End, colour);
    if verified {
        lane.end(S1);
        paint_tick(ui.painter(), lane.end(14.0).center(), colour);
    }
    lane.end(S2);
    text::paint(ui, lane.rest(), words, Place::Start, TEXT);
    focus_ring_inside(ui, &response, rect, R_MD);
    hover_text(response, hint)
}

/// The open person's section.
fn details(
    ui: &mut Ui,
    person: &Participant,
    me: &str,
    demo: bool,
    state: &mut Verifying,
) -> Option<Step> {
    let pad = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), S2));
    ui.allocate_rect(pad, Sense::hover());
    let margin = eframe::egui::Margin {
        left: S3 as i8,
        right: S3 as i8,
        top: 0,
        bottom: S3 as i8,
    };
    Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.with_layout(column(rtl()), |ui| {
                ui.spacing_mut().item_spacing.y = S2;
                if person.verified {
                    let forget = Button::secondary("Forget")
                        .size(Size::Dialog)
                        .wide()
                        .hint("Stop treating this device as verified.");
                    return forget.show(ui).clicked().then_some(Step::Forgot);
                }
                if state.by_hand {
                    return by_hand(ui, person, state);
                }
                let name = short_name(&person.name);
                let ask = trf("Ask {name} to verify", &[("name", &name)]);
                let ask = Button::primary(&ask)
                    .icon(Icon::Shield)
                    .size(Size::Dialog)
                    .wide()
                    .hint("You both read one number aloud, and each confirms it.");
                if ask.show(ui).clicked() {
                    return Some(Step::Ask);
                }
                by_paste(ui, person, &name, me, demo, state)
            })
            .inner
        })
        .inner
}

/// The message "Copy my code" copies: who it is from and for, then the code. The names only
/// help people keep track; Veil checks the code alone.
pub fn share_message(me: &str, them: &str, code: &str) -> String {
    format!("Veil code from {me} for {them}. Paste it into Veil to check.\n{code}")
}

/// The other way: swap messages through another app, and Veil compares the codes in them.
fn by_paste(
    ui: &mut Ui,
    person: &Participant,
    name: &str,
    me: &str,
    demo: bool,
    state: &mut Verifying,
) -> Option<Step> {
    let mut step = None;
    ui.add_space(S2);
    let swap = trf("Swap codes with {name}", &[("name", name)]);
    text::label(ui, &swap, Type::Button);
    hover_text(
        text::muted(
            ui,
            "Use an app you already trust, not this call's chat.",
            Type::Small,
        ),
        tr("Someone between you could change a code sent through this call."),
    );
    let copy = Button::secondary("Copy my code").icon(Icon::Copy);
    if copy.size(Size::Dialog).wide().show(ui).clicked() {
        let code = share_code(&person.safety, person.side);
        ui.ctx()
            .copy_text(share_message(&short_name(me), name, &code));
        step = Some(Step::Copied);
    }
    let hint = trf("Paste {name}'s message", &[("name", name)]);
    Field::new(&mut state.pasted, &hint)
        .hint(&hint)
        .limit(PASTE_LIMIT)
        .show(ui);
    if !state.pasted.trim().is_empty() {
        let check = check_code(&person.safety, person.side, &state.pasted);
        if check == CodeCheck::Match {
            step = Some(Step::Confirmed);
        }
        if let Some((text, detail, colour)) = paste_message(check) {
            let line = said(ui, text, colour);
            if check == CodeCheck::Different {
                // Someone may be listening: too much to leave in a tooltip.
                text::coloured(ui, detail, Type::Small, colour);
            } else {
                hover_text(line, detail);
            }
        }
    }
    crate::i18n::wrapped_row(ui, Align::Center, |ui| {
        let by_hand = hover_text(
            link(ui, "Compare by hand"),
            tr("Read the full number together, in person or by phone."),
        );
        if by_hand.clicked() {
            state.by_hand = true;
        }
        if demo
            && hover_text(
                link(ui, "Fill demo code"),
                tr("Pretends the other person sent you their code."),
            )
            .clicked()
        {
            state.pasted = share_code(&person.safety, person.side.other());
        }
    });
    step
}

/// The fallback: read all 60 digits together.
fn by_hand(ui: &mut Ui, person: &Participant, state: &mut Verifying) -> Option<Step> {
    text::muted(
        ui,
        "Read this together, in person or by phone.",
        Type::Small,
    );
    digits(ui, &person.safety, Type::Dialog);
    let matched = Button::secondary("They match")
        .size(Size::Dialog)
        .wide()
        .hint("Remembers this device for future calls.")
        .show(ui);
    if link(ui, "Swap codes instead").clicked() {
        state.by_hand = false;
    }
    matched.clicked().then_some(Step::Confirmed)
}

//! The Chat side panel: who can read it, the messages with the reactions on them, and the
//! message box (`chat_panel/composer.rs`). Desktop and phone share it.
//!
//! Invariants:
//! - In a demo call, chat says it is not real.
//! - In a real call, chat and reactions are sealed on this device and sent to everyone.
//! - Only messages with an id (from 0.1.12 on) offer reactions; clicking one opens the quick
//!   reactions, and clicking a reaction under it adds or takes back yours.
//! - Every message can be selected with the mouse and copied. A drag selects, a click reacts.
//! - Pop-ups here open nothing of their own (see `parts::menu`).
//! - Emoji buttons are egui's own, because only `emoji_text` draws emoji in colour.

use std::time::Instant;

use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{self, Color32, Id, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2};

use crate::chat::{Message, QUICK_REACTIONS, Reaction, Reactor};
use crate::emoji_text;
use crate::model::clock;
use crate::parts::layout::{Lane, across, fill_for, focus_ring, form, rtl};
use crate::parts::person::paint_avatar;
use crate::parts::text::{self, Place};
use crate::screens::call::CallView;
use crate::screens::panels::with_foot;
use crate::theme::{self, MUTED, R_MD, S1, S2, S3, S4, TEXT, Type};

mod composer;

const PICTURE: f32 = 28.0;
/// The accent, thinned: your own words and reactions.
fn mine_tint() -> Color32 {
    theme::ACCENT.gamma_multiply(0.35)
}

/// How much of the line one of your messages may take.
const MINE: f32 = 0.78;

pub fn show(view: &mut CallView, ui: &mut Ui, now: Instant) {
    if view.call.demo {
        text::coloured(ui, "Demo: messages stay here.", Type::Small, theme::WARN);
    } else {
        text::muted(
                ui,
                "Only people in this call. Not kept after it ends.",
                Type::Small,
            ).on_hover_text("Sent to everyone in the call, encrypted on your device. Relays and forwarders cannot read it. Not kept after the call.");
    }
    ui.add_space(S3);
    let mut react = None;
    with_foot(
        ui,
        "chat",
        true,
        view,
        |ui, view| {
            if view.call.chat.is_empty() {
                ui.add_space(ui.available_height() * 0.4);
                text::centred(ui, "No messages yet.", Type::Secondary, MUTED);
            }
            ui.spacing_mut().item_spacing.y = S4;
            for message in &view.call.chat {
                react = row(ui, message).or(react.take());
            }
        },
        |ui, view| composer::show(view, ui, now),
    );
    if let Some((id, emoji)) = react {
        view.call.react(id, &emoji);
    }
}

/// One message with its reactions. Returns the reaction you chose, if any.
fn row(ui: &mut Ui, message: &Message) -> Option<(u64, String)> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = S1;
        if message.mine {
            mine(ui, message)
        } else {
            theirs(ui, message)
        }
    })
    .inner
}

/// Someone else's: their picture, their name and the time, and the words beneath.
fn theirs(ui: &mut Ui, message: &Message) -> Option<(u64, String)> {
    let width = ui.available_width();
    let indent = PICTURE + S3;
    let time = clock(message.at);
    let time_width = text::line(ui, &time, Type::Small, width).size().x;
    let name = text::wrapped(
        ui,
        &message.from,
        Type::Button,
        width - indent - time_width - S2,
    );
    let size = vec2(width, PICTURE.max(name.size().y));
    let (rect, head) = ui.allocate_exact_size(size, Sense::hover());
    let spoken = format!("{} · {time}", message.from);
    head.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
    let mut lane = Lane::new(ui, rect, 0.0);
    let at = lane.start(PICTURE).center();
    paint_avatar(ui, at, PICTURE, &message.from, &message.person.to_le_bytes());
    lane.start(S3);
    let at = lane.start(name.size().x);
    text::paint(ui, at, name, Place::Start, TEXT);
    lane.start(S2);
    let time = text::line(ui, &time, Type::Small, time_width + 1.0);
    text::paint(ui, lane.rest(), time, Place::Start, MUTED);
    block(ui, message, indent, width - indent, false)
}

/// Yours: at the end of the line, on a tint.
fn mine(ui: &mut Ui, message: &Message) -> Option<(u64, String)> {
    let width = ui.available_width();
    let meta = format!("{} · {}", "You", clock(message.at));
    let words = text::line(ui, &meta, Type::Small, width);
    let (rect, head) = ui.allocate_exact_size(vec2(width, words.size().y), Sense::hover());
    head.widget_info(|| WidgetInfo::labeled(Role::Label, true, &meta));
    text::paint(ui, rect, words, Place::End, MUTED);
    block(ui, message, 0.0, width * MINE, true)
}

/// The words, `indent` in from the start or, for yours, at the end, with the reactions under
/// them. Pressing the words opens the quick reactions, and dragging
/// over them selects them.
fn block(
    ui: &mut Ui,
    message: &Message,
    indent: f32,
    most: f32,
    mine: bool,
) -> Option<(u64, String)> {
    let pad = if mine { S3 } else { 0.0 };
    let size = text::font(ui, Type::Body).size;
    let mut job = emoji_text::job(&message.text, size, TEXT);
    job.wrap.max_width = (most - 2.0 * pad).max(1.0);
    let words = ui.painter().layout_job(job);
    let size = words.size() + vec2(2.0 * pad, 2.0 * pad);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    let mut lane = Lane::new(ui, line, 0.0);
    let at = if mine {
        lane.end(size.x)
    } else {
        lane.start(indent);
        lane.start(size.x)
    };
    let key = Id::unique(("veil-chat", message.id, message.at, message.mine)).with(&message.text);
    let mut sense = if message.id.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    // A finger's drag scrolls instead, as on egui's own labels.
    if !ui.input(|i| i.any_touches()) {
        sense |= Sense::DRAG;
    }
    let said = ui.interact(at, key, sense);
    let role = if message.id.is_some() {
        Role::Button
    } else {
        Role::Label
    };
    said.widget_info(|| WidgetInfo::labeled(role, true, &message.text));
    if mine {
        ui.painter().rect_filled(at, R_MD, mine_tint());
    }
    let corner = at.min + vec2(pad, pad);
    LabelSelectionState::label_text_selection(ui, &said, corner, words, TEXT, Stroke::NONE);
    focus_ring(ui, &said, at, R_MD);
    let id = message.id?;
    let said = said.on_hover_text("Click to react");
    let mut chosen = quick_reactions(&said).map(|emoji| (id, emoji.to_string()));
    if !message.reactions.is_empty() {
        chosen = reactions(ui, message, indent, mine)
            .map(|emoji| (id, emoji))
            .or(chosen);
    }
    chosen
}

/// The reactions under a message. Returns the one you pressed.
fn reactions(ui: &mut Ui, message: &Message, indent: f32, mine: bool) -> Option<String> {
    let layout = across(mine != rtl(ui));
    let mut chosen = None;
    let height = form(ui.ctx()).pick(28.0, 44.0);
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, layout.with_main_wrap(true), |ui| {
        ui.spacing_mut().item_spacing = vec2(S1, S1);
        ui.spacing_mut().interact_size.y = height;
        if !mine {
            ui.add_space(indent);
        }
        for reaction in &message.reactions {
            if chip(ui, reaction, height).clicked() {
                chosen = Some(reaction.emoji.clone());
            }
        }
    });
    chosen
}

/// The quick reactions, opened by pressing a message.
fn quick_reactions(said: &Response) -> Option<&'static str> {
    let mut chosen = None;
    egui::Popup::from_toggle_button_response(said)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .align(egui::RectAlign::TOP)
        .gap(S1)
        .frame(popup_frame())
        .show(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for emoji in QUICK_REACTIONS {
                    if emoji_button(ui, emoji).clicked() {
                        chosen = Some(emoji);
                    }
                }
            });
        });
    chosen
}

/// One emoji to choose.
fn emoji_button(ui: &mut Ui, emoji: &str) -> Response {
    let form = form(ui.ctx());
    let words = emoji_text::job(emoji, Type::Dialog.size(), Color32::PLACEHOLDER);
    let side = form.pick(32.0, 44.0);
    ui.add_sized([side, side], egui::Button::new(words).frame(false))
}

/// A reaction under a message: the emoji and how many chose it, highlighted if you did,
/// with who chose it on hover.
fn chip(ui: &mut Ui, reaction: &Reaction, height: f32) -> Response {
    let font = text::font(ui, Type::Small).size;
    let label = format!("{} {}", reaction.emoji, reaction.by.len());
    let words = ui.painter().layout_job(emoji_text::job(&label, font, TEXT));
    let names: Vec<&str> = reaction
        .by
        .iter()
        .map(|(who, name)| {
            if *who == Reactor::You {
                "You"
            } else {
                name.as_str()
            }
        })
        .collect();
    let size = vec2(words.size().x + 2.0 * S2, height.max(words.size().y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let yours = reaction.includes_you();
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, yours, &label));
    let drawn = vec2(size.x, (words.size().y + S2).max(24.0));
    let pill = Rect::from_center_size(rect.center(), drawn);
    let fill = if yours { mine_tint() } else { theme::RAISED };
    ui.painter().rect_filled(
        pill,
        R_MD,
        fill_for(&response, fill, theme::RAISED_HOVER, fill),
    );
    let at = pill.center() - words.size() / 2.0;
    ui.painter().galley(at, words, TEXT);
    focus_ring(ui, &response, pill, R_MD);
    response.on_hover_text(names.join(", "))
}

/// The frame around chat's own pop-ups: the quick reactions and the emoji.
fn popup_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(R_MD)
        .inner_margin(egui::Margin::same(8))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

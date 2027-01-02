//! The message box: the words you are writing, the emoji button inside it, and Send.
//!
//! Purpose: `parts::field` draws plain text only, and a message shows its emoji in colour while
//! it is written, so this box lays its text out itself. It looks and behaves like that part.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{
    self, Align2, Frame, Key, Margin, Rect, Response, Role, Sense, Stroke, StrokeKind, TextEdit,
    Ui, UiBuilder, WidgetInfo, vec2,
};

use super::emoji_button;
use crate::chat::PICKER;
use crate::emoji_text;
use crate::icons::Icon;
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{Form, Lane, across, fill_for, focus_ring, form, rtl};
use crate::parts::text;
use crate::screens::call::CallView;
use crate::screens::call_menus;
use crate::theme::{self, LINE, MUTED, ON_FILL, R_SM, RAISED, S1, S2, S3, TEXT, Type};
use veil_call::app_msg::MAX_CHAT_CHARS;

pub fn show(view: &mut CallView, ui: &mut Ui, now: Instant) {
    let width = ui.available_width();
    let (top, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter()
        .hline(top.x_range(), top.center().y, Stroke::new(1.0, LINE));
    ui.add_space(S1);
    let line = text::line(ui, "Ag", Type::Body, f32::INFINITY).size().y;
    let height = form(ui.ctx()).pick(48.0, 52.0).max(line + 2.0 * S3);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut lane = Lane::new(ui, rect, 0.0);
    let send_at = lane.end(height);
    lane.end(S2);
    let around = lane.rest();

    ui.painter().rect_filled(around, R_SM, RAISED);
    let mut lane = Lane::new(ui, around, S1);
    let emoji_at = lane.end(form(ui.ctx()).target());
    lane.end(S1);
    lane.start(S3 - S1);
    // Pressing the box around the words is pressing the field. The box comes before the field, so
    // the field is on top and keeps its own clicks. `Sense::CLICK` takes no keyboard focus.
    let mut before_emoji = Lane::new(ui, around, 0.0);
    before_emoji.end(emoji_at.width() + S2);
    let edge = ui.interact(
        before_emoji.rest(),
        ui.scope_id().with("around"),
        Sense::CLICK,
    );
    let field = draft(view, ui, lane.rest(), line);
    if edge.clicked() {
        field.request_focus();
    }
    if field.has_focus() {
        let stroke = Stroke::new(2.0, theme::LINK);
        ui.painter()
            .rect_stroke(around, R_SM, stroke, StrokeKind::Inside);
    }
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

    let layout = across(rtl(ui));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(emoji_at).layout(layout));
    let emoji = IconButton::new(Icon::Emoji, "Emoji").show(&mut inside);
    if let Some(picked) = picker(&emoji) {
        if view.draft.chars().count() < MAX_CHAT_CHARS {
            view.draft.push_str(picked);
        }
        field.request_focus();
    }
    if send_button(ui, send_at).clicked() || entered {
        view.call.send(&view.draft, now);
        view.draft.clear();
        field.request_focus();
    }
}

/// The words being written, in the middle line of `room`.
fn draft(view: &mut CallView, ui: &mut Ui, room: Rect, line: f32) -> Response {
    let place = Rect::from_center_size(room.center(), vec2(room.width(), line));
    let font = theme::chat_font(ui);
    let hint = "Type a message";
    let shown = egui::RichText::new(hint).font(font.clone()).color(MUTED);
    let align = if rtl(ui) {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    let mut layouter = lay_out;
    let edit = TextEdit::singleline(&mut view.draft)
        .hint_text(shown)
        .font(font)
        .layouter(&mut layouter)
        .align(align)
        .char_limit(MAX_CHAT_CHARS)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(place.width());
    let mut inside = ui.new_child(UiBuilder::new().max_rect(place));
    inside.spacing_mut().interact_size.y = 0.0;
    let field = inside.add_sized(place.size(), edit);
    ui.ctx()
        .accesskit_node_builder(field.id, |node| node.set_label(hint));
    field
}

/// Lays out the message box like a sent message, so emoji typed or picked show in colour.
fn lay_out(ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32) -> Arc<egui::Galley> {
    let size = theme::chat_font(ui).size;
    let mut job = emoji_text::job(text.as_str(), size, TEXT);
    job.keep_trailing_whitespace = true;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The panel's one accent button (PRI-01). `Button::primary` needs words; this is an icon.
fn send_button(ui: &mut Ui, rect: Rect) -> Response {
    let response = ui.interact(rect, ui.scope_id().with("send"), Sense::click());
    let name = "Send message";
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let fill = fill_for(
        &response,
        theme::ACCENT,
        theme::ACCENT_HOVER,
        theme::ACCENT_PRESSED,
    );
    ui.painter().rect_filled(rect, R_SM, fill);
    Icon::Send.paint(ui.painter(), rect.center(), 18.0, ON_FILL);
    focus_ring(ui, &response, rect, R_SM);
    response.on_hover_text(name)
}

/// The emoji picker, opened by the emoji button. Stays open for several picks.
fn picker(button: &Response) -> Option<&'static str> {
    let mut chosen = None;
    egui::Popup::from_toggle_button_response(button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP_END)
        .gap(S1)
        .frame(call_menus::frame())
        .show(|ui| {
            let columns = match form(ui.ctx()) {
                Form::Desktop => 8,
                Form::Phone => 6,
            };
            egui::Grid::new("emoji_picker")
                .spacing([0.0, 0.0])
                .show(ui, |ui| {
                    for (i, emoji) in PICKER.iter().enumerate() {
                        if emoji_button(ui, emoji).clicked() {
                            chosen = Some(*emoji);
                        }
                        if (i + 1) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    chosen
}

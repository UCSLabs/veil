//! What a call says while you are on the way in: starting, reaching the host, waiting in the
//! lobby, and linking to the others. Your own picture is the stage, with one quiet line under
//! it. The host's empty stage is `invite.rs` on the desktop and `mobile/waiting.rs` on the phone.
//!
//! Invariants:
//! - Waiting in the lobby is always said on screen, never left to look like a call.
//! - The words under the picture are always in view: the picture gives up its space to them.
//! - Nobody else is known yet, so no host's name is claimed here.

use eframe::egui::{
    self, Rect, Response, Role, ScrollArea, Sense, Spinner, TextureId, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::app::VeilApp;
use crate::model::{Call, CallStatus, Participant};
use crate::parts::layout::{Form, Lane, column, form, rtl};
use crate::parts::text::{self, Place};
use crate::screens::call::CallView;
use crate::theme::{LINK, MUTED, S1, S2, S6, S8, Type};
use crate::widgets::{self, Tile};

/// The line that says where joining stands, or `None` once you are in. A call that
/// reconnects keeps its stage, so its line is [`RECONNECTING`] instead.
pub fn line(call: &Call) -> Option<&'static str> {
    let alone = call.participants.len() < 2;
    match &call.status {
        CallStatus::Connecting if call.is_host => Some("Starting the call…"),
        CallStatus::Connecting => Some("Connecting to the host…"),
        CallStatus::Lobby => Some("Waiting for the host to let you in"),
        CallStatus::Live if alone && !call.is_host => Some("Connecting to the others…"),
        CallStatus::Live | CallStatus::Reconnecting | CallStatus::Ended(_) => None,
    }
}

/// Said while a call that had started finds its host again.
pub(crate) const RECONNECTING: &str = "Reconnecting to the host…";

/// Direct, then hole punching, then the relay: up to about 30 s over the internet.
const CONNECTING_HINT: &str = "This can take up to 30 seconds.";

/// A camera's picture and its size, when there is one.
type Video = Option<(TextureId, [usize; 2])>;

/// The largest your own picture gets on the desktop.
const PICTURE: Vec2 = vec2(600.0, 450.0);
/// The least height worth drawing a picture in.
const LEAST: f32 = 48.0;
/// The widest the words under it get on the desktop.
const WORDS: f32 = 440.0;
/// The words' height before they have been measured once.
const WORDS_GUESS: f32 = 64.0;

/// The whole stage while you are on the way in: your own picture and where joining stands.
pub(crate) fn stage(view: &CallView, app: &VeilApp, ui: &mut Ui, area: Rect) {
    let you = view.call.participants.iter().find(|person| person.is_you);
    let video = you.and_then(|you| super::bento::video(app, you));
    draw(ui, area, &view.call, video);
}

/// Draws the stage from the call alone, so a test needs no app.
fn draw(ui: &mut Ui, area: Rect, call: &Call, video: Video) {
    let you = call.participants.iter().find(|person| person.is_you);
    with_picture(ui, area, you, video, |ui| {
        let words = line(call).unwrap_or(match &call.status {
            CallStatus::Reconnecting => RECONNECTING,
            _ => "Connecting to the others…",
        });
        match &call.status {
            CallStatus::Lobby => in_the_lobby(ui, words),
            CallStatus::Connecting if !call.is_host => working(ui, words, CONNECTING_HINT),
            _ => working(ui, words, ""),
        }
    });
}

fn in_the_lobby(ui: &mut Ui, words: &str) {
    let role = match form(ui.ctx()) {
        Form::Desktop => Type::Panel,
        Form::Phone => Type::Sheet,
    };
    let title = text::centred_heading(ui, words, role);
    announce(ui, &title);
    text::centred(ui, "You can leave at any time.", Type::Secondary, MUTED);
}

/// Your own picture with `words` under it, both in the middle of `area`. The words' height is
/// remembered, so the picture settles one frame after they change.
pub(crate) fn with_picture(
    ui: &mut Ui,
    area: Rect,
    you: Option<&Participant>,
    video: Video,
    words: impl FnOnce(&mut Ui),
) {
    let form = form(ui.ctx());
    let id = ui.scope_id().with("joining-words");
    let last = ui.data(|d| d.get_temp(id)).unwrap_or(WORDS_GUESS);
    let gap = form.pick(S8, S6);
    // The phone keeps the same space below the words as above them.
    let room = area.height() - last - gap - form.pick(0.0, S6);
    let size = match form {
        Form::Desktop => fit(vec2(area.width(), room)),
        Form::Phone => vec2(area.width(), room),
    };
    let mut top = area.top();
    if size.y >= LEAST {
        let spare = form.pick(area.height() - size.y - gap - last, 0.0);
        let corner = pos2(area.center().x - size.x / 2.0, area.top() + spare * 0.45);
        let picture = Rect::from_min_size(corner, size);
        if let Some(you) = you {
            own_picture(ui, picture, you, video);
        }
        top = picture.bottom() + gap;
    }
    let width = form
        .pick(WORDS, f32::INFINITY)
        .min(area.width() - 2.0 * S1)
        .max(1.0);
    let rect = Rect::from_min_max(
        pos2(area.center().x - width / 2.0, top),
        pos2(area.center().x + width / 2.0, area.bottom().max(top + 1.0)),
    );
    let layout = column(rtl(ui));
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    // Only very large text on a very small screen ever scrolls.
    let shown = ScrollArea::vertical()
        .id_salt("joining-words")
        .auto_shrink([false, true])
        .show(&mut child, |ui| {
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing.y = S2;
                words(ui);
            });
        });
    let height = shown.content_size.y;
    if (height - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_repaint();
    }
}

/// The largest picture in the shape of [`PICTURE`] that fits `room`.
fn fit(room: Vec2) -> Vec2 {
    let scale = (room.x / PICTURE.x).min(room.y / PICTURE.y).min(1.0);
    PICTURE * scale.max(0.0)
}

fn own_picture(ui: &Ui, rect: Rect, you: &Participant, video: Video) {
    let tile = Tile {
        name: &you.name,
        video,
        muted: you.muted,
        speaking: you.speaking,
        hand_raised: you.hand_raised,
        is_you: true,
    };
    widgets::tile_card(ui, rect, &tile, &you.id.to_le_bytes());
}

/// A spinner and what is being waited for, in the middle of the column. `hint` may be empty.
pub(crate) fn working(ui: &mut Ui, words: &str, hint: &str) {
    let line = led_line(ui, words, Type::Body, |ui, at| {
        Spinner::new().size(LEAD).color(LINK).paint_at(ui, at);
    });
    announce(ui, &line);
    if !hint.is_empty() {
        line.on_hover_text(hint);
    }
}

/// The width of what leads a [`led_line`].
const LEAD: f32 = 20.0;

/// One quiet line in the middle of the column with a small mark, painted by `lead`, before it.
pub(crate) fn led_line(
    ui: &mut Ui,
    words: &str,
    role: Type,
    lead: impl FnOnce(&Ui, Rect),
) -> Response {
    let width = ui.available_width();
    let laid = text::wrapped(ui, words, role, width - LEAD - S2);
    let size = vec2(width, laid.size().y.max(LEAD));
    let (row, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    let content = vec2(LEAD + S2 + laid.size().x, size.y);
    let mut lane = Lane::new(ui, Rect::from_center_size(row.center(), content), 0.0);
    let mark = Rect::from_center_size(lane.start(LEAD).center(), Vec2::splat(LEAD));
    lead(ui, mark);
    lane.start(S2);
    text::paint(ui, lane.rest(), laid, Place::Start, MUTED);
    response
}

/// Asks a screen reader to read a line when it appears or changes.
fn announce(ui: &Ui, line: &Response) {
    ui.ctx().accesskit_node_builder(line.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

#[cfg(test)]
mod tests;

//! A question or a short task over the screen: a dialog on the desktop, a sheet from the
//! bottom on the phone.
//!
//! Invariants:
//! - Escape, Android's back and a press on the dimmed page all close it. None of them may be
//!   the way to agree to something: closing always means "nothing happened". Android's back is
//!   not a key: `app.rs` offers each press to [`take_back`] before it does anything else, and
//!   gets back in the next frame, from [`back_left`], one that no overlay was there to take.
//! - [`question`] is the one exception, for a question that opens by itself and where closing is
//!   an answer: a press on the dimmed page does nothing, so a press meant for what was there a
//!   moment ago answers nothing.
//! - It takes every press and all keyboard focus while it is open, so nothing behind it can be
//!   pressed by mistake.
//! - It never grows past the window: the content scrolls.
//! - Android's keyboard and bars cover part of the window. The sheet's surface goes on behind them,
//!   and everything in it stays above them.

use eframe::egui::{
    self, Align2, CornerRadius, Frame, Id, Margin, Modal, Rect, ScrollArea, Sense, Stroke, Ui, vec2,
};

use super::button;
use super::icon_button::IconButton;
use super::layout::{Form, across, clear_rect, column, covered, form, rtl};
use super::text;
use crate::icons::Icon;
use crate::theme::{self, LINE, R_MD, R_XL, S2, S3, S5, S6, SCRIM, SURFACE, TEXT, Type};

/// The usual width of a dialog, with its margins.
pub const DIALOG: f32 = 440.0;

/// An overlay that is open, and the frame it was last drawn in. They are kept with the one on top
/// last.
#[derive(Clone, Copy)]
struct Open {
    id: Id,
    frame: u64,
}

/// Android's back closes the overlay `id`, in this frame only. A press that nothing answered
/// must not close one that is opened later.
#[derive(Clone, Copy)]
struct Back {
    id: Id,
    frame: u64,
    taken: bool,
}

fn open_key() -> Id {
    Id::unique("veil-overlay-open")
}

fn back_key() -> Id {
    Id::unique("veil-overlay-back")
}

/// Gives a press of Android's back to the open overlay, which closes when it is next drawn in
/// this frame. Returns false when none is open, so the press is still the caller's.
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // Only Android has a back gesture.
pub fn take_back(ctx: &egui::Context) -> bool {
    let frame = ctx.cumulative_frame_nr();
    let taken = ctx.data_mut(|data| {
        let open = data.get_temp::<Vec<Open>>(open_key()).unwrap_or_default();
        // Drawn in the last frame, or already in this one.
        let top = open.iter().rev().find(|open| open.frame + 1 >= frame);
        if let Some(Open { id, .. }) = top {
            let taken = false;
            data.insert_temp(back_key(), Back { id: *id, frame, taken });
        }
        top.is_some()
    });
    // The next frame is where a press that nothing took goes to the page.
    if taken {
        ctx.request_repaint();
    }
    taken
}

/// Whether Escape is for the page itself: to go back, or to close its side panel. A menu, an
/// overlay or a field being typed in takes it first. Call it before the page is drawn: a menu that the key
/// closes still counts as open then. Call [`page_drawn`] after the page is drawn.
pub fn escape(ui: &Ui, page: &str) -> bool {
    let ctx = ui.ctx();
    let was_typing = ctx.data(|d| d.get_temp(typing(page))).unwrap_or(false);
    let dialog = ctx.memory(|m| m.top_modal_layer()).is_some();
    ui.input(|i| i.key_pressed(egui::Key::Escape))
        && !(was_typing || dialog || egui::Popup::is_any_open(ctx))
}

/// Remembers for [`escape`] whether a field of `page` has the keyboard as the frame ends. egui
/// lets go of a field before the next frame sees the key.
pub fn page_drawn(ui: &Ui, page: &str) {
    let now = ui.ctx().text_edit_focused();
    ui.data_mut(|d| d.insert_temp(typing(page), now));
}

fn typing(page: &str) -> Id {
    Id::unique(("veil-typing", page))
}

/// Whether the last frame's press of back is the page's after all: a button inside the overlay
/// had already closed it, so it was not drawn again to take the press.
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // Only Android has a back gesture.
pub fn back_left(ctx: &egui::Context) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| data.get_temp::<Back>(back_key()))
        .is_some_and(|back| !back.taken && back.frame + 1 == frame)
}

/// Takes the press of back for the overlay `id`, if there was one in this frame.
fn went_back(ctx: &egui::Context, id: Id) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        let back = data.get_temp::<Back>(back_key());
        let Some(back) = back.filter(|back| back.id == id && back.frame == frame) else {
            return false;
        };
        data.insert_temp(back_key(), Back { taken: true, ..back });
        true
    })
}

/// Records whether the overlay `id` stays open after this frame. One that closes is forgotten at
/// once, or it would take the next press of back from the page, or from the overlay under it.
fn record(ctx: &egui::Context, id: Id, stays: bool, on_top: bool) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        let mut open = data.get_temp::<Vec<Open>>(open_key()).unwrap_or_default();
        open.retain(|open| open.id != id && open.frame + 1 >= frame);
        if stays {
            let place = if on_top { open.len() } else { 0 };
            open.insert(place, Open { id, frame });
        }
        data.insert_temp(open_key(), open);
    });
}

/// Shows `add` over the screen under `title`. `close` is the word for closing it, such as
/// "Close" or "Done". Returns false once the person closes it.
pub fn overlay(
    ui: &Ui,
    id: &str,
    title: &str,
    close: &str,
    width: f32,
    add: impl FnOnce(&mut Ui),
) -> bool {
    shown(ui, id, title, close, width, true, add)
}

/// [`overlay`], but a press on the dimmed page does not close it.
pub fn question(
    ui: &Ui,
    id: &str,
    title: &str,
    close: &str,
    width: f32,
    add: impl FnOnce(&mut Ui),
) -> bool {
    shown(ui, id, title, close, width, false, add)
}

/// How much of an overlay's content shows without scrolling, in this window.
pub fn room(ctx: &egui::Context) -> f32 {
    (clear_rect(ctx).height() - 2.0 * S6 - 120.0).max(120.0)
}

/// `outside` is whether a press on the dimmed page closes it.
fn shown(
    ui: &Ui,
    id: &str,
    title: &str,
    close: &str,
    width: f32,
    outside: bool,
    add: impl FnOnce(&mut Ui),
) -> bool {
    let ctx = ui.ctx();
    let form = form(ctx);
    let mirrored = rtl(ui);
    let screen = clear_rect(ctx);
    let covered = covered(ctx);
    let id = Id::unique(("veil-overlay", id));
    let (inner, frame) = match form {
        Form::Desktop => (
            width.min(screen.width() - 2.0 * S6) - 2.0 * S5,
            Frame::new()
                .corner_radius(R_MD)
                .stroke(Stroke::new(1.0, LINE))
                .inner_margin(Margin::same(S5 as i8)),
        ),
        Form::Phone => (
            screen.width() - 2.0 * S5,
            Frame::new()
                .corner_radius(CornerRadius {
                    nw: R_XL,
                    ne: R_XL,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin {
                    left: (S5 + covered.left) as i8,
                    right: (S5 + covered.right) as i8,
                    top: S2 as i8,
                    bottom: theme::S8 as i8,
                }),
        ),
    };
    let mut area = Modal::default_area(id);
    if form == Form::Phone {
        area = area.anchor(Align2::CENTER_BOTTOM, vec2(0.0, 0.0));
    }
    let modal = Modal::new(id)
        .area(area)
        .backdrop_color(SCRIM)
        .frame(frame.fill(SURFACE))
        .show(ctx, |ui| {
            // A pop-up remembers its last height; without this the content could never grow.
            ui.set_max_height(screen.height() + covered.bottom);
            // The same for the width: a mirrored column would fill the room and sit off-centre.
            ui.set_max_width(inner.max(1.0));
            ui.with_layout(column(mirrored), |ui| {
                ui.set_width(inner.max(1.0));
                ui.spacing_mut().item_spacing.y = S3;
                let closed = head(ui, form, title, close);
                ScrollArea::vertical()
                    .max_height(room(ui.ctx()))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.with_layout(column(mirrored), add);
                    });
                if form == Form::Phone {
                    // The sheet's own margin is enough for a thin bar.
                    ui.add_space((covered.bottom + S3 - theme::S8).max(0.0));
                }
                closed
            })
            .inner
        });
    let back = went_back(ctx, id);
    let ignored = !outside && modal.backdrop_response.clicked();
    let stays = !(modal.inner || back || (!ignored && modal.should_close()));
    record(ctx, id, stays, modal.is_top_modal);
    stays
}

/// The title in the middle, with the way to close: at the start on the desktop, and as a word
/// at the end on the phone, under the grabber.
fn head(ui: &mut Ui, form: Form, title: &str, close: &str) -> bool {
    let width = ui.available_width();
    let role = match form {
        Form::Desktop => Type::Dialog,
        Form::Phone => {
            let (bar, _) = ui.allocate_exact_size(vec2(width, 5.0), Sense::hover());
            let grabber = Rect::from_center_size(bar.center(), vec2(36.0, 5.0));
            ui.painter().rect_filled(grabber, 3, LINE);
            Type::Sheet
        }
    };
    // Room either side for the way to close, so a long title wraps rather than meets it.
    let words = text::wrapped(ui, title, role, width - 2.0 * 72.0);
    let height = form.pick(36.0, 44.0).max(words.size().y);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    text::paint(ui, rect, words, text::Place::Middle, TEXT);
    let from_start = form == Form::Desktop;
    let mut corner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(across(rtl(ui) == from_start)),
    );
    match form {
        Form::Desktop => IconButton::new(Icon::Close, close)
            .show(&mut corner)
            .clicked(),
        Form::Phone => button::link(&mut corner, close).clicked(),
    }
}

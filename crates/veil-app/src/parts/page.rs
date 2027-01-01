//! Whole screens: the calm start screen, a page with a title, and the call's side panel.
//!
//! Invariants:
//! - A start screen has one centred column. On the phone its actions sit at the bottom, where
//!   a thumb reaches; on the desktop they follow the words.
//! - Content that does not fit scrolls. The phone's actions stay in view.
//! - A side panel is beside the call on the desktop and over it on the phone. It closes with a
//!   button in its head on both.

use eframe::egui::{
    CentralPanel, Frame, Id, Margin, Panel, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, vec2,
};

use super::icon_button::{IconButton, Place as Corner};
use super::layout::{self, Form, Lane, bar, column, focus_ring, form, paint_chevron, rtl};
use super::text::{self, Place};
use crate::icons::Icon;
use crate::theme::{self, MUTED, PAGE, R_MD, R_XS, S1, S2, S3, S4, S5, S6, SURFACE, Type};

/// The start column's width on the desktop (LAY-01). The phone uses its own width.
pub const COLUMN: f32 = 320.0;
/// The width of a page of settings on the desktop.
pub const PAGE_WIDTH: f32 = 600.0;
/// The side panel's width, without the margins around it.
pub const PANEL: f32 = 344.0;

/// Which piece of a start screen is being drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The logo, the title and what the screen is about.
    Body,
    /// The buttons.
    Actions,
}

/// A start screen: one column `width` wide in the middle of the page. `draw` is called once
/// for each [`Part`], so it can borrow the app for both. The phone draws the actions first, so
/// neither part may rely on the other having run. `id` names the screen: its height is
/// remembered, so it settles one frame after it first shows.
pub fn start(ui: &mut Ui, id: &str, width: f32, mut draw: impl FnMut(&mut Ui, Part)) {
    let mirrored = rtl(ui);
    let form = form(ui.ctx());
    let page = Frame::new().fill(PAGE);
    if form == Form::Phone {
        Panel::bottom(Id::unique(("veil-start-actions", id)))
            .show_separator_line(false)
            .frame(page.inner_margin(Margin {
                left: S4 as i8,
                right: S4 as i8,
                top: S3 as i8,
                bottom: S6 as i8,
            }))
            .show(ui, |ui| {
                ui.with_layout(column(mirrored), |ui| {
                    ui.spacing_mut().item_spacing.y = S3;
                    draw(ui, Part::Actions);
                });
            });
    }
    CentralPanel::default().frame(page).show(ui, |ui| {
        let whole = ui.available_size();
        ScrollArea::vertical()
            .id_salt(("veil-start", id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let key = Id::unique(("veil-start-height", id));
                let last: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
                let width = form.pick(width, f32::INFINITY).min(whole.x - 2.0 * S4);
                let top = top_space(whole.y, last);
                let height = centred_column(ui, mirrored, width, top, |ui| {
                    draw(ui, Part::Body);
                    if form == Form::Desktop {
                        draw(ui, Part::Actions);
                    }
                });
                if (height - last).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(key, height));
                    ui.ctx().request_repaint();
                }
            });
    });
}

/// Draws a column `width` wide in the middle of `ui`, `top` from its top, and sets its space
/// aside so that a tall one scrolls and keeps a margin below. Returns the column's height.
fn centred_column(
    ui: &mut Ui,
    mirrored: bool,
    width: f32,
    top: f32,
    add: impl FnOnce(&mut Ui),
) -> f32 {
    let whole = ui.available_size();
    let width = width.min(whole.x).max(1.0);
    let origin = ui.max_rect().min + vec2((whole.x - width) / 2.0, top);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(origin, vec2(width, whole.y)))
            .layout(column(mirrored)),
    );
    inner.spacing_mut().item_spacing.y = S3;
    add(&mut inner);
    let height = inner.min_rect().height();
    ui.allocate_space(vec2(whole.x, (top + height + S6).max(1.0)));
    height
}

/// Space above a column `content` high on a page `available` high: a little above centre,
/// which reads as centred, and never less than a small margin.
pub fn top_space(available: f32, content: f32) -> f32 {
    ((available - content) * 0.45).max(S6)
}

/// A page with a title that scrolls, such as Settings. `back` is where the arrow goes, such as
/// "Home". Returns true when it was pressed.
pub fn page(ui: &mut Ui, id: &str, title: &str, back: &str, add: impl FnOnce(&mut Ui)) -> bool {
    let mirrored = rtl(ui);
    let form = form(ui.ctx());
    CentralPanel::default()
        .frame(Frame::new().fill(PAGE).inner_margin(Margin::same(S4 as i8)))
        .show(ui, |ui| {
            ui.with_layout(column(mirrored), |ui| {
                let gone = back_link(ui, back).clicked();
                ScrollArea::vertical()
                    .id_salt(("veil-page", id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = form.pick(PAGE_WIDTH, f32::INFINITY);
                        centred_column(ui, mirrored, width, S2, |ui| {
                            text::heading(ui, title, Type::Screen);
                            ui.add_space(S2);
                            add(ui);
                        });
                    });
                gone
            })
            .inner
        })
        .inner
}

/// An arrow and the name of the screen it goes back to.
pub fn back_link(ui: &mut Ui, to: &str) -> Response {
    let height = form(ui.ctx()).target();
    let words = text::line(
        ui,
        to,
        Type::Secondary,
        ui.available_width() - S5 - 2.0 * S1,
    );
    let size = vec2(words.size().x + S5 + 2.0 * S1, height.max(words.size().y));
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), to));
    let ink = if response.hovered() {
        theme::TEXT
    } else {
        MUTED
    };
    let mut lane = Lane::new(ui, rect, S1);
    paint_chevron(ui, lane.start(8.0).center(), true, ink);
    lane.start(S3);
    text::paint(ui, lane.rest(), words, Place::Start, ink);
    focus_ring(ui, &response, rect, R_XS);
    response
}

/// The call's side panel. `close` is the word for closing it. Returns false once it is closed.
/// Draw it before the stage, which takes what is left.
pub fn side_panel(
    ui: &mut Ui,
    id: &str,
    title: &str,
    close: &str,
    add: impl FnOnce(&mut Ui),
) -> bool {
    let mirrored = rtl(ui);
    let draw = |ui: &mut Ui| {
        ui.with_layout(column(mirrored), |ui| {
            let open = bar(ui, form(ui.ctx()).pick(40.0, 44.0), |ui| {
                let end = layout::across(!mirrored);
                let rect = ui.max_rect();
                text::heading(ui, title, Type::Panel);
                let mut corner = ui.new_child(UiBuilder::new().max_rect(rect).layout(end));
                !IconButton::new(Icon::Close, close)
                    .place(Corner::Inline)
                    .show(&mut corner)
                    .clicked()
            });
            ui.add_space(S2);
            add(ui);
            open
        })
        .inner
    };
    match form(ui.ctx()) {
        Form::Phone => {
            CentralPanel::default()
                .frame(Frame::new().fill(PAGE).inner_margin(Margin::same(S4 as i8)))
                .show(ui, draw)
                .inner
        }
        Form::Desktop => {
            let id = Id::unique(("veil-side", id));
            let panel = if mirrored {
                Panel::left(id)
            } else {
                Panel::right(id)
            };
            panel
                .exact_size(PANEL + 2.0 * S4)
                .resizable(false)
                .show_separator_line(false)
                .frame(Frame::new().fill(PAGE).inner_margin(Margin::same(S4 as i8)))
                .show(ui, |ui| {
                    Frame::new()
                        .fill(SURFACE)
                        .corner_radius(R_MD)
                        .inner_margin(Margin::same(S4 as i8))
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            draw(ui)
                        })
                        .inner
                })
                .inner
        }
    }
}

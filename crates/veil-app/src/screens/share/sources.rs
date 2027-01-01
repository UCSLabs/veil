//! The share picker's grid: a live thumbnail and a name for each screen or window.
//!
//! Invariants:
//! - A thumbnail is shown whole, on a tile of one shape, so the columns stay even.
//! - A press only chooses. A double press chooses and shares, as Share does.
//! - Names are window titles: shown as they are, and never logged.

use eframe::egui::{
    Align, Image, Rect, Response, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};
use veil_media::screen::ScreenChoice;

use super::{Clicked, SharePicker, Shown};
use crate::icons::Icon;
use crate::layout::contain;
use crate::parts::layout::{Lane, across, column, fill_for, focus_ring, rtl};
use crate::parts::notice;
use crate::parts::text::{self, Place};
use crate::theme::{self, MUTED, R_MD, R_XS, S1, S2, S3, S5, S6, TEXT, Type};

/// The least width of a tile. More fit on a wider picker.
const CELL_W: f32 = 220.0;
const TILE_H: f32 = 150.0;
const GAP: f32 = S5;
/// The space for a name under its tile, at the normal text size.
const NAME_H: f32 = 20.0;
/// Two rows of tiles, with room for the focus ring above and below.
pub(super) const TWO_ROWS: f32 = 2.0 * (TILE_H + S2 + NAME_H) + GAP + 2.0 * S1;

impl SharePicker {
    /// The sources of the open tab, `height` tall whatever it holds, so the picker keeps its
    /// size.
    pub(super) fn grid(
        &self,
        ui: &mut Ui,
        all: &Shown,
        height: f32,
        clicked: &mut Clicked,
    ) {
        let Some(choices) = &all.choices else {
            return line(ui, "Looking…", height);
        };
        let shown: Vec<&ScreenChoice> = choices
            .iter()
            .filter(|c| self.tab.holds(c.source))
            .collect();
        if shown.is_empty() {
            // Not "nothing here" when the list could not be read, such as without permission.
            return match &all.error {
                Some(error) => failed(ui, error, height),
                None => line(ui, "Nothing here to share", height),
            };
        }
        ScrollArea::vertical()
            .id_salt(("share-sources", self.tab == super::Tab::Screen))
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(column(rtl(ui)), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(S1);
                    let (columns, width) = grid_columns(ui.available_width() - 2.0 * S6);
                    for (index, row) in shown.chunks(columns).enumerate() {
                        if index > 0 {
                            ui.add_space(GAP);
                        }
                        ui.with_layout(across(rtl(ui)).with_cross_align(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.x = GAP;
                            ui.add_space(S6);
                            for choice in row {
                                self.cell(ui, choice, width, clicked);
                            }
                        });
                    }
                    ui.add_space(S1);
                });
            });
    }

    fn cell(&self, ui: &mut Ui, choice: &ScreenChoice, width: f32, clicked: &mut Clicked) {
        let label = choice.label.as_str();
        let on = self.selected == Some(choice.source);
        let role = if on { Type::Button } else { Type::Secondary };
        let name = text::line(ui, label, role, width);
        let size = vec2(width, TILE_H + S2 + NAME_H.max(name.size().y));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if ui.is_rect_visible(rect) {
            let tile = Rect::from_min_size(rect.min, vec2(width, TILE_H));
            self.tile(ui, choice, tile, on, &response);
            let under = Rect::from_min_max(pos2(rect.left(), tile.bottom() + S2), rect.max);
            let ink = if on || response.hovered() {
                TEXT
            } else {
                MUTED
            };
            let cut = name.elided;
            text::paint(ui, under, name, Place::Middle, ink);
            if cut {
                response.clone().on_hover_text(label);
            }
        }
        if response.clicked() || response.double_clicked() {
            clicked.pick = Some(choice.source);
        }
        clicked.share |= response.double_clicked();
    }

    fn tile(&self, ui: &Ui, choice: &ScreenChoice, tile: Rect, on: bool, response: &Response) {
        let fill = fill_for(
            response,
            theme::TILE,
            theme::RAISED_HOVER,
            theme::RAISED_PRESSED,
        );
        ui.painter().rect_filled(tile, R_MD, fill);
        match self.thumbnails.get(&choice.source) {
            Some(texture) => {
                let picture = contain(texture.resolution(), tile.shrink(S3));
                Image::new((texture.id(), picture.size()))
                    .corner_radius(R_XS)
                    .paint_at(ui, picture);
            }
            // Until its first picture arrives.
            None => {
                Icon::Share.paint(ui.painter(), tile.center(), 22.0, MUTED);
            }
        }
        if on {
            let ring = Stroke::new(2.0, theme::LINK);
            ui.painter()
                .rect_stroke(tile, R_MD, ring, StrokeKind::Inside);
        }
        focus_ring(ui, response, tile, R_MD);
    }
}

/// Why there is no grid, in its place.
fn failed(ui: &mut Ui, error: &str, height: f32) {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, column(rtl(ui)), |ui| {
        ui.set_min_height(height);
        ui.add_space(height / 3.0);
        notice::error(ui, error);
    });
}

/// One quiet line in place of the grid.
fn line(ui: &mut Ui, words: &str, height: f32) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    let laid = text::wrapped(ui, words, Type::Secondary, rect.width());
    text::paint(
        ui,
        Lane::new(ui, rect, 0.0).rest(),
        laid,
        Place::Middle,
        MUTED,
    );
}

/// How many tiles fit across `width`, and how wide each one is.
pub(super) fn grid_columns(width: f32) -> (usize, f32) {
    let columns = (((width + GAP) / (CELL_W + GAP)) as usize).max(1);
    let gaps = GAP * (columns - 1) as f32;
    (columns, (width - gaps) / columns as f32)
}

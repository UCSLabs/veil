//! "Select area": the chosen source, large, with the part to share dragged out on it.
//!
//! Invariants:
//! - The part is held as fractions of the picture, so it does not depend on the window's size.
//! - A click, or a drag too small to mean anything, goes back to the whole picture.

use eframe::egui::{self, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use super::SharePicker;
use crate::layout::contain;
use crate::theme::{self, R_MD};

/// A drag smaller than this fraction of the picture counts as a click.
const MIN_CROP: f32 = 0.03;

impl SharePicker {
    pub(super) fn area_hint(&self) -> &'static str {
        crate::i18n::tr(if self.crop.is_some() {
            "Click the picture to use all of it"
        } else {
            "Drag on the picture"
        })
    }

    /// The chosen source, with its crop drawn over it and dragged out on it.
    pub(super) fn picture(&mut self, ui: &mut Ui, height: f32) {
        let size = vec2(ui.available_width(), height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let hint = self.area_hint();
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, hint));
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, R_MD, theme::TILE);
        let Some(texture) = &self.preview else { return };
        let image = contain(texture.resolution(), rect);
        egui::Image::new((texture.id(), image.size())).paint_at(ui, image);
        let to_uv = |at: Pos2| {
            let p = (at - image.min) / image.size();
            pos2(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0))
        };
        let pointer = response.interact_pointer_pos().map(to_uv);
        if response.drag_started() {
            self.drag_from = pointer;
            self.crop = None;
        }
        if let (true, Some(from), Some(to)) = (response.dragged(), self.drag_from, pointer) {
            self.crop = Some(Rect::from_two_pos(from, to));
        }
        if response.drag_stopped() {
            self.drag_from = None;
            self.crop = self.crop.filter(|c| c.width().min(c.height()) >= MIN_CROP);
        }
        if response.clicked() {
            self.crop = None;
        }
        let Some(crop) = self.crop else { return };
        let at = |uv: Pos2| image.min + uv.to_vec2() * image.size();
        let part = Rect::from_min_max(at(crop.min), at(crop.max));
        for dark in [
            Rect::from_min_max(image.min, pos2(image.right(), part.top())),
            Rect::from_min_max(pos2(image.left(), part.bottom()), image.max),
            Rect::from_min_max(pos2(image.left(), part.top()), part.left_bottom()),
            Rect::from_min_max(part.right_top(), pos2(image.right(), part.bottom())),
        ] {
            painter.rect_filled(dark, 0.0, theme::SCRIM);
        }
        let line = Stroke::new(2.0, theme::LINK);
        painter.rect_stroke(part, 0.0, line, StrokeKind::Outside);
    }
}

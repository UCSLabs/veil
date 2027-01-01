//! A shared screen in the call.
//!
//! Invariant: the picture is drawn whole, never cropped to fit, because its text has to stay
//! readable. A line in its corner always says whose it is.

use eframe::egui::{self, Rect, Role, Sense, TextureId, Ui, WidgetInfo, vec2};

use crate::layout::contain;
use crate::parts::layout::Lane;
use crate::parts::text::{self, Place};
use crate::theme::{self, R_MD, R_XS, S1, S3, Type};

/// The least height of the line that says whose screen it is.
const TAG_H: f32 = 28.0;

/// A shared screen, whole, with a line saying whose it is.
pub fn stage(ui: &Ui, rect: Rect, (texture, size): (TextureId, [usize; 2]), label: &str) {
    let id = ui.scope_id().with("shared-screen");
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Image, true, label));
    ui.painter().rect_filled(rect, R_MD, theme::TILE);
    let picture = contain(size, rect);
    egui::Image::new((texture, picture.size()))
        .corner_radius(R_MD)
        .paint_at(ui, picture);
    let words = text::line(ui, label, Type::Small, rect.width() - 4.0 * S3);
    let height = TAG_H.max(words.size().y + 2.0 * S1);
    let mut foot = rect;
    foot.max.y -= S3;
    foot.min.y = foot.max.y - height;
    let tag = Lane::new(ui, foot, S3).start(words.size().x + 2.0 * S3);
    ui.painter().rect_filled(tag, R_XS, theme::OVERLAY_LABEL);
    let inside = tag.shrink2(vec2(S3, 0.0));
    text::paint(ui, inside, words, Place::Start, theme::ON_FILL);
}

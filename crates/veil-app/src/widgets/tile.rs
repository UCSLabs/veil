//! One person's media card: the picture or an avatar, the name tag, mute and hand marks, and
//! the ring while speaking. Shared by the call, pre-join and the phone.
//!
//! Invariant: the card rule below is the same on every screen, so nobody's card looks
//! different from place to place.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind, TextureId, Ui, pos2, vec2,
};

use super::avatar;
use crate::icons::Icon;
use crate::theme::{self, TEXT};

/// What one video tile shows.
pub struct Tile<'a> {
    pub name: &'a str,
    /// The picture to draw and its size in pixels.
    pub video: Option<(TextureId, [usize; 2])>,
    pub muted: bool,
    pub speaking: bool,
    pub hand_raised: bool,
    pub is_you: bool,
}

/// Paints a tile: the picture or an avatar, the name tag, mute and hand marks, and a ring
/// while speaking.
pub fn tile(ui: &Ui, rect: Rect, tile: &Tile<'_>) {
    tile_card(ui, rect, tile);
}

/// The corner radius of every video card, on every screen.
pub const CARD_RADIUS: u8 = 16;

/// The card rule, shared by every video on every screen (the phone's look): the picture is
/// the card, with [`CARD_RADIUS`] corners, a thin edge and the name on the picture. Here the
/// whole picture shows and the card hugs it inside `rect`; tiles that crop to fill use
/// `screens::cover`. With no video, the card fills `rect` around an avatar. Returns the
/// card rect, for controls laid over it.
pub fn tile_card(ui: &Ui, rect: Rect, tile: &Tile<'_>) -> Rect {
    let painter = ui.painter_at(rect.expand(3.0));
    let radius = CornerRadius::same(CARD_RADIUS);
    let card = match tile.video {
        Some((texture, size)) => {
            let picture = crate::layout::contain(size, rect);
            painter.add(
                egui::epaint::RectShape::filled(picture, radius, Color32::WHITE)
                    .with_texture(texture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
            );
            picture
        }
        None => {
            painter.rect_filled(rect, radius, theme::TILE);
            let r = (rect.height() * 0.2).clamp(14.0, 64.0);
            avatar(&painter, rect.center(), r, tile.name);
            rect
        }
    };
    card_marks(&painter, card, tile, tile.speaking, true);
    card
}

/// What sits on a card: a thin edge, a ring while speaking (`ring`), the raised hand and,
/// with `name`, the name tag.
pub fn card_marks(painter: &egui::Painter, card: Rect, tile: &Tile<'_>, ring: bool, name: bool) {
    let radius = CornerRadius::same(CARD_RADIUS);
    let edge = Stroke::new(1.0, Color32::from_white_alpha(24));
    painter.rect_stroke(card, radius, edge, StrokeKind::Inside);
    if ring {
        let ring = Stroke::new(2.5, theme::SPEAKING);
        painter.rect_stroke(card, radius, ring, StrokeKind::Inside);
    }
    if name {
        name_tag(painter, card, tile);
    }
    if tile.hand_raised {
        let mark = Rect::from_min_size(pos2(card.left() + 8.0, card.top() + 8.0), vec2(30.0, 26.0));
        painter.rect_filled(mark, CornerRadius::same(6), theme::WARN);
        Icon::Hand.paint(painter, mark.center(), 15.0, theme::PAGE);
    }
}

/// The name tag in the bottom-left corner (bottom-right in RTL) of `rect`, with a mute mark
/// when muted.
pub fn name_tag(painter: &egui::Painter, rect: Rect, tile: &Tile<'_>) {
    let small = rect.height() < 120.0;
    let label = if tile.is_you {
        crate::i18n::trf("{name} (You)", &[("name", tile.name)])
    } else {
        tile.name.to_string()
    };
    let font = FontId::proportional(if small { 11.0 } else { 13.0 });
    let galley = crate::i18n::visual_galley(painter, &label, font, TEXT);
    let mut tag_w = galley.size().x + 16.0;
    if tile.muted {
        tag_w += 20.0;
    }
    let tag_w = tag_w.min(rect.width() - 16.0);
    let rtl = crate::i18n::is_rtl();
    let tag_x = if rtl {
        rect.right() - 8.0 - tag_w
    } else {
        rect.left() + 8.0
    };
    let tag = Rect::from_min_size(pos2(tag_x, rect.bottom() - 8.0 - 24.0), vec2(tag_w, 24.0));
    painter.rect_filled(tag, CornerRadius::same(6), Color32::from_black_alpha(160));
    let text_y = tag.center().y - galley.size().y / 2.0;
    if rtl {
        let mut right_edge = tag.right() - 8.0;
        if tile.muted {
            Icon::MicOff.paint(
                painter,
                pos2(right_edge - 7.0, tag.center().y),
                12.0,
                theme::DANGER_TEXT,
            );
            right_edge -= 20.0;
        }
        painter.galley(pos2(right_edge - galley.size().x, text_y), galley, TEXT);
    } else {
        let mut x = tag.left() + 8.0;
        if tile.muted {
            Icon::MicOff.paint(
                painter,
                pos2(x + 7.0, tag.center().y),
                12.0,
                theme::DANGER_TEXT,
            );
            x += 20.0;
        }
        painter.galley(pos2(x, text_y), galley, TEXT);
    }
}

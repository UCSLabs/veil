//! One person's media card: the picture or an avatar, the name label, mute and hand marks, and
//! the ring while speaking (VEIL-05, VEIL-06). Shared by the call, pre-join and the phone.
//!
//! Invariants:
//! - The card rule below is the same on every screen, so nobody's card looks different from
//!   place to place.
//! - Cards are drawn at video rate, so what is drawn here stays cheap: egui keeps the laid-out
//!   text from frame to frame, and only the short label itself is copied.

use std::borrow::Cow;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Rect, Stroke, StrokeKind, TextureId, Ui, pos2, vec2,
};

use crate::icons::Icon;
use crate::parts::layout::Lane;
use crate::parts::{person, text};
use crate::theme::{self, ON_FILL, OVERLAY_LABEL, R_MD, R_XS, S1, S2, S3, Type};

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

/// The corner radius of every video card, on every screen.
pub const CARD_RADIUS: u8 = R_MD;

/// The card rule, shared by every video on every screen: the picture is the card, with
/// [`CARD_RADIUS`] corners and the name on the picture. Here the whole picture shows and the
/// card hugs it inside `rect`; tiles that crop to fill use `screens::cover`. With no video, the
/// card fills `rect` around an avatar in the colour of `id`. Returns the card rect, for controls laid over it.
pub fn tile_card(ui: &Ui, rect: Rect, tile: &Tile<'_>, id: &[u8]) -> Rect {
    let radius = CornerRadius::same(CARD_RADIUS);
    let card = match tile.video {
        Some((texture, size)) => {
            let picture = crate::layout::contain(size, rect);
            ui.painter().add(
                egui::epaint::RectShape::filled(picture, radius, Color32::WHITE)
                    .with_texture(texture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
            );
            picture
        }
        None => {
            ui.painter().rect_filled(rect, radius, theme::TILE);
            tile.paint_avatar(ui, rect, id);
            rect
        }
    };
    card_marks(ui, card, tile, tile.speaking, Some(Align::Max));
    card
}

impl Tile<'_> {
    /// The avatar in the middle of a card with no picture, in one of the sizes avatars come in.
    /// `id` picks the colour: the person's ID, or their name before the call, where there is none
    /// yet.
    pub fn paint_avatar(&self, ui: &Ui, card: Rect, id: &[u8]) {
        person::paint_avatar(ui, card.center(), avatar_size(card), self.name, id);
    }
}

fn avatar_size(card: Rect) -> f32 {
    let least = card.width().min(card.height());
    [112.0, 84.0, 64.0]
        .into_iter()
        .find(|size| *size <= least * 0.37)
        .unwrap_or_else(|| 36.0_f32.min(least * 0.6))
}

/// What sits on a card: a ring while speaking (`ring`), the raised hand, and the name label at
/// the top or the bottom (`name`). A card too small for its name still shows who is muted
/// (VEIL-05).
pub fn card_marks(ui: &Ui, card: Rect, tile: &Tile<'_>, ring: bool, name: Option<Align>) {
    let painter = ui.painter();
    if ring {
        let ring = Stroke::new(2.0, theme::SPEAKING);
        painter.rect_stroke(card, CARD_RADIUS, ring, StrokeKind::Inside);
    }
    let inset = inset(card);
    // Small enough on a tiny card to leave the face or initials in view.
    let (hand_inset, hand, glyph) = if card.width() < 120.0 {
        (S1, vec2(22.0, 20.0), 12.0)
    } else {
        (inset, vec2(30.0, 26.0), 16.0)
    };
    // A name at the top shares its line with the raised hand.
    let taken = match name {
        Some(Align::Min) if tile.hand_raised => hand_inset + hand.x + S2 - inset,
        _ => 0.0,
    };
    let mark = if tile.muted { MUTED_MARK } else { 0.0 };
    let room = card.width() - 2.0 * inset - 2.0 * S2 - mark - taken;
    if let Some(at) = name.filter(|_| room >= S2) {
        name_label(ui, card, tile, at, inset, room);
    } else if tile.muted {
        let row = Rect::from_min_max(pos2(card.left(), card.bottom() - S1 - 20.0), card.max);
        let mark = Lane::new(ui, row, S1).start(20.0);
        let mark = Rect::from_min_size(mark.min, vec2(20.0, 20.0));
        painter.rect_filled(mark, R_XS, OVERLAY_LABEL);
        Icon::MicOff.paint(painter, mark.center(), 13.0, ON_FILL);
    }
    if tile.hand_raised {
        let row = Rect::from_min_size(
            card.min + vec2(0.0, hand_inset),
            vec2(card.width(), hand.y),
        );
        let mark = Lane::new(ui, row, hand_inset).end(hand.x);
        painter.rect_filled(mark, R_XS, theme::WARN);
        Icon::Hand.paint(painter, mark.center(), glyph, theme::PAGE);
    }
}

/// What the crossed microphone takes of the name label.
const MUTED_MARK: f32 = 20.0;

/// How far marks stand from a card's edge: closer on a small card.
fn inset(card: Rect) -> f32 {
    if card.width() < 240.0 { S2 } else { S3 }
}

/// The name in a corner of the card, at the reading edge, with a crossed microphone when muted.
/// A long name is cut to `room`.
fn name_label(ui: &Ui, card: Rect, tile: &Tile<'_>, at: Align, inset: f32, room: f32) {
    let painter = ui.painter();
    let mark = if tile.muted { MUTED_MARK } else { 0.0 };
    let label = if tile.is_you {
        Cow::Owned(format!("{name} (You)", name = tile.name))
    } else {
        Cow::Borrowed(tile.name)
    };
    let words = text::line(ui, &label, Type::Small, room);
    let height = 24.0_f32.max(words.size().y + S1);
    let top = match at {
        Align::Min => card.top() + inset,
        _ => card.bottom() - inset - height,
    };
    let row = Rect::from_min_size(pos2(card.left(), top), vec2(card.width(), height));
    let label = Lane::new(ui, row, inset).start(words.size().x + 2.0 * S2 + mark);
    painter.rect_filled(label, R_XS, OVERLAY_LABEL);
    let mut lane = Lane::new(ui, label, S2);
    if tile.muted {
        let slot = Lane::new(ui, lane.start(mark), 0.0).start(14.0);
        Icon::MicOff.paint(painter, slot.center(), 13.0, ON_FILL);
    }
    let at = pos2(lane.rest().left(), label.center().y - words.size().y / 2.0);
    painter.galley_with_override_text_color(at, words, ON_FILL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatars_come_in_the_drawn_sizes_and_never_fill_a_small_card() {
        let size = |w, h| avatar_size(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)));
        assert_eq!(size(964.0, 628.0), 112.0);
        assert_eq!(size(400.0, 300.0), 84.0);
        assert_eq!(size(174.0, 208.0), 64.0);
        assert_eq!(size(75.0, 75.0), 36.0);
        assert!(size(30.0, 30.0) < 20.0);
    }

    /// The boxes a card of this width draws in `fill`, for someone muted with their hand up.
    #[cfg(windows)]
    fn boxes(width: f32, at: Option<Align>, mirrored: bool, fill: Color32) -> Vec<Rect> {
        use crate::parts::layout::Form;
        let mut bench = crate::parts::testing::Bench::new(Form::Phone, mirrored);
        let tile = Tile {
            name: "Someone with a very long name that keeps going",
            video: None,
            muted: true,
            speaking: false,
            hand_raised: true,
            is_you: false,
        };
        let card = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 200.0));
        let output = bench.frame(|ui| card_marks(ui, card, &tile, false, at));
        let shapes = output.shapes.iter();
        shapes
            .filter_map(|shape| match &shape.shape {
                eframe::egui::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
                _ => None,
            })
            .collect()
    }

    #[cfg(windows)]
    #[test]
    fn a_card_of_any_width_shows_who_is_muted() {
        for width in [30.0, 45.0, 59.0, 70.0, 100.0, 400.0] {
            for at in [None, Some(Align::Min), Some(Align::Max)] {
                let marks = boxes(width, at, false, OVERLAY_LABEL);
                assert_eq!(marks.len(), 1, "{width} {at:?}");
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_name_at_the_top_stops_short_of_the_raised_hand() {
        for mirrored in [false, true] {
            for width in [110.0, 150.0, 360.0] {
                let name = boxes(width, Some(Align::Min), mirrored, OVERLAY_LABEL);
                let hand = boxes(width, Some(Align::Min), mirrored, theme::WARN);
                assert!(!name[0].intersects(hand[0]), "{width}: {name:?} {hand:?}");
            }
        }
    }
}

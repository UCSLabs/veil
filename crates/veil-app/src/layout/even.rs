//! The grid for a call where nobody's camera is on: cards of one size, as large as fit.
//!
//! With no picture to keep the shape of, equal cards are calmer than justified rows, which would
//! give the shorter row the larger cards.
use super::ASPECT;
use eframe::egui::{Rect, pos2, vec2};

/// `count` equal cards in input order, in the number of columns that makes them largest. A card is
/// never taller than `tallest` times its width, nor wider than a camera picture. A last row with
/// room to spare is centred, or widened to fill it with `fill_last`.
pub fn even(count: usize, area: Rect, gap: f32, tallest: f32, fill_last: bool) -> Vec<Rect> {
    if count == 0 || !area.is_finite() || area.width() <= 0.0 || area.height() <= 0.0 {
        return Vec::new();
    }
    let gap = gap
        .max(0.0)
        .min(area.width().min(area.height()) / (count + 1) as f32);
    let share = |side: f32, n: usize| (side - gap * (n - 1) as f32) / n as f32;
    let card = |columns: usize| {
        let width = share(area.width(), columns);
        let height = share(area.height(), count.div_ceil(columns)).min(width * tallest);
        vec2(width.min(height * ASPECT), height)
    };
    let mut columns = 1;
    for more in 2..=count {
        if card(more).x * card(more).y > card(columns).x * card(columns).y {
            columns = more;
        }
    }
    let (size, rows) = (card(columns), count.div_ceil(columns));
    let block = size.y * rows as f32 + gap * (rows - 1) as f32;
    let top = area.center().y - block / 2.0;
    (0..count)
        .map(|index| {
            let row = index / columns;
            let in_row = columns.min(count - row * columns);
            let width = if fill_last && in_row < columns {
                share(area.width(), in_row).min(size.y * ASPECT)
            } else {
                size.x
            };
            let row_width = width * in_row as f32 + gap * (in_row - 1) as f32;
            let left = area.center().x - row_width / 2.0;
            let at = pos2(
                left + (index % columns) as f32 * (width + gap),
                top + row as f32 * (size.y + gap),
            );
            Rect::from_min_size(at, vec2(width, size.y))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_people_make_three_and_two_as_drawn() {
        let stage = Rect::from_min_size(pos2(28.0, 72.0), vec2(1224.0, 628.0));
        let cards = even(5, stage, 12.0, 0.75, false);
        assert!(cards.iter().all(|c| c.size() == vec2(400.0, 300.0)));
        assert_eq!(cards[2].top(), cards[0].top());
        assert!(
            (cards[3].left() - 234.0).abs() < 0.01,
            "the pair is centred"
        );
    }

    #[test]
    fn five_people_on_a_phone_make_pairs_with_the_last_card_wide() {
        let stage = Rect::from_min_size(pos2(16.0, 92.0), vec2(358.0, 644.0));
        let cards = even(5, stage, 12.0, 4.0 / 3.0, true);
        assert_eq!(cards[0].width(), 173.0);
        assert_eq!(cards[1].top(), cards[0].top());
        assert!((cards[4].width() - 358.0).abs() < 0.01);
    }

    #[test]
    fn cards_stay_inside_and_apart_at_every_size() {
        for size in [
            vec2(1224.0, 628.0),
            vec2(328.0, 440.0),
            vec2(500.0, 60.0),
            vec2(1.0, 1.0),
        ] {
            let area = Rect::from_min_size(pos2(5.0, 7.0), size);
            for (tallest, fill) in [(0.75, false), (4.0 / 3.0, true)] {
                for count in 1..=32 {
                    let cards = even(count, area, 12.0, tallest, fill);
                    assert_eq!(cards.len(), count);
                    for (i, card) in cards.iter().enumerate() {
                        assert!(area.expand(0.01).contains_rect(*card), "{count} {card:?}");
                        assert!(card.height() <= card.width() * tallest + 0.01);
                        for other in &cards[i + 1..] {
                            assert!(!card.shrink(0.001).intersects(*other));
                        }
                    }
                }
            }
        }
        assert!(even(0, Rect::EVERYTHING, 12.0, 0.75, false).is_empty());
    }
}

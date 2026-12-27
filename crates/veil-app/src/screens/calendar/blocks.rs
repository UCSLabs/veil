//! Place and paint meeting blocks, including overlapping meetings.

use eframe::egui::{Color32, CornerRadius, Rect, Response, Ui};
use mailcraft_model::Event;
use mailcraft_time::{Date, DateTime};

use super::{DAY_MINUTES, words};
use crate::calendar::{self, Shown};
use crate::parts::layout::{Lane, focus_ring_inside, rtl};
use crate::parts::text::{self, Place};
use crate::theme::{LINE, LINK, MUTED, R_XS, RAISED_HOVER, S1, S2, TEXT, TILE, Type};

const EDGE_W: f32 = 3.0;
/// Narrower than this there is room only for dots; the tooltip has the words.
const MIN_WORDS_W: f32 = 28.0;

/// MailCraft's side-by-side columns for blocks that overlap: `spans` are `(start, end)` in
/// minutes, sorted by start; each block gets its column and the number of columns in its
/// cluster.
pub(super) fn pack_columns(spans: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut out = vec![(0usize, 1usize); spans.len()];
    let mut ends: Vec<i64> = Vec::new();
    let (mut cluster, mut cluster_end) = (0usize, i64::MIN);
    let close = |out: &mut Vec<(usize, usize)>, range: std::ops::Range<usize>, columns: usize| {
        for slot in out.iter_mut().take(range.end).skip(range.start) {
            slot.1 = columns.max(1);
        }
    };
    for (i, &(start, end)) in spans.iter().enumerate() {
        let end = end.max(start.saturating_add(1));
        if i > cluster && start >= cluster_end {
            close(&mut out, cluster..i, ends.len());
            ends.clear();
            cluster = i;
            cluster_end = i64::MIN;
        }
        let column = match ends.iter().position(|e| *e <= start) {
            Some(c) => c,
            None => {
                ends.push(end);
                ends.len() - 1
            }
        };
        if let Some(e) = ends.get_mut(column) {
            *e = end;
        }
        if let Some(slot) = out.get_mut(i) {
            slot.0 = column;
        }
        cluster_end = cluster_end.max(end);
    }
    close(&mut out, cluster..spans.len(), ends.len());
    out
}

/// The rows of the band above the hours: `ranges` are the first and last day columns each meeting
/// covers, in the order they are laid out. Each takes the first row free across all its days.
pub(super) fn band_rows(ranges: &[(usize, usize)]) -> Vec<usize> {
    let mut rows: Vec<Vec<(usize, usize)>> = Vec::new();
    ranges
        .iter()
        .map(|&(first, last)| {
            let free =
                |taken: &Vec<(usize, usize)>| taken.iter().all(|&(a, b)| last < a || b < first);
            let row = rows.iter().position(free).unwrap_or(rows.len());
            if row == rows.len() {
                rows.push(Vec::new());
            }
            rows[row].push((first, last));
            row
        })
        .collect()
}

/// The minutes of `day` that an occurrence covers, clipped to the day.
pub(super) fn span_on(shown: &Shown<'_>, day: Date) -> Option<(i64, i64)> {
    let midnight = DateTime::at_midnight(day);
    let start = midnight.minutes_until(shown.at.start).max(0);
    let end = midnight
        .minutes_until(shown.at.end)
        .min(DAY_MINUTES)
        .max(start);
    let touches =
        shown.at.start.date <= day && (shown.at.end > midnight || shown.at.start == midnight);
    (touches && start < DAY_MINUTES).then_some((start, end))
}

/// The band above the hours holds all-day meetings and timed meetings lasting a day or more.
pub(super) fn all_day_band(shown: &Shown<'_>) -> bool {
    shown.event.all_day || shown.at.start.minutes_until(shown.at.end) >= DAY_MINUTES
}

/// The mark of a meeting: yours, or one you were sent. The words beside it say which.
pub(super) fn colour_of(event: &Event) -> Color32 {
    if calendar::hosting(event) {
        LINK
    } else {
        MUTED
    }
}

/// The earliest start, at or after `end`, of a block whose share of the column's width
/// overlaps the share of the block in `column` of `columns`.
pub(super) fn next_start(
    spans: &[(i64, i64)],
    packed: &[(usize, usize)],
    (end, column, columns): (i64, usize, usize),
) -> Option<i64> {
    // Shares as fractions of the width, compared without rounding: a/b < c/d is a*d < c*b.
    let overlaps =
        |(c, n): (usize, usize)| c * columns < (column + 1) * n && column * n < (c + 1) * columns;
    spans
        .iter()
        .zip(packed)
        .filter(|((later, _), place)| *later >= end && overlaps(**place))
        .map(|((later, _), _)| *later)
        .min()
}

/// The lines under a block's title.
pub(super) fn details(item: &Shown<'_>, band: bool, twelve: bool) -> Vec<String> {
    match (band, item.event.all_day) {
        (true, true) => Vec::new(),
        (true, false) => words::band_times(item.at.start, item.at.end, twelve).to_vec(),
        (false, _) => vec![words::host(item.event)],
    }
}

/// A quiet block with the meeting's mark down its reading edge, the title and as many of
/// `details` as fit under it, or beside it when there is one line. One that is over is dimmer.
pub(super) fn paint_block(
    ui: &Ui,
    rect: Rect,
    item: &Shown<'_>,
    details: &[String],
    response: &Response,
    past: bool,
) {
    let mut rect = rect;
    // A hairline of the page between a block and the hour it starts on.
    rect.min.y = (rect.min.y + 1.0).min(rect.max.y);
    let flat = CornerRadius::same(R_XS);
    let corners = if rtl() {
        CornerRadius {
            ne: 0,
            se: 0,
            ..flat
        }
    } else {
        CornerRadius {
            nw: 0,
            sw: 0,
            ..flat
        }
    };
    let fill = if response.hovered() {
        RAISED_HOVER
    } else {
        TILE
    };
    ui.painter().rect_filled(rect, corners, fill);
    let mut lane = Lane::new(rect, 0.0);
    let edge = lane.start(EDGE_W);
    let mark = if past { LINE } else { colour_of(item.event) };
    ui.painter().rect_filled(edge, 0, mark);
    lane.start(S2);
    lane.end(S1);
    let room = lane.rest();
    let title = text::line(ui, &item.event.title, Type::Button, room.width());
    let line_h = title.size().y;
    if room.width() >= MIN_WORDS_W && rect.height() >= line_h * 0.7 {
        let top = rect.min.y + ((rect.height() - line_h) / 2.0).min(S1);
        let mut line = room;
        line.min.y = top;
        line.max.y = top + line_h;
        let title_w = title.size().x;
        text::paint(
            ui,
            line,
            title,
            Place::Start,
            if past { MUTED } else { TEXT },
        );
        let below = rect.max.y - line.max.y;
        let mut under = line;
        for (i, detail) in details.iter().enumerate() {
            let words = text::line(ui, detail, Type::Small, room.width());
            let height = words.size().y;
            if below >= (i + 1) as f32 * height {
                under.min.y = under.max.y;
                under.max.y = under.min.y + height;
                text::paint(ui, under, words, Place::Start, MUTED);
            } else {
                // One line is all there is: the first detail goes after the title.
                let mut beside = Lane::new(line, 0.0);
                beside.start(title_w + S2);
                if i == 0 && beside.rest().width() >= height * 3.0 {
                    let words = text::line(ui, detail, Type::Small, beside.rest().width());
                    text::paint(ui, beside.rest(), words, Place::Start, MUTED);
                }
                break;
            }
        }
    }
    focus_ring_inside(ui, response, rect, R_XS);
}

/// All of a meeting in words, for its tooltip and for a screen reader.
pub(super) fn describe(item: &Shown<'_>, twelve: bool) -> String {
    let when = words::when(
        item.at.start,
        item.at.end,
        item.event.all_day,
        twelve,
        calendar::today(),
    );
    let who = words::host_and_people(item.event);
    format!("{}\n{when}\n{who}", item.event.title)
}

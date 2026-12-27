//! The day or the week by the hour: the days' names, what lasts all day, and the hours to book
//! a meeting into.
//!
//! Invariants:
//! - A free time offers to book only under the pointer or the keyboard, so an empty day is empty.
//! - Working hours are told by firmer hour lines, not by a tint over the page.

use eframe::egui::{
    self, CornerRadius, Rangef, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use mailcraft_model::Id;
use mailcraft_time::{Date, DateTime};

use super::{DAY_MINUTES, View, blocks, calendar_button, words, zoom};
use crate::calendar::{self, Settings, Shown};
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::parts::layout::{Lane, focus_ring_inside, rtl};
use crate::parts::text::{self, Place};
use crate::theme::{LINE, LINK, MUTED, R_XS, S1, S2, S3, S4, SURFACE, TILE, Type};

const GUTTER_W: f32 = 56.0;
const DAY_HEAD_H: f32 = 28.0;
/// The height of one step of the time scale. An hour is two of them unless that is changed.
const ROW_H: f32 = 26.0;
/// Room over the first hour's line for its label.
const TOP: f32 = 12.0;
const MIN_BLOCK_H: f32 = 22.0;
const MIN_CLICKABLE_H: f32 = 6.0;

// Give very short meetings space before packing so they can sit beside the next meeting
// when their click targets would otherwise overlap.
pub(super) fn clickable_span((start, end): (i64, i64), hour_h: f32) -> (i64, i64) {
    let min_minutes = ((MIN_CLICKABLE_H + 2.0) * 60.0 / hour_h).ceil() as i64;
    (start, end.max(start + min_minutes).min(DAY_MINUTES))
}
/// Most blocks laid out in one day column or in the band above the hours.
const MAX_BLOCKS: usize = 200;
const ALL_DAY_ROW_H: f32 = 28.0;
const MULTI_DAY_ROW_H: f32 = 64.0;
/// Rows shown before the band scrolls.
const BAND_MAX_ROWS: f32 = 3.0;

pub(super) enum Selection {
    Meeting(Id, Date),
    Slot(DateTime),
}

pub(super) fn show(
    view: &mut View,
    settings: &Settings,
    ui: &mut Ui,
    days: &[Date],
    shown: &[Shown<'_>],
) -> Option<Selection> {
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let columns = Columns::new(ui.max_rect(), days.len());
    if days.len() > 1 {
        ui.add_space(S3);
        day_headers(ui, &columns, days);
    } else {
        ui.add_space(S1);
    }
    let (band, timed): (Vec<&Shown<'_>>, Vec<&Shown<'_>>) =
        shown.iter().partition(|s| blocks::all_day_band(s));
    let picked = day_band(settings, ui, &columns, days, &band);
    let in_hours = hour_grid(view, settings, ui, &columns, days, &timed);
    picked.or(in_hours)
}

/// Where each day's column is: the hours at the reading edge, then the days in equal widths.
struct Columns {
    gutter: Rangef,
    days: Rangef,
    width: f32,
    n: usize,
    rtl: bool,
}

impl Columns {
    fn new(area: Rect, n: usize) -> Self {
        let mut lane = Lane::new(area, 0.0);
        let gutter = lane.start(GUTTER_W).x_range();
        let days = lane.rest().x_range();
        Self {
            gutter,
            days,
            width: (days.span() / n.max(1) as f32).max(20.0),
            n,
            rtl: rtl(),
        }
    }

    /// The width from `start` to `end` past the first day's edge, in reading order.
    fn part(&self, start: f32, end: f32) -> Rangef {
        if self.rtl {
            Rangef::new(self.days.max - end, self.days.max - start)
        } else {
            Rangef::new(self.days.min + start, self.days.min + end)
        }
    }

    /// The columns of the days from `first` to `last`.
    fn span(&self, first: usize, last: usize) -> Rangef {
        self.part(first as f32 * self.width, (last + 1) as f32 * self.width)
    }

    /// The hairlines between one day and the next.
    fn paint_dividers(&self, ui: &Ui, y: Rangef) {
        for i in 1..self.n {
            let x = self.span(i, i);
            let x = if self.rtl { x.max } else { x.min };
            ui.painter().vline(x, y, Stroke::new(1.0, TILE));
        }
    }
}

/// The days' names over their columns, today's in the link colour and heavier.
fn day_headers(ui: &mut Ui, cols: &Columns, days: &[Date]) {
    let size = vec2(ui.available_width(), DAY_HEAD_H * zoom(ui));
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let today = calendar::today();
    for (i, day) in days.iter().enumerate() {
        let cell = Rect::from_x_y_ranges(cols.span(i, i), row.y_range());
        let (role, ink) = if *day == today {
            (Type::Button, LINK)
        } else {
            (Type::Small, MUTED)
        };
        let id = ui.scope_id().with(("calendar-day-name", day));
        ui.interact(cell, id, Sense::hover()).widget_info(|| {
            let mut name = words::day(*day, today);
            if *day == today {
                name = format!("{name}, {}", tr("Today"));
            }
            WidgetInfo::labeled(Role::Label, true, name)
        });
        let name = text::line(ui, &words::day_short(*day), role, cell.width() - S1);
        text::paint(ui, cell, name, Place::Middle, ink);
    }
}

/// Bars across the days covered by all-day and long timed meetings, above the hour slots.
fn day_band(
    settings: &Settings,
    ui: &mut Ui,
    cols: &Columns,
    days: &[Date],
    band: &[&Shown<'_>],
) -> Option<Selection> {
    let mut items: Vec<(&Shown<'_>, (usize, usize))> = band
        .iter()
        .filter_map(|&s| {
            let on = |day: &Date| blocks::span_on(s, *day).is_some();
            Some((s, (days.iter().position(on)?, days.iter().rposition(on)?)))
        })
        .take(MAX_BLOCKS)
        .collect();
    if items.is_empty() {
        return None;
    }
    // The longest first among those starting together, so each keeps one row across its days.
    items.sort_by_key(|(s, (first, last))| {
        (*first, std::cmp::Reverse(*last), s.at.start, s.event.id)
    });
    let ranges: Vec<_> = items.iter().map(|(_, range)| *range).collect();
    let rows = blocks::band_rows(&ranges);
    let count = rows.iter().max().map_or(0, |row| row + 1);
    let heading = if items.iter().any(|(item, _)| item.event.all_day) {
        tr("All day")
    } else {
        tr("Days")
    };
    let row_h = zoom(ui)
        * if items.iter().any(|(item, _)| !item.event.all_day) {
            MULTI_DAY_ROW_H
        } else {
            ALL_DAY_ROW_H
        };
    let now = calendar::local_now();
    let twelve = settings.twelve_hour;
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .id_salt("calendar-all-day")
        .max_height(row_h * BAND_MAX_ROWS)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let size = vec2(ui.available_width(), count as f32 * row_h);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut label = Rect::from_x_y_ranges(cols.gutter, rect.y_range());
            label.max.y = label.min.y + zoom(ui) * ALL_DAY_ROW_H;
            let heading = text::line(ui, heading, Type::Small, label.width() - S1);
            text::paint(ui, label, heading, Place::Start, MUTED);
            for ((item, (first, last)), row) in items.iter().zip(&rows) {
                let y = rect.min.y + *row as f32 * row_h;
                let block = Rect::from_x_y_ranges(
                    cols.span(*first, *last).shrink(S1 / 2.0),
                    Rangef::new(y, y + row_h - 2.0),
                );
                let id = ("calendar-all-day", item.event.id, item.at.day);
                let details = blocks::details(item, true, twelve);
                let past = item.at.end <= now;
                if meeting(
                    ui,
                    block,
                    ui.scope_id().with(id),
                    item,
                    &details,
                    twelve,
                    past,
                ) {
                    clicked = Some(Selection::Meeting(item.event.id, item.at.day));
                }
            }
        });
    ui.add_space(S1);
    clicked
}

/// A meeting's block, its name, tooltip and focus. Returns whether it was pressed.
fn meeting(
    ui: &Ui,
    block: Rect,
    id: egui::Id,
    item: &Shown<'_>,
    details: &[String],
    twelve: bool,
    past: bool,
) -> bool {
    let all = blocks::describe(item, twelve);
    let response = calendar_button(ui, block, id, &all.replace('\n', ", "));
    blocks::paint_block(ui, block, item, details, &response, past);
    crate::i18n::hover_text(response, &all).clicked()
}

/// The offer to book a free time, in `slot`.
fn paint_offer(ui: &Ui, slot: Rect, start: DateTime, settings: &Settings, week: bool) {
    let rect = slot.shrink2(vec2(S1, 1.0));
    ui.painter().rect_filled(rect, R_XS, SURFACE);
    let mut outline = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut outline,
        egui::epaint::RoundedRect::new(rect.shrink(0.5), CornerRadius::same(R_XS)),
    );
    if let Some(&first) = outline.first() {
        outline.push(first);
    }
    let dashes = egui::Shape::dashed_line(&outline, Stroke::new(1.0, LINK), 6.0, 4.0);
    ui.painter().extend(dashes);
    let mut lane = Lane::new(rect, S2);
    let label = if week {
        tr("Book").to_owned()
    } else {
        let time = start.time_short(settings.twelve_hour);
        trf("Book {time}", &[("time", &time)])
    };
    let icon = lane.start(S4);
    let label = text::line(ui, &label, Type::Secondary, lane.rest().width() - S1);
    if rect.height() < label.size().y * 0.9 {
        return;
    }
    Icon::Plus.paint(ui.painter(), icon.center(), 12.0, LINK);
    lane.start(S1);
    if !label.elided {
        text::paint(ui, lane.rest(), label, Place::Start, LINK);
    }
}

fn hour_grid(
    view: &mut View,
    settings: &Settings,
    ui: &mut Ui,
    cols: &Columns,
    days: &[Date],
    shown: &[&Shown<'_>],
) -> Option<Selection> {
    let scale = i64::from(settings.time_scale.max(1));
    let hour_h = ROW_H * zoom(ui) * 60.0 / scale as f32;
    let height = hour_h * 24.0 + 2.0 * TOP;
    let now = calendar::local_now();
    let today = now.date;
    let twelve = settings.twelve_hour;
    let (work_start, work_end) = (
        i64::from(settings.work_start) * 60,
        i64::from(settings.work_end) * 60,
    );
    let y_of = |top: f32, minute: i64| top + minute as f32 / 60.0 * hour_h;

    let mut area = egui::ScrollArea::vertical()
        .id_salt("calendar-hours")
        .auto_shrink([false, false]);
    if view.scrolled_for != Some(settings.time_scale) {
        area = area.vertical_scroll_offset(work_start as f32 / 60.0 * hour_h);
        view.scrolled_for = Some(settings.time_scale);
    }
    let mut clicked_slot = None;
    let mut clicked_event = None;
    area.show(ui, |ui| {
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let top = rect.min.y + TOP;
        let seen = ui.clip_rect();

        for row in 0..=DAY_MINUTES / scale {
            let minute = row * scale;
            let y = y_of(top, minute);
            // Half hours are left out, as the hours are enough to read by; a finer scale that
            // the person chose shows its steps.
            let on_hour = minute % 60 == 0;
            if y < seen.min.y - hour_h || y > seen.max.y + hour_h || !(on_hour || scale < 30) {
                continue;
            }
            for (i, day) in days.iter().enumerate() {
                let working = settings.work_days.contains(&day.weekday())
                    && (work_start..=work_end).contains(&minute);
                let line = if working && on_hour { LINE } else { TILE };
                let x = cols.span(i, i);
                ui.painter().hline(x, y, Stroke::new(1.0, line));
            }
            if let (true, Ok(hour)) = (on_hour, u8::try_from(minute / 60 % 24)) {
                let label = if twelve {
                    let (hour12, half) =
                        ((hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" });
                    format!("{hour12} {half}")
                } else {
                    mailcraft_time::time_short(hour, 0, false)
                };
                let label = text::line(ui, &label, Type::Small, cols.gutter.span() - S1);
                let mut place = Rect::from_x_y_ranges(cols.gutter, Rangef::point(y));
                place = place.expand2(vec2(0.0, label.size().y / 2.0));
                text::paint(ui, place, label, Place::Start, MUTED);
            }
        }
        cols.paint_dividers(ui, Rangef::new(top, y_of(top, DAY_MINUTES)));

        // Place the slot targets first so the meeting buttons take precedence where they overlap.
        let snap = scale.min(30);
        for (i, day) in days.iter().enumerate() {
            for minute in (0..DAY_MINUTES).step_by(snap as usize) {
                let slot = Rect::from_x_y_ranges(
                    cols.span(i, i),
                    Rangef::new(y_of(top, minute), y_of(top, minute + snap)),
                );
                if !slot.intersects(seen) {
                    continue;
                }
                let start = DateTime::at_midnight(*day).add_minutes(minute);
                let label = trf(
                    "New meeting, {day}, {time}",
                    &[
                        ("day", &words::day(*day, today)),
                        ("time", &start.time_short(twelve)),
                    ],
                );
                let id = ui.scope_id().with(("calendar-slot", day, minute));
                let response = calendar_button(ui, slot, id, &label);
                if response.hovered() || response.has_focus() {
                    paint_offer(ui, slot, start, settings, days.len() > 1);
                }
                focus_ring_inside(ui, &response, slot.shrink2(vec2(S1, 1.0)), R_XS);
                if response.clicked() {
                    clicked_slot = Some(start);
                }
            }
        }

        // The meetings, side by side where they overlap.
        for (i, day) in days.iter().enumerate() {
            let mut blocks: Vec<(&Shown<'_>, (i64, i64))> = shown
                .iter()
                .filter_map(|&s| {
                    blocks::span_on(s, *day).map(|span| (s, clickable_span(span, hour_h)))
                })
                .take(MAX_BLOCKS)
                .collect();
            blocks.sort_by_key(|(_, span)| *span);
            let spans: Vec<(i64, i64)> = blocks.iter().map(|(_, span)| *span).collect();
            let packed = blocks::pack_columns(&spans);
            for ((item, (start, end)), &(column, columns)) in blocks.iter().zip(&packed) {
                let lane = (cols.width - 2.0 * S1) / columns as f32;
                let inset = (lane * 0.2).min(2.0);
                let x = i as f32 * cols.width + S1 + column as f32 * lane;
                // Keep the leading edge at the actual time, including in the last minute.
                let y0 = y_of(top, *start);
                // A short meeting grows to be readable, but never under the next block it
                // shares width with.
                let next_top = blocks::next_start(&spans, &packed, (*end, column, columns))
                    .map_or(y_of(top, DAY_MINUTES), |later| y_of(top, later) - 1.0);
                let y1 = (y_of(top, *end) - 1.0)
                    .max((y0 + MIN_BLOCK_H * zoom(ui)).min(next_top))
                    .max(y0);
                let block =
                    Rect::from_x_y_ranges(cols.part(x, x + lane - inset), Rangef::new(y0, y1));
                let id = ("calendar-block", item.event.id, item.at.day, *day);
                let details = blocks::details(item, false, twelve);
                let past = item.at.end <= now;
                if meeting(
                    ui,
                    block,
                    ui.scope_id().with(id),
                    item,
                    &details,
                    twelve,
                    past,
                ) {
                    clicked_event = Some((item.event.id, item.at.day));
                }
            }
        }

        // The time now: a line across today.
        if let Some(i) = days.iter().position(|d| *d == today) {
            let y = y_of(top, i64::from(now.minutes_of_day()));
            let x = cols.span(i, i);
            ui.painter().hline(x, y, Stroke::new(1.0, LINK));
            let start = if cols.rtl { x.max } else { x.min };
            ui.painter().circle_filled(pos2(start, y), 3.0, LINK);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(30));
        }
    });
    clicked_event
        .map(|(id, day)| Selection::Meeting(id, day))
        .or_else(|| clicked_slot.map(Selection::Slot))
}

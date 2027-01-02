//! The call stats: a small table over the top corner of the stage, or a sheet on the phone, for
//! debugging a call.
//!
//! Purpose: per person, how their link is doing (path, round trip, loss, bit rate down and
//! up), what their video arrives as (size and frame rate) and how loud their sound arrives;
//! for you, your microphone level after its volume. A shared screen gets a row of its own
//! under its sharer: what it arrives as, or for yours, what it goes out as and its bit rate.
//! A forwarder link carries everyone, so it gets its own row. The engine measures once a
//! second (`engine/stats.rs`).
//!
//! Invariants:
//! - Off by default; Call stats under More or Ctrl+Shift+D (⇧⌘D on macOS) turns
//!   it on and off.
//! - It only reads. Nothing shown here is sent anywhere.
//! - On the phone the table fits the screen: the paths are short and the names give way. Only text
//!   too large for that makes it scroll sideways.
//! - A number not measured yet shows as "-", never as zero.
//! - A level at or below the meter's floor (-60 dBFS) shows as "quiet", not as a number.

use std::collections::HashMap;
use std::time::Duration;

use eframe::egui::{self, Color32, Frame, Margin, Rect, Stroke, pos2, vec2};

use crate::engine::screen_key;
use crate::engine::stats::{LinkRow, Stats, VideoRow};
use crate::model::{Call, LinkPath};
use crate::parts::layout::{column, rtl};
use crate::parts::overlay::{DIALOG, overlay as over};
use crate::parts::text;
use crate::theme::{LINE, MUTED, R_MD, S2, S3, S4, SURFACE, TEXT, Type};

/// What the overlay shows, gathered by the call screen.
pub struct Shown<'a> {
    pub call: &'a Call,
    pub stats: &'a Stats,
    /// Each person's received sound level, 0 to 1.
    pub levels: &'a HashMap<u32, f32>,
    /// Your microphone level, 0 to 1, or `None` while muted.
    pub mic: Option<f32>,
    /// You are sharing your screen now.
    pub sharing: bool,
}

pub fn overlay(ui: &egui::Ui, area: Rect, shown: &Shown<'_>) {
    // The area below starts with a direction of its own.
    let mirrored = rtl(ui);
    let pos = if mirrored {
        pos2(area.right() - S3, area.top() + S3)
    } else {
        area.min + vec2(S3, S3)
    };
    let pivot = if mirrored {
        egui::Align2::RIGHT_TOP
    } else {
        egui::Align2::LEFT_TOP
    };
    egui::Area::new(ui.scope_id().with("call_stats"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(R_MD)
                .inner_margin(Margin::same(S4 as i8))
                .show(ui, |ui| table(ui, shown, HEADERS.len(), mirrored));
        });
}

/// The phone's sheet: how each person's link does, without the columns a narrow screen has no
/// room for. Returns false once it is closed.
pub fn sheet(ui: &egui::Ui, shown: &Shown<'_>) -> bool {
    let mirrored = rtl(ui);
    over(ui, "call-stats", "Call stats", "Done", DIALOG, |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("call-stats-table")
            .show(ui, |ui| table(ui, shown, LINK_COLUMNS, mirrored));
        let up = rate_for(sent(shown.stats));
        text::centred(ui, &format!("You send {up}"), Type::Small, MUTED);
    })
}

const HEADERS: [&str; 8] = [
    "",
    "Path",
    "Round trip",
    "Loss",
    "Down",
    "Up",
    "Video",
    "Sound",
];
/// How many of the columns say how a link does.
const LINK_COLUMNS: usize = 4;

/// What you send over every link together.
fn sent(stats: &Stats) -> Option<u32> {
    stats
        .links
        .iter()
        .filter_map(|link| link.up_kbps)
        .reduce(|a, b| a.saturating_add(b))
}

/// How a link is said where there is little room.
fn short_path(path: LinkPath) -> &'static str {
    match path {
        LinkPath::Punched => "Punched",
        LinkPath::Forwarder => "Forwarder",
        other => other.label(),
    }
}

/// The least room for a name on the phone.
const LEAST_NAME: f32 = 64.0;

/// The room for the names once the other columns have theirs.
fn name_room(ui: &egui::Ui, rows: &[Vec<String>], columns: usize) -> f32 {
    let wide = |words: &str, role| text::line(ui, words, role, f32::INFINITY).size().x;
    let others: f32 = (1..columns)
        .map(|idx| {
            let cells = rows.iter().map(|row| wide(&row[idx], Type::Small));
            cells.fold(wide(HEADERS[idx], Type::Section), f32::max) + S4
        })
        .sum();
    (ui.available_width() - others).max(LEAST_NAME)
}

/// One cell. The first in a row is whose row it is.
fn cell(ui: &mut egui::Ui, words: &str, role: Type, colour: Color32) {
    let font = text::font(ui, role);
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(colour)).extend());
}

/// The first `columns` columns for everyone. `mirrored` is the screen's direction.
fn table(ui: &mut egui::Ui, shown: &Shown<'_>, columns: usize, mirrored: bool) {
    if shown.call.demo {
        let line = "Stats need a real call; this one is simulated.";
        text::muted(ui, line, Type::Small);
        return;
    }
    let all = columns == HEADERS.len();
    let rows = rows(shown, all);
    let names = if all {
        f32::INFINITY
    } else {
        name_room(ui, &rows, columns)
    };
    // In a language read from the right the columns are laid out last to first.
    let layout = column(false);
    let draw = |ui: &mut egui::Ui| {
        egui::Grid::new("call_stats_grid")
            .spacing(vec2(S4, S2))
            .min_row_height(0.0)
            .show(ui, |ui| {
                for idx in column_order(columns, mirrored) {
                    cell(ui, HEADERS[idx], Type::Section, MUTED);
                }
                ui.end_row();
                for cells in &rows {
                    for idx in column_order(columns, mirrored) {
                        if idx == 0 {
                            name_cell(ui, &cells[0], names);
                        } else {
                            cell(ui, &cells[idx], Type::Small, TEXT);
                        }
                    }
                    ui.end_row();
                }
            });
    };
    ui.with_layout(layout, draw);
}

/// Everyone's rows, with a cell for each of [`HEADERS`]. Without `all`, only what the phone has room
/// for: the links, said in short.
fn rows(shown: &Shown<'_>, all: bool) -> Vec<Vec<String>> {
    let path = |path: LinkPath| if all { path.label() } else { short_path(path) };
    let mut rows = Vec::new();
    let up = sent(shown.stats);
    let you = vec![
        "You".to_owned(),
        dash(),
        dash(),
        dash(),
        dash(),
        rate_for(up),
        dash(),
        shown.mic.map_or_else(|| "muted".to_owned(), level_for),
    ];
    if all {
        rows.push(you);
    }
    if let Some(out) = shown.stats.screen_out.filter(|_| all && shown.sharing) {
        let mut cells = screen_cells_for("Your screen", Some(&out.video));
        cells[5] = rate_for(out.kbps);
        rows.push(cells);
    }
    for person in shown.call.participants.iter().filter(|p| !p.is_you) {
        let link = shown.stats.links.iter().find(|l| l.id == Some(person.id));
        let mut cells = link_cells_for(&person.name, path(person.path), link);
        cells.push(video_for(shown.stats.video.get(&person.id)));
        cells.push(
            shown
                .levels
                .get(&person.id)
                .copied()
                .map_or_else(dash, level_for),
        );
        rows.push(cells);
        let screen = shown.stats.video.get(&screen_key(person.id));
        if let Some(screen) = screen.filter(|_| all) {
            let short = short_name(&person.name);
            let name = format!("{short} screen");
            let cells = screen_cells_for(&name, Some(screen));
            rows.push(cells);
        }
    }
    for link in shown.stats.links.iter().filter(|l| l.id.is_none()) {
        let mut cells = link_cells_for("Forwarder", path(link.path), Some(link));
        cells.extend([dash(), dash()]);
        rows.push(cells);
    }
    rows
}

/// A name in `room`, cut with "…" and whole for a screen reader.
fn name_cell(ui: &mut egui::Ui, name: &str, room: f32) {
    let words = text::line(ui, name, Type::Button, room);
    let (rect, response) = ui.allocate_exact_size(words.size(), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    text::paint(ui, rect, words, text::Place::Start, TEXT);
}

fn column_order(len: usize, rtl: bool) -> Vec<usize> {
    if rtl {
        (0..len).rev().collect()
    } else {
        (0..len).collect()
    }
}

/// Name, path (with ", IPv6" for a link over IPv6), RTT, loss, down and up for one row.
fn link_cells_for(name: &str, path: &str, link: Option<&LinkRow>) -> Vec<String> {
    let path = if link.is_some_and(|l| l.ipv6) {
        format!("{path}, IPv6")
    } else {
        path.to_string()
    };
    let mut cells = vec![short_name(name), path];
    match link {
        Some(l) => cells.extend([
            ms_for(l.rtt),
            loss_for(l.loss),
            rate_for(l.down_kbps),
            rate_for(l.up_kbps),
        ]),
        // Through a forwarder the numbers are on its row.
        None => cells.extend([dash(), dash(), dash(), dash()]),
    }
    cells
}

/// A shared screen's row: its name and video; its link is on its sharer's row.
fn screen_cells_for(name: &str, video_row: Option<&VideoRow>) -> Vec<String> {
    let mut cells = vec![name.to_string()];
    cells.extend([dash(), dash(), dash(), dash(), dash()]);
    cells.push(video_for(video_row));
    cells.push(dash());
    cells
}

fn dash() -> String {
    String::from("-")
}

/// A name cut to 16 characters, so a long one does not stretch the table.
pub fn short_name(name: &str) -> String {
    if name.chars().count() <= 16 {
        return name.to_string();
    }
    let mut cut: String = name.chars().take(15).collect();
    cut.push('…');
    cut
}

fn ms_for(rtt: Duration) -> String {
    let n = rtt.as_millis().to_string();
    format!("{n} ms")
}

fn loss_for(loss: Option<f32>) -> String {
    loss.map_or_else(dash, |l| {
        let n = format!("{l:.1}");
        format!("{n}%")
    })
}

fn rate_for(kbps: Option<u32>) -> String {
    match kbps {
        None => dash(),
        Some(k) if k >= 1_000 => {
            let n = format!("{:.1}", f64::from(k) / 1_000.0);
            format!("{n} Mbit/s")
        }
        Some(k) => {
            let n = k.to_string();
            format!("{n} kbit/s")
        }
    }
}

fn video_for(row: Option<&VideoRow>) -> String {
    match row {
        None => dash(),
        Some(v) => match v.fps {
            Some(fps) => format!("{}x{} {fps:.0} fps", v.width, v.height),
            None => format!("{}x{}", v.width, v.height),
        },
    }
}

/// A meter level (0 to 1 on a 60 dB scale, `media::meter`) as dB below full scale.
/// The meter stops at -60 dBFS, so anything that would read -60 or lower is "quiet": a
/// quiet room, a pause, or a smoothed level still falling towards silence.
fn level_for(level: f32) -> String {
    let db = (level.min(1.0) * 60.0 - 60.0).round();
    if db <= -60.0 {
        return "quiet".to_owned();
    }
    let db_str = format!("{db:.0}");
    format!("{db_str} dB")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_plainly() {
        {
            assert_eq!(ms_for(Duration::from_micros(23_400)), "23 ms");
            assert_eq!(loss_for(None), "-");
            assert_eq!(loss_for(Some(0.54)), "0.5%");
            assert_eq!(rate_for(None), "-");
            assert_eq!(rate_for(Some(820)), "820 kbit/s");
            assert_eq!(rate_for(Some(1_260)), "1.3 Mbit/s");
            assert_eq!(level_for(0.0), "quiet");
            assert_eq!(
                level_for(0.004),
                "quiet",
                "the meter's floor is not a reading"
            );
            assert_eq!(level_for(0.02), "-59 dB");
            assert_eq!(level_for(1.0), "0 dB");
            assert_eq!(level_for(0.5), "-30 dB");
        }
    }

    #[test]
    fn video_shows_size_then_rate() {
        {
            assert_eq!(video_for(None), "-");
            let mut row = VideoRow {
                width: 1280,
                height: 720,
                fps: None,
            };
            assert_eq!(video_for(Some(&row)), "1280x720");
            row.fps = Some(29.7);
            assert_eq!(video_for(Some(&row)), "1280x720 30 fps");
        }
    }

    #[test]
    fn a_screen_row_lines_up_with_the_headings() {
        let row = VideoRow {
            width: 1920,
            height: 1080,
            fps: Some(15.0),
        };
        let cells = screen_cells_for("Your screen", Some(&row));
        assert_eq!(cells.len(), HEADERS.len(), "one cell per heading");
        assert_eq!(cells[6], "1920x1080 15 fps");
    }

    #[test]
    fn long_names_are_cut() {
        assert_eq!(short_name("Jo"), "Jo");
        assert_eq!(short_name("Bartholomew Smithson"), "Bartholomew Smi…");
        assert_eq!(short_name("Bartholomew Smithson").chars().count(), 16);
    }

    #[test]
    fn rtl_column_order_mirrors_eight_column_rows() {
        assert_eq!(
            column_order(HEADERS.len(), false),
            vec![0, 1, 2, 3, 4, 5, 6, 7]
        );
        assert_eq!(
            column_order(HEADERS.len(), true),
            vec![7, 6, 5, 4, 3, 2, 1, 0]
        );
        let mut link = link_cells_for("Alex", "Direct", None);
        link.extend([dash(), dash()]);
        assert_eq!(link.len(), HEADERS.len());
        let screen = screen_cells_for("Your screen", None);
        assert_eq!(screen.len(), HEADERS.len());
    }
}

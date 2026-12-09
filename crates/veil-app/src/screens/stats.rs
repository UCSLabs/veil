//! The call stats overlay: a small table over the top left of the stage, for debugging a call.
//!
//! Purpose: per person, how their link is doing (path, round trip, loss, bit rate down and
//! up), what their video arrives as (size and frame rate) and how loud their sound arrives;
//! for you, your microphone level after its volume. A shared screen gets a row of its own
//! under its sharer: what it arrives as, or for yours, what it goes out as and its bit rate.
//! A forwarder link carries everyone, so it gets its own row. The engine measures once a
//! second (`engine/stats.rs`).
//!
//! Invariants:
//! - Off by default; the Stats button in the top bar or Ctrl+Shift+D (⇧⌘D on macOS) turns
//!   it on and off.
//! - It only reads. Nothing shown here is sent anywhere.
//! - A number not measured yet shows as "-", never as zero.
//! - A level at or below the meter's floor (-60 dBFS) shows as "quiet", not as a number.

use std::collections::HashMap;
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, Rect, pos2, vec2};

use crate::engine::screen_key;
use crate::engine::stats::{LinkRow, Stats, VideoRow};
use crate::model::Call;
use crate::theme::MUTED;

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
    let pos = if crate::i18n::is_rtl() {
        pos2(area.right() - 8.0, area.top() + 8.0)
    } else {
        area.min + vec2(8.0, 8.0)
    };
    let pivot = if crate::i18n::is_rtl() {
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
            egui::Frame::new()
                .fill(Color32::from_black_alpha(210))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| table(ui, shown));
        });
}

const HEADERS: [&str; 8] = ["", "Path", "RTT", "Loss", "Down", "Up", "Video", "Sound"];

fn table(ui: &mut egui::Ui, shown: &Shown<'_>) {
    let rtl = crate::i18n::is_rtl();
    let text = |ui: &mut egui::Ui, s: &str| {
        crate::i18n::ui_nowrap_label(ui, s, |rt| rt.monospace().size(11.5).color(Color32::WHITE));
    };
    let head = |ui: &mut egui::Ui, s: &str| {
        crate::i18n::ui_nowrap_label(ui, crate::i18n::tr(s), |rt| {
            rt.monospace().size(11.5).color(MUTED)
        });
    };
    if shown.call.demo {
        head(ui, "Stats need a real call; this one is simulated.");
        return;
    }
    egui::Grid::new("call_stats_grid")
        .spacing(vec2(14.0, 3.0))
        .show(ui, |ui| {
            for idx in column_order(HEADERS.len(), rtl) {
                head(ui, HEADERS[idx]);
            }
            ui.end_row();
            let up: Option<u32> = shown
                .stats
                .links
                .iter()
                .filter_map(|l| l.up_kbps)
                .reduce(|a, b| a.saturating_add(b));
            let you = [
                crate::i18n::tr("You").to_owned(),
                dash(),
                dash(),
                dash(),
                dash(),
                rate_for(up),
                dash(),
                shown
                    .mic
                    .map_or_else(|| crate::i18n::tr("muted").to_owned(), level_for),
            ];
            emit_cells(ui, &you, rtl, text);
            if let Some(out) = shown.stats.screen_out.filter(|_| shown.sharing) {
                let mut cells = screen_cells_for(crate::i18n::tr("Your screen"), Some(&out.video));
                cells[5] = rate_for(out.kbps);
                emit_cells(ui, &cells, rtl, text);
            }
            for person in shown.call.participants.iter().filter(|p| !p.is_you) {
                let link = shown.stats.links.iter().find(|l| l.id == Some(person.id));
                let mut cells =
                    link_cells_for(&person.name, crate::i18n::tr(person.path.label()), link);
                cells.push(video_for(shown.stats.video.get(&person.id)));
                cells.push(
                    shown
                        .levels
                        .get(&person.id)
                        .copied()
                        .map_or_else(dash, level_for),
                );
                emit_cells(ui, &cells, rtl, text);
                if let Some(screen) = shown.stats.video.get(&screen_key(person.id)) {
                    let short = short_name(&person.name);
                    let name = crate::i18n::trf("{name} screen", &[("name", &short)]);
                    let cells = screen_cells_for(&name, Some(screen));
                    emit_cells(ui, &cells, rtl, text);
                }
            }
            for link in shown.stats.links.iter().filter(|l| l.id.is_none()) {
                let mut cells = link_cells_for(
                    crate::i18n::tr("Forwarder"),
                    crate::i18n::tr(link.path.label()),
                    Some(link),
                );
                cells.extend([dash(), dash()]);
                emit_cells(ui, &cells, rtl, text);
            }
        });
}

fn column_order(len: usize, rtl: bool) -> Vec<usize> {
    if rtl {
        (0..len).rev().collect()
    } else {
        (0..len).collect()
    }
}

fn emit_cells(
    ui: &mut egui::Ui,
    cells: &[String],
    rtl: bool,
    render: impl Fn(&mut egui::Ui, &str),
) {
    for idx in column_order(cells.len(), rtl) {
        render(ui, &cells[idx]);
    }
    ui.end_row();
}

/// Name, path (with ", IPv6" for a link over IPv6), RTT, loss, down and up for one row.
fn link_cells_for(name: &str, path: &str, link: Option<&LinkRow>) -> Vec<String> {
    let path = if link.is_some_and(|l| l.ipv6) {
        crate::i18n::trf("{path}, IPv6", &[("path", path)])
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
    crate::i18n::trf("{n} ms", &[("n", &n)])
}

fn loss_for(loss: Option<f32>) -> String {
    loss.map_or_else(dash, |l| {
        let n = format!("{l:.1}");
        crate::i18n::trf("{n}%", &[("n", &n)])
    })
}

fn rate_for(kbps: Option<u32>) -> String {
    match kbps {
        None => dash(),
        Some(k) if k >= 1_000 => {
            let n = format!("{:.1}", f64::from(k) / 1_000.0);
            crate::i18n::trf("{n} Mbit/s", &[("n", &n)])
        }
        Some(k) => {
            let n = k.to_string();
            crate::i18n::trf("{n} kbit/s", &[("n", &n)])
        }
    }
}

fn video_for(row: Option<&VideoRow>) -> String {
    match row {
        None => dash(),
        Some(v) => match v.fps {
            Some(fps) => crate::i18n::trf(
                "{w}x{h} {fps} fps",
                &[
                    ("w", &v.width.to_string()),
                    ("h", &v.height.to_string()),
                    ("fps", &format!("{fps:.0}")),
                ],
            ),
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
        return crate::i18n::tr("quiet").to_owned();
    }
    let db_str = format!("{db:.0}");
    crate::i18n::trf("{db} dB", &[("db", &db_str)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_plainly() {
        let _lock = crate::i18n::lock_lang_for_test();
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
            assert_eq!(ms_for(Duration::from_micros(23_400)), "23 מ״ש");
            assert_eq!(crate::i18n::tr_in(crate::i18n::Lang::He, "{n}%"), "{n}%");
            assert_eq!(loss_for(Some(0.54)), "0.5%");
            assert_eq!(rate_for(Some(820)), "820 קסל״ש");
            assert_eq!(rate_for(Some(1_260)), "1.3 מסל״ש");
            assert_eq!(level_for(0.0), "שקט");
            assert_eq!(level_for(0.5), "-30 דציבל");
        }
    }

    #[test]
    fn video_shows_size_then_rate() {
        let _lock = crate::i18n::lock_lang_for_test();
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
            let row = VideoRow {
                width: 1280,
                height: 720,
                fps: Some(29.7),
            };
            assert_eq!(video_for(Some(&row)), "1280x720 30 פר׳/ש׳");
        }
    }

    #[test]
    fn a_screen_row_lines_up_with_the_headings() {
        let _lock = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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
        let _lock = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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

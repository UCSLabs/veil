//! A line of evidence: a mark, what was looked at, and what was found.
//!
//! Purpose: the connection check and the connection report (`diagnostics/review.rs`) show their
//! results the same way. `Row` has no place for a coloured mark or for an answer of several
//! lines, so this row is painted by hand with the parts' own pieces.
//!
//! Invariants:
//! - The mark never stands alone: the answer says the same thing in words.
//! - An answer is never cut. When it does not fit beside its label it wraps below it.
//! - The words it is given are already in the language in use.

use eframe::egui::{Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2};

use crate::icons::Icon;
use crate::parts::chip::Meaning;
use crate::parts::layout::{Lane, paint_tick};
use crate::parts::text::{self, Place};
use crate::theme::{LINE, MUTED, S1, S2, S3, S4, S5, TEXT, Type};

const MARK: f32 = 18.0;

/// Draws one line in a group. `mark` is `None` for something noted, neither good nor bad.
pub(crate) fn status_row(
    ui: &mut Ui,
    mark: Option<Meaning>,
    label: &str,
    answer: &str,
    hint: &str,
) -> Response {
    let width = ui.available_width();
    let room = (width - 2.0 * S5 - MARK - S3).max(1.0);
    let label_line = text::wrapped(ui, label, Type::Body, room);
    let beside = text::line(ui, answer, Type::Body, f32::INFINITY);
    let fits = label_line.size().x + S4 + beside.size().x <= room;
    let below = (!fits).then(|| text::wrapped(ui, answer, Type::Small, room));
    let words = label_line.size().y + below.as_ref().map_or(0.0, |b| b.size().y + S1);
    let height = ui.spacing().interact_size.y.max(words + 2.0 * S2);

    let first = ui.min_rect().height() < 1.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{label}, {answer}")));
    let mut lane = Lane::new(rect, S5);
    let at = lane.start(MARK).center();
    match mark {
        Some(Meaning::Good) => paint_tick(ui.painter(), at, Meaning::Good.colour()),
        Some(meaning @ (Meaning::Warn | Meaning::Bad)) => {
            Icon::Warn.paint(ui.painter(), at, MARK, meaning.colour());
        }
        Some(Meaning::New) | None => {
            Icon::Info.paint(ui.painter(), at, MARK, MUTED);
        }
    }
    lane.start(S3);
    if !first {
        let mut line = Lane::new(rect, 0.0);
        line.start(S5 + MARK + S3);
        let stroke = Stroke::new(1.0, LINE);
        ui.painter()
            .hline(line.rest().x_range(), rect.top(), stroke);
    }
    match below {
        None => {
            text::paint(ui, lane.end(beside.size().x), beside, Place::End, MUTED);
            text::paint(ui, lane.rest(), label_line, Place::Start, TEXT);
        }
        Some(below) => {
            let mut top = lane.rest();
            top.min.y = rect.center().y - words / 2.0;
            top.max.y = top.min.y + label_line.size().y;
            let mut bottom = lane.rest();
            bottom.min.y = top.max.y + S1;
            bottom.max.y = bottom.min.y + below.size().y;
            text::paint(ui, top, label_line, Place::Start, TEXT);
            text::paint(ui, bottom, below, Place::Start, MUTED);
        }
    }
    if hint.is_empty() {
        response
    } else {
        crate::i18n::hover_text(response, hint)
    }
}

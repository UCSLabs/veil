//! A safety number to read aloud: all twelve groups, four to a line, as large as fits.
//!
//! Invariant: the number is shown whole. Never a shortened code (`veil_security::safety`).

use std::sync::Arc;

use eframe::egui::{Galley, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};

use crate::parts::text;
use crate::theme::{self, LINE, PAGE, R_SM, S3, S4, TEXT, Type};

/// Groups in a line.
const ACROSS: usize = 4;

/// Draws `number` in a box as wide as the column, in `role`'s size where that fits.
pub fn digits(ui: &mut Ui, number: &str, role: Type) -> Response {
    let groups: Vec<&str> = number.split(' ').collect();
    let width = ui.available_width();
    let lay = |size: f32| -> Vec<_> {
        let font = theme::bold(size);
        groups
            .iter()
            .map(|group| {
                ui.painter()
                    .layout_no_wrap((*group).to_owned(), font.clone(), TEXT)
            })
            .collect()
    };
    // Columns, because the digits are not all one width.
    let measure = |laid: &[Arc<Galley>]| {
        laid.iter()
            .fold(vec2(0.0, 0.0), |most, group| most.max(group.size()))
    };
    let size = text::font(ui, role).size;
    let mut laid = lay(size);
    let mut cell = measure(&laid);
    let room = (width - 2.0 * S4 - (ACROSS as f32 - 1.0) * S3) / ACROSS as f32;
    if cell.x > room {
        laid = lay((size * room / cell.x).floor().max(1.0));
        cell = measure(&laid);
    }
    let lines = groups.len().div_ceil(ACROSS) as f32;
    let block = vec2(
        ACROSS as f32 * cell.x + (ACROSS as f32 - 1.0) * S3,
        lines * cell.y,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(width, block.y + 2.0 * S4), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, number));
    let painter = ui.painter();
    painter.rect_filled(rect, R_SM, PAGE);
    painter.rect_stroke(rect, R_SM, Stroke::new(1.0, LINE), StrokeKind::Inside);
    // Read left to right in every language, as the other device shows it.
    let from = rect.center() - block / 2.0;
    for (i, group) in laid.into_iter().enumerate() {
        let (column, line) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        let at = from + vec2(column * (cell.x + S3), line * cell.y);
        painter.galley(at, group, TEXT);
    }
    response
}

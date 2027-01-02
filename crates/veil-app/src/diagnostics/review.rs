//! An explicit, frozen preview before a report goes to the clipboard. Opening or refreshing
//! reads local evidence only; it does not test connectivity, read logs or upload anything.
//!
//! Invariants:
//! - What was found stands first, and the report opens at its top.
//! - The exact text that Copy takes stands under it. It can be folded away, and it opens again
//!   each time it changes, so nobody copies what they were not shown.
//! - Addresses and keys start off each time the report opens or its source changes.
//! - The rows scroll. Refresh and Copy report stay in view under them.

use super::{Include, Snapshot};
use crate::icons::Icon;
use crate::parts::button::{Button, Size, pair};
use crate::parts::layout::{Form, column, form, rtl};
use crate::parts::row::{Row, inset_group};
use crate::parts::switch::segmented;
use crate::parts::{hint, overlay, text};
use crate::theme::{MUTED, PAGE, R_SM, S2, S3, Type};
use eframe::egui::{self, Frame, Id, Margin, ScrollArea, Ui, UiBuilder};

mod evidence;
#[cfg(test)]
mod tests;

/// The dialog's width on the desktop; the overlay narrows it to fit the window.
const WIDTH: f32 = 560.0;
/// Everything in the overlay that is not the rows: its edges and title, and the actions.
const AROUND_ROWS: f32 = 260.0;
/// The choice between the call and the check over the rows, when there are both.
const SOURCE_ROW: f32 = 52.0;
const PREVIEW_ROWS: usize = 12;
const SENDS_NOTHING: &str = "Recorded on this device. Opening this report sends nothing.";
const NEVER_INCLUDED: &str =
    "Both start off. Raw logs, names, chat, invitations and private keys are never included.";
const EXACT_TEXT: &str =
    "Exactly what Copy puts on the clipboard. A snapshot: it does not retest the network.";

#[derive(Default)]
pub struct Review {
    #[cfg(feature = "dev-ui")]
    pub previewing: bool,
    pub call: Option<Snapshot>,
    pub check: Option<Snapshot>,
    pub open: bool,
    selected_check: bool,
    frozen: Option<Snapshot>,
    include: Include,
    preview: String,
    preview_open: bool,
    /// Shows the rows from the top in the next frame.
    to_top: bool,
    copied: bool,
}

impl Review {
    pub fn open(&mut self) {
        self.open = true;
        self.selected_check = self.call.is_none();
        self.include = Include::default();
        self.to_top = true;
        self.capture();
    }
    pub fn open_check(&mut self) {
        self.open();
        self.selected_check = true;
        self.capture();
    }
    fn capture(&mut self) {
        self.frozen = if self.selected_check {
            self.check.clone()
        } else {
            self.call.clone()
        };
        self.rebuild();
    }
    fn rebuild(&mut self) {
        self.preview = self
            .frozen
            .as_ref()
            .map(|s| s.export(self.include))
            .unwrap_or_default();
        self.copied = false;
        self.preview_open = true;
    }
    fn copy_preview(&mut self, ctx: &egui::Context) {
        crate::mobile::copy(ctx, &self.preview);
        self.copied = true;
    }

    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        // The overlay is drawn over the whole window, so where this stands does not matter.
        let id = Id::unique("diagnostic-review");
        let ui = Ui::new(ctx.clone(), id, UiBuilder::new());
        let close = match form(ctx) {
            Form::Desktop => "Close",
            Form::Phone => "Done",
        };
        let name = "diagnostic-review";
        self.open = overlay::overlay(&ui, name, "Connection report", close, WIDTH, |ui| {
            self.content(ui);
        });
    }

    fn content(&mut self, ui: &mut Ui) {
        ui.with_layout(column(rtl(ui)), |ui| {
            ui.spacing_mut().item_spacing.y = S2;
            self.column(ui);
        });
    }

    fn column(&mut self, ui: &mut Ui) {
        #[cfg(feature = "dev-ui")]
        if self.previewing {
            text::coloured(
                ui,
                "UI preview · synthetic evidence",
                Type::Small,
                crate::theme::WARN,
            );
        }
        let both = self.call.is_some() && self.check.is_some();
        if both {
            self.source(ui);
        }
        let Some(snapshot) = self.frozen.clone() else {
            text::label(ui, "Nothing recorded yet", Type::Bar);
            text::muted(ui, "Start a call or test your connection.", Type::Secondary);
            text::muted(ui, SENDS_NOTHING, Type::Small);
            return;
        };
        let around = AROUND_ROWS + if both { SOURCE_ROW } else { 0.0 };
        let height = ui.ctx().content_rect().height() - around;
        let mut rows = ScrollArea::vertical().id_salt("report-rows");
        if std::mem::take(&mut self.to_top) {
            rows = rows.vertical_scroll_offset(0.0);
        }
        rows
            .max_height(height.max(120.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.with_layout(column(rtl(ui)), |ui| {
                    ui.spacing_mut().item_spacing.y = S2;
                    evidence::show(ui, &snapshot);
                    self.include(ui);
                    self.exact_text(ui);
                    text::centred(ui, SENDS_NOTHING, Type::Small, MUTED);
                });
            });
        self.actions(ui);
    }

    fn include(&mut self, ui: &mut Ui) {
        hint::on(text::section(ui, "Include"), NEVER_INCLUDED);
        let mut changed = false;
        inset_group(ui, |ui| {
            changed |= Row::new("IP addresses and ports")
                .hint("The candidate addresses and ports this device tried.")
                .switch(ui, &mut self.include.addresses)
                .changed();
            changed |= Row::new("Device public keys")
                .hint("Public keys identify devices. They cannot be used to sign in.")
                .switch(ui, &mut self.include.device_keys)
                .changed();
        });
        if changed {
            self.rebuild();
        }
    }

    /// The text that Copy takes, letter for letter, with a row that folds it away.
    fn exact_text(&mut self, ui: &mut Ui) {
        let row = inset_group(ui, |ui| Row::new("Report text").hint(EXACT_TEXT).nav(ui));
        if row.clicked() {
            self.preview_open = !self.preview_open;
        }
        let open = self.preview_open;
        ui.ctx()
            .accesskit_node_builder(row.id, |node| node.set_expanded(open));
        if !open {
            return;
        }
        Frame::new()
            .fill(PAGE)
            .corner_radius(R_SM)
            .inner_margin(Margin::same(S3 as i8))
            .show(ui, |ui| {
                let mut shown = self.preview.as_str();
                let mut layouter = preview_layouter;
                let shown = ui.add(
                    egui::TextEdit::multiline(&mut shown)
                        .font(egui::TextStyle::Monospace)
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width())
                        .desired_rows(PREVIEW_ROWS)
                        .layouter(&mut layouter),
                );
                let name = "Report text".to_owned();
                ui.ctx()
                    .accesskit_node_builder(shown.id, |node| node.set_label(name));
            });
    }

    fn actions(&mut self, ui: &mut Ui) {
        let copy = if self.copied { "Copied" } else { "Copy report" };
        let (refresh, copy) = pair(
            ui,
            Button::secondary("Refresh")
                .icon(Icon::Refresh)
                .hint("Take a new snapshot of what this device recorded.")
                .size(Size::Panel),
            Button::primary(copy)
                .icon(Icon::Copy)
                .hint("Copies the report text, nothing more.")
                .size(Size::Panel),
        );
        if refresh.clicked() {
            self.capture();
        }
        if copy.clicked() {
            self.copy_preview(ui.ctx());
        }
    }

    /// The call's report or the connection check's, when both were recorded.
    fn source(&mut self, ui: &mut Ui) {
        let mut chosen = usize::from(self.selected_check);
        if segmented(ui, "Connection report", &["Call", "Check"], &mut chosen) {
            self.selected_check = chosen == 1;
            self.include = Include::default();
            self.to_top = true;
            self.capture();
        }
    }
}

/// Lays out the read-only report preview. epaint 0.37 can leave a row up to one glyph past the
/// wrap width when a word longer than the row (a device key) follows a space break, which
/// widened the window on phones depending on the key's characters. Reserving one monospace
/// glyph of wrap width keeps every row inside the box.
fn preview_layouter(
    ui: &egui::Ui,
    text: &dyn egui::TextBuffer,
    wrap_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'W'));
    let job = egui::text::LayoutJob::simple(
        text.as_str().to_owned(),
        font,
        ui.visuals().text_color(),
        (wrap_width - glyph).max(glyph),
    );
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

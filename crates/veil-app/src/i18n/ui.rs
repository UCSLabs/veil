//! RTL layout direction, single-pass `epaint`/`harfrust` text shaping, wrapping, and AccessKit helpers.

#[cfg(test)]
use std::borrow::Cow;

use eframe::egui::{
    self, Align, Color32, FontId, Layout, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::bidi;
use super::locale::is_rtl;

/// Horizontal row layout mirroring left/right in RTL mode.
pub fn row_layout(align: Align) -> Layout {
    if is_rtl() {
        Layout::right_to_left(align)
    } else {
        Layout::left_to_right(align)
    }
}

/// Allocates a single-row horizontal container bounded vertically like `ui.horizontal` (instead of
/// consuming the full available height via `ui.with_layout`) while mirroring left/right in RTL.
pub fn row<R>(
    ui: &mut Ui,
    align: Align,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let height = if align == Align::Center {
        ui.spacing().interact_size.y
    } else {
        0.0
    };
    let size = vec2(ui.available_size_before_wrap().x, height);
    ui.allocate_ui_with_layout(size, row_layout(align), add_contents)
}

/// Allocates a direction-aware wrapping horizontal container (left-to-right in LTR, right-to-left
/// in RTL) so narrow rows wrap onto subsequent lines instead of clipping past the panel width.
pub fn wrapped_row<R>(
    ui: &mut Ui,
    align: Align,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let layout = row_layout(align).with_main_wrap(true);
    ui.allocate_ui_with_layout(
        vec2(ui.available_size_before_wrap().x, 0.0),
        layout,
        add_contents,
    )
}

/// Opposite-edge horizontal layout (`right_to_left` in LTR, `left_to_right` in RTL).
pub fn end_layout(align: Align) -> Layout {
    if is_rtl() {
        Layout::left_to_right(align)
    } else {
        Layout::right_to_left(align)
    }
}

/// Opposite-edge horizontal container bounded to the current row height.
pub fn end_row<R>(
    ui: &mut Ui,
    align: Align,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let height = if align == Align::Center {
        ui.available_size_before_wrap()
            .y
            .min(ui.spacing().interact_size.y)
    } else {
        0.0
    };
    let size = vec2(ui.available_size_before_wrap().x, height);
    ui.allocate_ui_with_layout(size, end_layout(align), add_contents)
}

/// Text alignment matching the active UI direction.
pub fn text_align() -> Align {
    if is_rtl() { Align::Max } else { Align::Min }
}

/// Appends `text` as a distinct `LayoutSection` without coalescing into the preceding section,
/// so `epaint`'s `segment_into_runs` / `harfrust` never merges Latin/numeric runs with Hebrew runs.
fn push_section(job: &mut egui::text::LayoutJob, text: &str, format: egui::TextFormat) {
    let start = job.text.len();
    job.text.push_str(text);
    let end = job.text.len();
    job.sections.push(egui::text::LayoutSection {
        leading_space: 0.0,
        byte_range: epaint::text::ByteIndex(start)..epaint::text::ByteIndex(end),
        format,
    });
}

/// Builds a `LayoutJob` for `lines` (already wrapped logically) using `bidi::visual_sections`
/// when RTL is active so `epaint` / `harfrust` shapes each Hebrew run once without reversing twice.
pub fn visual_layout_job(lines: &[&str], format: egui::TextFormat) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let rtl = is_rtl();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            push_section(&mut job, "\n", format.clone());
        }
        if rtl && bidi::contains_rtl(line) {
            for section in bidi::visual_sections(line) {
                push_section(&mut job, &section, format.clone());
            }
        } else {
            push_section(&mut job, line, format.clone());
        }
    }
    job
}

/// Lays out `logical` text without wrapping using [`visual_layout_job`] when RTL is active, or
/// plain `layout_no_wrap` in LTR. Single-line galleys stay left-aligned (`rect.min.x == 0`).
pub fn visual_galley(
    painter: &egui::Painter,
    logical: &str,
    font: FontId,
    colour: Color32,
) -> std::sync::Arc<egui::Galley> {
    if is_rtl() && bidi::contains_rtl(logical) {
        let lines: Vec<&str> = logical.split('\n').collect();
        let mut job = visual_layout_job(&lines, egui::TextFormat::simple(font, colour));
        if lines.len() > 1 {
            job.halign = text_align();
        }
        painter.layout_job(job)
    } else {
        painter.layout_no_wrap(logical.to_owned(), font, colour)
    }
}

/// Result of [`truncated_galley`], carrying an explicit `elided` flag so manually shortened RTL
/// text reports truncation identically to `epaint`'s native elision.
pub struct TruncatedGalley {
    pub galley: std::sync::Arc<egui::Galley>,
    pub elided: bool,
}

/// Lays out single-line `logical` text truncated with an ellipsis at `max_width`.
///
/// For RTL strings containing Hebrew, fits the longest logical prefix + `"…"` so the ellipsis
/// appears at the logical end (visual left) rather than clipping the start of a Hebrew name.
pub fn truncated_galley(
    painter: &egui::Painter,
    logical: &str,
    font: FontId,
    colour: Color32,
    max_width: f32,
) -> TruncatedGalley {
    if !(is_rtl() && bidi::contains_rtl(logical)) {
        let mut job = visual_layout_job(&[logical], egui::TextFormat::simple(font, colour));
        job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
        let galley = painter.layout_job(job);
        let elided = galley.elided;
        return TruncatedGalley { galley, elided };
    }
    let full = visual_galley(painter, logical, font.clone(), colour);
    if full.size().x <= max_width {
        return TruncatedGalley {
            galley: full,
            elided: false,
        };
    }
    let ends: Vec<usize> = logical
        .grapheme_indices(true)
        .map(|(idx, g)| idx + g.len())
        .collect();
    let mut lo = 0usize;
    let mut hi = ends.len();
    let mut best: Option<std::sync::Arc<egui::Galley>> = None;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let prefix = logical[..ends[mid - 1]].trim_end();
        let candidate = format!("{prefix}…");
        let g = visual_galley(painter, &candidate, font.clone(), colour);
        if g.size().x <= max_width {
            best = Some(g);
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let galley = best.unwrap_or_else(|| visual_galley(painter, "…", font, colour));
    TruncatedGalley {
        galley,
        elided: true,
    }
}

/// Paints `logical` text anchored at `pos` with `align`, keeping Hebrew runs shaped once.
pub fn paint_visual_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    logical: &str,
    font: FontId,
    colour: Color32,
) {
    let galley = visual_galley(painter, logical, font, colour);
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min - galley.rect.min.to_vec2(), galley, colour);
}

/// Converts logical `logical` text into a `WidgetText` that preserves `style` while avoiding
/// double-reversing Hebrew in `epaint` / `harfrust`.
pub fn rich_widget(
    ui: &Ui,
    logical: &str,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
) -> egui::WidgetText {
    rich_widget_inner(ui, logical, None, style)
}

/// Like [`rich_widget`], forcing `halign` even for single-line text (e.g. RTL input hints).
pub fn rich_widget_aligned(
    ui: &Ui,
    logical: &str,
    halign: Align,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
) -> egui::WidgetText {
    rich_widget_inner(ui, logical, Some(halign), style)
}

fn rich_widget_inner(
    ui: &Ui,
    logical: &str,
    halign: Option<Align>,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
) -> egui::WidgetText {
    let base = style(egui::RichText::new(" "));
    let mut template = egui::text::LayoutJob::default();
    base.append_to(
        &mut template,
        ui.style(),
        egui::FontSelection::Default,
        ui.text_valign(),
    );
    let format = template
        .sections
        .first()
        .map(|s| s.format.clone())
        .unwrap_or_default();
    let lines: Vec<&str> = logical.split('\n').collect();
    let mut job = visual_layout_job(&lines, format);
    if let Some(align) = halign {
        job.halign = align;
    } else if lines.len() > 1 {
        job.halign = text_align();
    }
    egui::WidgetText::LayoutJob(std::sync::Arc::new(job))
}

/// Converts logical `logical` text into a `WidgetText` using `text_style` (`Body`, `Button`, …).
pub fn display_widget(ui: &Ui, text_style: egui::TextStyle, logical: &str) -> egui::WidgetText {
    rich_widget(ui, logical, |rt| rt.text_style(text_style))
}

/// Converts logical `logical` text into a `WidgetText` styled with `TextStyle::Body`.
pub fn display_body(ui: &Ui, logical: &str) -> egui::WidgetText {
    display_widget(ui, egui::TextStyle::Body, logical)
}

/// Converts logical `logical` text into a `WidgetText` styled with `TextStyle::Button`.
pub fn display_button(ui: &Ui, logical: &str) -> egui::WidgetText {
    display_widget(ui, egui::TextStyle::Button, logical)
}

/// Attaches a hover tooltip whose wrapped lines preserve logical RTL paragraph order and whose
/// AccessKit description uses the logical string instead of visually reordered text.
pub fn hover_text(response: Response, logical: &str) -> Response {
    if !is_rtl() || !bidi::contains_rtl(logical) {
        return response.on_hover_text(logical);
    }
    describe_tooltip_for_accessibility(&response, logical);
    let text = logical.to_owned();
    response.on_hover_ui(move |ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui_plain_label(ui, &text);
    })
}

/// Disabled-widget variant of [`hover_text`].
pub fn disabled_hover_text(response: Response, logical: &str) -> Response {
    if !is_rtl() || !bidi::contains_rtl(logical) {
        return response.on_disabled_hover_text(logical);
    }
    describe_tooltip_for_accessibility(&response, logical);
    let text = logical.to_owned();
    response.on_disabled_hover_ui(move |ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui_plain_label(ui, &text);
    })
}

fn describe_tooltip_for_accessibility(response: &Response, logical: &str) {
    if response.ctx.has_accesskit_node(response.id) {
        response.ctx.accesskit_node_builder(response.id, |node| {
            if node.description().is_none() {
                node.set_description(logical);
            }
            if node.role() != egui::accesskit::Role::Label
                && node.labelled_by().is_empty()
                && node.label().is_none_or(str::is_empty)
            {
                node.set_label(logical);
            }
        });
    }
}

/// Converts logical `text` into visual order for BiDi tests.
#[cfg(test)]
pub fn display(text: &str) -> Cow<'_, str> {
    if is_rtl() {
        bidi::visual_order(text)
    } else {
        Cow::Borrowed(text)
    }
}

/// Wraps logical `text` to `max_width` *before* visual reordering, returning each line together
/// with its byte range inside `text`.
pub fn wrapped_logical_lines_with_ranges(
    ui: &Ui,
    text: &str,
    font: &FontId,
    max_width: f32,
) -> Vec<(String, std::ops::Range<usize>)> {
    let painter = ui.painter();
    let measure = |s: &str| {
        visual_galley(painter, s, font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let mut lines = Vec::new();
    let mut para_start = 0usize;
    for para in text.split('\n') {
        let para_end = para_start + para.len();
        if para.is_empty() {
            lines.push((String::new(), para_start..para_start));
            para_start = para_end + 1;
            continue;
        }
        if max_width <= 0.0 || measure(para) <= max_width {
            lines.push((para.to_owned(), para_start..para_end));
            para_start = para_end + 1;
            continue;
        }
        let mut current = String::new();
        let mut current_start = para_start;
        let mut word_offset = para_start;
        for word in para.split_inclusive(char::is_whitespace) {
            let word_len = word.len();
            let trimmed = word.trim_end_matches(char::is_whitespace);
            let candidate = if current.is_empty() {
                trimmed.to_owned()
            } else {
                format!("{current}{trimmed}")
            };
            if !current.is_empty() && measure(&candidate) > max_width {
                let flushed = current.trim_end();
                lines.push((
                    flushed.to_owned(),
                    current_start..(current_start + flushed.len()),
                ));
                current.clear();
                current_start = word_offset;
            }
            if current.is_empty() && measure(trimmed) > max_width {
                // Split an oversized token (such as a long URL or ID) at grapheme boundaries
                // before visual reordering, guaranteeing forward progress each iteration.
                let mut rest = trimmed;
                let mut rest_offset = word_offset;
                let trailing_ws = &word[trimmed.len()..];
                while !rest.is_empty() {
                    if measure(rest) <= max_width {
                        current_start = rest_offset;
                        current.push_str(rest);
                        current.push_str(trailing_ws);
                        break;
                    }
                    let mut split_at = 0usize;
                    for (idx, g) in rest.grapheme_indices(true) {
                        let next_end = idx + g.len();
                        if split_at == 0 || measure(&rest[..next_end]) <= max_width {
                            split_at = next_end;
                        } else {
                            break;
                        }
                    }
                    lines.push((
                        rest[..split_at].to_owned(),
                        rest_offset..(rest_offset + split_at),
                    ));
                    rest = &rest[split_at..];
                    rest_offset += split_at;
                    current_start = rest_offset;
                }
            } else {
                if current.is_empty() {
                    current_start = word_offset;
                }
                current.push_str(word);
            }
            word_offset += word_len;
        }
        if !current.is_empty() {
            let flushed = current.trim_end();
            lines.push((
                flushed.to_owned(),
                current_start..(current_start + flushed.len()),
            ));
        }
        para_start = para_end + 1;
    }
    if lines.is_empty() {
        lines.push((String::new(), 0..0));
    }
    lines
}

/// Wraps logical `text` to `max_width` *before* visual reordering, returning logical lines.
pub fn wrapped_logical_lines(ui: &Ui, text: &str, font: &FontId, max_width: f32) -> Vec<String> {
    wrapped_logical_lines_with_ranges(ui, text, font, max_width)
        .into_iter()
        .map(|(line, _)| line)
        .collect()
}

/// Draws a single-line or wrapping label keeping AccessKit's accessible name in logical order.
pub fn rich_label(ui: &mut Ui, text: &str, font: FontId, colour: Color32) -> Response {
    if !is_rtl() {
        return ui.label(egui::RichText::new(text).font(font).color(colour));
    }
    let lines = wrapped_logical_lines(ui, text, &font, ui.available_width());
    let line_height = ui.fonts_mut(|f| f.row_height(&font)).max(14.0);
    let total_height = (lines.len() as f32) * line_height;
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(vec2(width.max(1.0), total_height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), text));
    if ui.is_rect_visible(rect) {
        let centered = ui.layout().horizontal_align() == Align::Center;
        let align = if centered {
            egui::Align2::CENTER_TOP
        } else {
            egui::Align2::RIGHT_TOP
        };
        let x = if centered {
            rect.center().x
        } else {
            rect.right()
        };
        let painter = ui.painter();
        for (idx, line) in lines.iter().enumerate() {
            paint_visual_text(
                painter,
                pos2(x, rect.top() + idx as f32 * line_height),
                align,
                line,
                font.clone(),
                colour,
            );
        }
    }
    response
}

/// Convenience helper for drawing translated body-sized text with logical AccessKit labels.
pub fn label(ui: &mut Ui, text: &str) -> Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let colour = ui.visuals().text_color();
    rich_label(ui, text, font, colour)
}

/// Renders a standard egui label with wrapped-then-visual RTL sections while keeping `logical`
/// as its AccessKit label and disabling clipboard selection when visually reordered.
pub fn ui_label(
    ui: &mut Ui,
    logical: &str,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
) -> Response {
    ui_label_inner(ui, logical, style, true)
}

/// Renders a non-wrapping label (for `egui::Grid` cells and table headings so columns measure the
/// full line width) while preserving `logical` as its AccessKit label.
pub fn ui_nowrap_label(
    ui: &mut Ui,
    logical: &str,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
) -> Response {
    ui_label_inner(ui, logical, style, false)
}

fn ui_label_inner(
    ui: &mut Ui,
    logical: &str,
    style: impl FnOnce(egui::RichText) -> egui::RichText,
    wrap: bool,
) -> Response {
    if !is_rtl() || !bidi::contains_rtl(logical) {
        let mut label = egui::Label::new(style(egui::RichText::new(logical)));
        if !wrap {
            label = label.extend();
        }
        return ui.add(label);
    }
    let mut template = egui::text::LayoutJob::default();
    style(egui::RichText::new(" ")).append_to(
        &mut template,
        ui.style(),
        egui::FontSelection::Default,
        ui.text_valign(),
    );
    let format = template
        .sections
        .first()
        .map(|s| s.format.clone())
        .unwrap_or_default();
    let lines = if wrap {
        wrapped_logical_lines(ui, logical, &format.font_id, ui.available_width())
    } else {
        logical.split('\n').map(str::to_owned).collect()
    };
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut job = visual_layout_job(&line_refs, format);
    if line_refs.len() > 1 {
        job.halign = text_align();
    }
    let mut label = egui::Label::new(job).selectable(false);
    if !wrap {
        label = label.extend();
    }
    let resp = ui.add(label);
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), logical));
    resp
}

/// Sets a logical AccessKit placeholder on a `TextEdit` response when RTL is active.
pub fn set_text_edit_hint(ui: &Ui, resp: &Response, logical_hint: &str) {
    if is_rtl() && ui.ctx().has_accesskit_node(resp.id) {
        ui.ctx().accesskit_node_builder(resp.id, |builder| {
            builder.set_placeholder(logical_hint);
        });
    }
}

/// Renders a plain standard egui label with visually reordered RTL display text while keeping
/// `logical` as its AccessKit label.
pub fn ui_plain_label(ui: &mut Ui, logical: &str) -> Response {
    ui_label(ui, logical, |rt| rt)
}

/// Renders coloured spans on one or more wrapped lines, preserving each span's colour and keeping
/// the logical joined string as its AccessKit label when RTL is active.
pub fn ui_colored_spans(ui: &mut Ui, spans: &[(&str, Color32)], font: FontId) -> Response {
    let logical: String = spans.iter().map(|(text, _)| *text).collect();
    if !is_rtl() || !bidi::contains_rtl(&logical) {
        let mut job = egui::text::LayoutJob::default();
        for &(text, colour) in spans {
            if !text.is_empty() {
                push_section(
                    &mut job,
                    text,
                    egui::TextFormat::simple(font.clone(), colour),
                );
            }
        }
        return ui.label(job);
    }
    let lines = wrapped_logical_lines_with_ranges(ui, &logical, &font, ui.available_width());
    let mut span_ranges = Vec::with_capacity(spans.len());
    let mut offset = 0usize;
    for &(text, colour) in spans {
        let end = offset + text.len();
        span_ranges.push((offset..end, colour));
        offset = end;
    }

    let mut job = egui::text::LayoutJob::default();
    for (line_idx, (_, line_range)) in lines.iter().enumerate() {
        if line_idx > 0 {
            push_section(
                &mut job,
                "\n",
                egui::TextFormat::simple(font.clone(), ui.visuals().text_color()),
            );
        }
        let mut line_spans = Vec::new();
        for (tag_idx, (range, _)) in span_ranges.iter().enumerate() {
            let s = range.start.max(line_range.start);
            let e = range.end.min(line_range.end);
            if s < e {
                line_spans.push((&logical[s..e], tag_idx));
            }
        }
        for (chunk, tag_idx) in bidi::visual_tagged_sections(&line_spans) {
            push_section(
                &mut job,
                &chunk,
                egui::TextFormat::simple(font.clone(), spans[tag_idx].1),
            );
        }
    }
    if lines.len() > 1 {
        job.halign = text_align();
    }
    let resp = ui.add(egui::Label::new(job).selectable(false));
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &logical));
    resp
}

/// Renders a radio button with visually reordered RTL display text while keeping `logical` as its
/// AccessKit label.
pub fn ui_radio_value<V: PartialEq>(
    ui: &mut Ui,
    current: &mut V,
    value: V,
    logical: &str,
) -> Response {
    let was_checked = *current == value;
    let shown = display_widget(ui, egui::TextStyle::Button, logical);
    let resp = ui.radio_value(current, value, shown);
    if is_rtl() {
        let checked = was_checked || resp.changed();
        resp.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), checked, logical)
        });
    }
    resp
}

/// Sets a logical AccessKit label on an already-created label response when RTL is active.
pub fn set_label_name(ui: &Ui, resp: &Response, logical: &str) {
    if is_rtl() {
        resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), logical));
    }
}

/// Sets a logical AccessKit name on an already-created link response when RTL is active.
pub fn set_link_name(ui: &Ui, resp: &Response, logical: &str) {
    if is_rtl() {
        resp.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), logical));
    }
}

/// Sets a logical AccessKit name on an already-created button response when RTL is active.
pub fn set_button_name(ui: &Ui, resp: &Response, selected: bool, logical: &str) {
    if is_rtl() {
        if selected {
            resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), true, logical));
        } else {
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), logical));
        }
    }
}

/// Renders a selectable value with visually reordered RTL display text while keeping `logical` as
/// its AccessKit label.
pub fn ui_selectable_value<V: PartialEq>(
    ui: &mut Ui,
    current: &mut V,
    value: V,
    logical: &str,
) -> Response {
    let was_selected = *current == value;
    let shown = display_widget(ui, egui::TextStyle::Button, logical);
    let resp = ui.selectable_value(current, value, shown);
    if is_rtl() {
        let selected = was_selected || resp.changed();
        resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, logical));
    }
    resp
}

//! Internationalisation, Hebrew (`he`) catalog lookup, and right-to-left (RTL) layout helpers.
//!
//! Logical reading order is preserved everywhere (`tr`, `trf`, `plural`, AccessKit labels, text
//! edits, and clipboard text). Rendered UI text uses [`visual_layout_job`], [`visual_galley`],
//! [`truncated_galley`], [`paint_visual_text`], [`rich_widget`], [`display_body`], and
//! [`display_button`] so `epaint` / `harfrust` shapes each Hebrew run once.

pub mod bidi;

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui::{
    self, Align, Color32, FontId, Layout, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2,
};

#[cfg(test)]
use std::cell::Cell;

const HE_TSV: &str = include_str!("he.tsv");

/// Supported interface languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En = 0,
    He = 1,
}

impl Lang {
    /// Every supported UI language, English first.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::He];

    /// BCP-47 language code stored in preferences.
    pub const fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::He => "he",
        }
    }

    /// Native display name shown in the language selector.
    pub const fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::He => "עברית",
        }
    }

    /// Whether this language lays out right-to-left.
    pub const fn is_rtl(self) -> bool {
        matches!(self, Lang::He)
    }

    /// Parses a BCP-47 or POSIX locale tag (mapping legacy `iw` / `iw-*` to `he`).
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let norm = normalize_lang_tag(tag);
        let primary = norm.split('-').next()?;
        match primary {
            "he" => Some(Lang::He),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

/// Normalizes a locale tag: trims whitespace, turns `_` into `-`, strips encoding/variant suffixes,
/// maps legacy ISO 639-1 `iw` / `iw-*` to `he`, lowercases language, and titlecases 4-letter scripts.
pub fn normalize_lang_tag(tag: &str) -> String {
    let clean = tag.trim();
    if clean.is_empty() {
        return String::new();
    }
    let clean = clean.split('.').next().unwrap_or(clean);
    let clean = clean.split('@').next().unwrap_or(clean);
    let parts: Vec<&str> = clean.split(['-', '_']).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return String::new();
    }
    let mut out: Vec<String> = Vec::with_capacity(parts.len());
    for (idx, part) in parts.iter().enumerate() {
        let lower = part.to_ascii_lowercase();
        if idx == 0 && lower == "iw" {
            out.push(String::from("he"));
        } else if idx > 0
            && part.len() == 4
            && part.chars().all(|c| c.is_ascii_alphabetic())
            && !out.iter().any(|p| p == "x")
        {
            let mut script = lower;
            if let Some(first) = script.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            out.push(script);
        } else {
            out.push(lower);
        }
    }
    out.join("-")
}

/// Returns `true` when `tag` denotes a right-to-left language/script per BCP-47 rules.
///
/// Rejects private-use `x-*` tags, honours explicit ISO 15924 script subtags before language
/// defaults (so e.g. `ku-Latn-TR` is LTR while `ku-Arab` is RTL), and treats `iw` as `he`.
#[cfg(test)]
pub fn is_rtl_code(tag: &str) -> bool {
    let norm = normalize_lang_tag(tag);
    if norm.is_empty() {
        return false;
    }
    let subtags: Vec<&str> = norm.split('-').collect();
    let Some(&primary) = subtags.first() else {
        return false;
    };
    if primary == "x" || primary.len() < 2 || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    // Skip optional 3-letter extlang subtags right after primary before checking 4-letter script.
    let mut idx = 1;
    while idx < subtags.len()
        && idx <= 3
        && subtags[idx].len() == 3
        && subtags[idx].chars().all(|c| c.is_ascii_alphabetic())
    {
        idx += 1;
    }
    if let Some(&maybe_script) = subtags.get(idx)
        && maybe_script.len() == 4
        && maybe_script.chars().all(|c| c.is_ascii_alphabetic())
    {
        return matches!(
            maybe_script,
            "Hebr" | "Arab" | "Syrc" | "Thaa" | "Nkoo" | "Adlm" | "Mand" | "Samr"
        );
    }
    matches!(
        primary,
        "he" | "ar"
            | "fa"
            | "ur"
            | "yi"
            | "ps"
            | "sd"
            | "ug"
            | "ku"
            | "ckb"
            | "dv"
            | "syr"
            | "arc"
            | "nqo"
    )
}

/// Detects the host OS preferred language from locale environment variables (and AppleLanguages
/// on macOS when env vars are unset), falling back to English.
pub fn system_language() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && !val.trim().is_empty()
            && val != "C"
            && val != "POSIX"
        {
            if let Some(lang) = Lang::from_tag(&val) {
                return lang;
            }
            return Lang::En;
        }
    }
    if let Ok(list) = std::env::var("LANGUAGE") {
        for item in list.split(':') {
            if let Some(lang) = Lang::from_tag(item) {
                return lang;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(lang) = macos_preferred_language() {
        return lang;
    }
    Lang::En
}

#[cfg(target_os = "macos")]
fn macos_preferred_language() -> Option<Lang> {
    let out = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim().trim_matches(&['"', ',', '(', ')'][..]).trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(lang) = Lang::from_tag(trimmed) {
            return Some(lang);
        }
    }
    None
}

static CURRENT_LANG: AtomicU8 = AtomicU8::new(Lang::En as u8);

#[cfg(test)]
thread_local! {
    static TEST_LANG: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// Returns the active UI language.
pub fn current() -> Lang {
    #[cfg(test)]
    if let Some(lang) = TEST_LANG.with(Cell::get) {
        return lang;
    }
    match CURRENT_LANG.load(Ordering::Relaxed) {
        1 => Lang::He,
        _ => Lang::En,
    }
}

/// Sets the active UI language.
#[cfg(test)]
pub fn set_current(lang: Lang) {
    #[cfg(test)]
    {
        TEST_LANG.with(|cell| cell.set(Some(lang)));
    }
    #[cfg(not(test))]
    CURRENT_LANG.store(lang as u8, Ordering::Relaxed);
}

/// Initializes the active UI language from saved preference (`None` = follow system locale).
pub fn init_from_preference(saved: Option<&str>) {
    let lang = saved
        .and_then(Lang::from_tag)
        .unwrap_or_else(system_language);
    CURRENT_LANG.store(lang as u8, Ordering::Relaxed);
}

/// Whether the active UI language reads right-to-left.
pub fn is_rtl() -> bool {
    current().is_rtl()
}

/// Horizontal row layout mirroring left/right in RTL mode.
pub fn row_layout(align: Align) -> Layout {
    if is_rtl() {
        Layout::right_to_left(align)
    } else {
        Layout::left_to_right(align)
    }
}

/// Opposite-edge horizontal layout (`right_to_left` in LTR, `left_to_right` in RTL).
pub fn end_layout(align: Align) -> Layout {
    if is_rtl() {
        Layout::left_to_right(align)
    } else {
        Layout::right_to_left(align)
    }
}

/// Text alignment matching the active UI direction.
pub fn text_align() -> Align {
    if is_rtl() { Align::Max } else { Align::Min }
}

struct Catalog {
    plain: HashMap<&'static str, &'static str>,
    plurals: HashMap<&'static str, [&'static str; 3]>,
}

fn unescape(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

pub(crate) fn parse_entries(
    tsv: &'static str,
) -> (Vec<(&'static str, &'static str, &'static str)>, Vec<String>) {
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for (idx, line) in tsv.lines().enumerate() {
        let line_no = idx + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        let (Some(ctx), Some(src), Some(tgt), None) =
            (cols.next(), cols.next(), cols.next(), cols.next())
        else {
            errors.push(format!("line {line_no}: expected 3 tab-separated columns"));
            continue;
        };
        entries.push((ctx, src, tgt));
    }
    (entries, errors)
}

fn leaked_str(s: Cow<'static, str>) -> &'static str {
    match s {
        Cow::Borrowed(b) => b,
        Cow::Owned(o) => Box::leak(o.into_boxed_str()),
    }
}

fn he_catalog() -> &'static Catalog {
    static HE: OnceLock<Catalog> = OnceLock::new();
    HE.get_or_init(|| {
        let (entries, _) = parse_entries(HE_TSV);
        let mut plain = HashMap::with_capacity(entries.len());
        let mut plurals = HashMap::new();
        for (ctx, src, tgt) in entries {
            if tgt.trim().is_empty() {
                continue;
            }
            let src = leaked_str(unescape(src));
            let tgt = leaked_str(unescape(tgt));
            if ctx.is_empty() {
                plain.insert(src, tgt);
            } else if ctx == "@plural" {
                let mut parts = tgt.split('|');
                if let (Some(one), Some(two), Some(other), None) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                {
                    plurals.insert(src, [one, two, other]);
                }
            }
        }
        Catalog { plain, plurals }
    })
}

/// Translates `s` into `lang` (logical reading order), falling back to `s` when absent.
pub fn tr_in(lang: Lang, s: &str) -> &str {
    match lang {
        Lang::En => s,
        Lang::He => he_catalog().plain.get(s).copied().unwrap_or(s),
    }
}

/// Translates `s` into the active UI language (logical reading order).
pub fn tr(s: &str) -> &str {
    tr_in(current(), s)
}

/// Translates `template` and replaces `{key}` placeholders in a single pass.
pub fn trf(template: &str, args: &[(&str, &str)]) -> String {
    format_args(tr(template), args)
}

/// Substitutes `{key}` placeholders in an already-translated string without re-expanding values.
pub fn format_args(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let key = &after_open[..close];
            if let Some((_, val)) = args.iter().find(|(k, _)| *k == key) {
                out.push_str(val);
            } else {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
            rest = &after_open[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Formats a CLDR pluralized string for `count` (`@plural` entry keyed by `"one|other"`).
///
/// Uses Hebrew's 3-form CLDR split (`one` for `1`, `two` for `2`, `other` for `0` / `>= 3`) when
/// Hebrew is active, or the two-form English source template otherwise.
pub fn plural(key: &str, count: usize) -> String {
    let n = count.to_string();
    let template = match current() {
        Lang::En => {
            let mut parts = key.split('|');
            let one = parts.next().unwrap_or(key);
            let other = parts.next().unwrap_or(one);
            if count == 1 { one } else { other }
        }
        Lang::He => {
            if let Some(forms) = he_catalog().plurals.get(key) {
                match count {
                    1 => forms[0],
                    2 => forms[1],
                    _ => forms[2],
                }
            } else {
                let mut parts = key.split('|');
                let one = parts.next().unwrap_or(key);
                let other = parts.next().unwrap_or(one);
                if count == 1 { one } else { other }
            }
        }
    };
    format_args(template, &[("n", &n)])
}

/// Builds a `LayoutJob` for `lines` (already wrapped logically) using `bidi::visual_sections`
/// when RTL is active so `epaint` / `harfrust` shapes each Hebrew word once without reversing twice.
pub fn visual_layout_job(lines: &[&str], format: egui::TextFormat) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let rtl = is_rtl();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, format.clone());
        }
        if rtl && bidi::contains_rtl(line) {
            for section in bidi::visual_sections(line) {
                job.append(&section, 0.0, format.clone());
            }
        } else {
            job.append(line, 0.0, format.clone());
        }
    }
    job
}

/// Lays out single-line `logical` text without wrapping using [`visual_layout_job`] when RTL is
/// active, or plain `layout_no_wrap` in LTR.
pub fn visual_galley(
    painter: &egui::Painter,
    logical: &str,
    font: FontId,
    colour: Color32,
) -> std::sync::Arc<egui::Galley> {
    if is_rtl() && bidi::contains_rtl(logical) {
        let lines: Vec<&str> = logical.split('\n').collect();
        let mut job = visual_layout_job(&lines, egui::TextFormat::simple(font, colour));
        job.halign = text_align();
        painter.layout_job(job)
    } else {
        painter.layout_no_wrap(logical.to_owned(), font, colour)
    }
}

/// Lays out single-line `logical` text truncated with an ellipsis at `max_width`.
pub fn truncated_galley(
    painter: &egui::Painter,
    logical: &str,
    font: FontId,
    colour: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = visual_layout_job(&[logical], egui::TextFormat::simple(font, colour));
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    painter.layout_job(job)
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
    painter.galley(rect.min, galley, colour);
}

/// Converts logical `logical` text into a `WidgetText` that preserves `style` while avoiding
/// double-reversing Hebrew in `epaint` / `harfrust`.
pub fn rich_widget(
    ui: &Ui,
    logical: &str,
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
    if lines.len() > 1 {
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

/// Like [`display_body`], reading typography from `ctx.global_style()` when only a `Response` is in scope.
pub fn display_body_ctx(ctx: &egui::Context, logical: &str) -> egui::WidgetText {
    let style = ctx.global_style();
    let format = egui::TextFormat::simple(
        egui::TextStyle::Body.resolve(&style),
        style.visuals.text_color(),
    );
    let lines: Vec<&str> = logical.split('\n').collect();
    let mut job = visual_layout_job(&lines, format);
    if lines.len() > 1 {
        job.halign = text_align();
    }
    egui::WidgetText::LayoutJob(std::sync::Arc::new(job))
}

/// Converts logical `logical` text into a `WidgetText` styled with `TextStyle::Button`.
pub fn display_button(ui: &Ui, logical: &str) -> egui::WidgetText {
    display_widget(ui, egui::TextStyle::Button, logical)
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

/// Wraps logical `text` to `max_width` *before* visual reordering, returning logical lines.
pub fn wrapped_logical_lines(ui: &Ui, text: &str, font: &FontId, max_width: f32) -> Vec<String> {
    let painter = ui.painter();
    let measure = |s: &str| {
        visual_galley(painter, s, font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let mut lines = Vec::new();
    for para in text.split('\n') {
        if para.is_empty() {
            lines.push(String::new());
            continue;
        }
        if max_width <= 0.0 || measure(para) <= max_width {
            lines.push(para.to_owned());
            continue;
        }
        let mut current = String::new();
        for word in para.split_inclusive(char::is_whitespace) {
            let candidate = if current.is_empty() {
                word.trim_end_matches(char::is_whitespace).to_owned()
            } else {
                format!("{}{}", current, word.trim_end_matches(char::is_whitespace))
            };
            if !current.is_empty() && measure(&candidate) > max_width {
                lines.push(current.trim_end().to_owned());
                current.clear();
                current.push_str(word);
            } else {
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            lines.push(current.trim_end().to_owned());
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
pub(crate) fn lock_lang_for_test() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Draws a single-line or wrapping label keeping AccessKit's accessible name in logical order.
pub fn rich_label(ui: &mut Ui, text: &str, font: FontId, colour: Color32) -> Response {
    let lines = wrapped_logical_lines(ui, text, &font, ui.available_width());
    let line_height = ui.fonts_mut(|f| f.row_height(&font)).max(14.0);
    let total_height = (lines.len() as f32) * line_height;
    let width = if is_rtl() {
        ui.available_width()
    } else {
        lines
            .iter()
            .map(|l| {
                visual_galley(ui.painter(), l, font.clone(), colour)
                    .size()
                    .x
            })
            .fold(0.0f32, f32::max)
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(width.max(1.0), total_height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let rtl = is_rtl();
        let align = if rtl {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::LEFT_TOP
        };
        let x = if rtl { rect.right() } else { rect.left() };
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
    let rtl = is_rtl();
    if !rtl {
        return ui.label(style(egui::RichText::new(logical)));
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
    let lines = wrapped_logical_lines(ui, logical, &format.font_id, ui.available_width());
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut job = visual_layout_job(&line_refs, format);
    if line_refs.len() > 1 {
        job.halign = text_align();
    }
    let resp = ui.add(egui::Label::new(job).selectable(false));
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), logical));
    resp
}

/// Renders a plain standard egui label with visually reordered RTL display text while keeping
/// `logical` as its AccessKit label.
pub fn ui_plain_label(ui: &mut Ui, logical: &str) -> Response {
    ui_label(ui, logical, |rt| rt)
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

#[cfg(test)]
mod tests;

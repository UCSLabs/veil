//! Visual right-to-left (RTL) line segmentation for `egui` 0.38 (`epaint` / `harfrust`).
//!
//! Callers keep every UI string in logical reading order (`i18n::tr`, `i18n::trf`, AccessKit
//! labels, and text edits) and split lines into [`visual_sections`] so contiguous Hebrew runs
//! keep logical character order for `harfrust` while visual LTR section order is preserved.
//!
//! ## UAX #9 scope
//! - **Covered:** single-paragraph RTL base level (`1`) when RTL text is active, implicit
//!   embedded LTR/numeric runs (`level 2`), weak-type European terminator resolution (W5, e.g.
//!   `75%`, `$100`, `20°`), cohesive LTR token glue (paths, URLs, versions, signed numbers),
//!   paired bracket resolution (N0 subset), neutral resolution (N1/N2, treating `En` as `L` so
//!   inline punctuation between numbers/Latin stays LTR), L2 run reversal, and symmetric glyph
//!   mirroring for RTL-level brackets/guillemets.
//! - **Omitted:** explicit directional embeddings, overrides, and isolates (`LRE`/`RLE`/`LRO`/
//!   `RLO`/`PDF`/`LRI`/`RLI`/`FSI`/`PDI`), full stateful `AN`/`ES`/`CS` transitions outside
//!   cohesive LTR spans, and per-paragraph base-direction auto-detection (callers wrap logically
//!   per line before calling [`visual_sections`]).

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

/// Coarse UAX #9 directional class needed for single-paragraph UI strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    R,
    L,
    En,
    N,
}

/// Arabic-Indic (`U+0660..=U+0669`) and Extended Arabic-Indic (`U+06F0..=U+06F9`) digits.
fn is_arabic_digit(c: char) -> bool {
    matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}')
}

/// Returns `true` when `c` is an RTL letter (Hebrew, Arabic, Syriac, Thaana, N'Ko, Adlam).
/// Excludes Arabic-Indic digits, which are written left to right.
pub fn is_rtl_char(c: char) -> bool {
    let cp = c as u32;
    if is_arabic_digit(c) {
        return false;
    }
    matches!(
        cp,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0700..=0x074F
            | 0x0750..=0x077F
            | 0x0780..=0x07BF
            | 0x07C0..=0x07FF
            | 0x08A0..=0x08FF
            | 0xFB1D..=0xFB4F
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
            | 0x1E900..=0x1E95F
    )
}

/// Returns `true` when `text` contains any strong RTL character.
pub fn contains_rtl(text: &str) -> bool {
    text.chars().any(is_rtl_char)
}

/// Returns `true` when `text` must be laid out as [`visual_sections`]: it has RTL letters, or
/// Arabic-Indic digits, which `harfrust` would otherwise draw reversed.
pub fn needs_visual_sections(text: &str) -> bool {
    text.chars().any(|c| is_rtl_char(c) || is_arabic_digit(c))
}

/// Strips explicit directional formatting characters so logical strings stay free of control marks.
fn is_bidi_format(g: &str) -> bool {
    g.chars().all(|c| {
        matches!(
            c,
            '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
    })
}

fn classify_grapheme(g: &str) -> Class {
    for c in g.chars() {
        if c.is_ascii_digit() || is_arabic_digit(c) {
            return Class::En;
        }
        if is_rtl_char(c) {
            return Class::R;
        }
        if is_ltr_letter(c) {
            return Class::L;
        }
    }
    Class::N
}

fn is_ltr_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || (!is_rtl_char(c)
            && c.is_alphabetic()
            && !matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFEFF))
}

fn mirrored_char(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        _ => c,
    }
}

fn mirror_grapheme(g: &str) -> Cow<'_, str> {
    let mut chars = g.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let m = mirrored_char(c);
        if m != c {
            return Cow::Owned(m.to_string());
        }
    }
    Cow::Borrowed(g)
}

fn bracket_pair(g: &str) -> Option<(usize, bool)> {
    let mut chars = g.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    match c {
        '(' => Some((0, true)),
        ')' => Some((0, false)),
        '[' => Some((1, true)),
        ']' => Some((1, false)),
        '{' => Some((2, true)),
        '}' => Some((2, false)),
        '<' => Some((3, true)),
        '>' => Some((3, false)),
        '«' => Some((4, true)),
        '»' => Some((4, false)),
        '‹' => Some((5, true)),
        '›' => Some((5, false)),
        _ => None,
    }
}

fn is_numeric_separator(g: &str) -> bool {
    matches!(g, "." | "," | ":" | "/" | "-" | "–" | "−")
}

fn is_european_terminator(g: &str) -> bool {
    matches!(g, "%" | "°" | "$" | "€" | "£" | "¥" | "₪" | "‰" | "‱" | "#")
}

fn is_token_glue(g: &str) -> bool {
    matches!(
        g,
        "." | "," | ":" | "/" | "\\" | "-" | "_" | "@" | "+" | "?" | "&" | "=" | "#" | "~"
    )
}

fn prev_strong(classes: &[Class], idx: usize) -> Option<Class> {
    classes[..idx]
        .iter()
        .rev()
        .copied()
        .find(|&c| c != Class::N)
}

fn next_strong(classes: &[Class], idx: usize) -> Option<Class> {
    classes[idx + 1..].iter().copied().find(|&c| c != Class::N)
}

/// Reorders a single logical line into visually ordered `(grapheme, bidi_level, is_rtl_script, orig_idx)` items.
fn visual_items(line: &str) -> Vec<(Cow<'_, str>, u8, bool, usize)> {
    let graphemes: Vec<&str> = line
        .graphemes(true)
        .filter(|g| !is_bidi_format(g))
        .collect();
    if graphemes.is_empty() {
        return Vec::new();
    }

    let orig_classes: Vec<Class> = graphemes.iter().map(|g| classify_grapheme(g)).collect();
    let mut classes = orig_classes.clone();

    // Keep cohesive LTR spans (paths like `/tmp/report(2026).log`, URLs, `KEY@HOST:PORT`,
    // numeric separators like `1,234` / `v0.1.18`, and unary `+`/`-` signs) together as LTR.
    for i in 0..graphemes.len() {
        if classes[i] != Class::N {
            continue;
        }
        let g = graphemes[i];
        let prev = i.checked_sub(1).map(|p| classes[p]);
        let next = classes.get(i + 1).copied();

        if is_numeric_separator(g)
            && matches!(prev, Some(Class::En | Class::L))
            && matches!(next, Some(Class::En | Class::L))
        {
            classes[i] = Class::En;
            continue;
        }
        if matches!(g, "+" | "-" | "−") && matches!(next, Some(Class::En)) {
            classes[i] = Class::En;
            continue;
        }
        if matches!(g, "/" | "\\")
            && matches!(prev, None | Some(Class::N | Class::R))
            && matches!(next, Some(Class::L | Class::En))
        {
            // Leading slash of a filesystem path like `/tmp/file`.
            classes[i] = Class::L;
            continue;
        }
        if is_token_glue(g)
            && matches!(prev, Some(Class::L | Class::En))
            && matches!(next, Some(Class::L | Class::En))
        {
            classes[i] = Class::L;
        }
    }

    // UAX #9 W5: European terminators (`%`, `°`, currency signs, `#`, `‰`) adjacent to `En`
    // become `En` so `75%` or `$50` stay in logical digit+terminator order inside RTL lines.
    for i in 0..graphemes.len() {
        if classes[i] == Class::N
            && is_european_terminator(graphemes[i])
            && i > 0
            && classes[i - 1] == Class::En
        {
            classes[i] = Class::En;
        }
    }
    for i in (0..graphemes.len()).rev() {
        if classes[i] == Class::N
            && is_european_terminator(graphemes[i])
            && i + 1 < graphemes.len()
            && classes[i + 1] == Class::En
        {
            classes[i] = Class::En;
        }
    }

    // Resolve paired brackets (UAX #9 N0 subset for level-1 RTL paragraph).
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for i in 0..graphemes.len() {
        let Some((kind, open)) = bracket_pair(graphemes[i]) else {
            continue;
        };
        if open {
            stack.push((kind, i));
            continue;
        }
        if let Some(pos) = stack.iter().rposition(|&(k, _)| k == kind) {
            let (_, open_idx) = stack.remove(pos);
            let inner = &classes[open_idx + 1..i];
            let has_r = inner.contains(&Class::R);
            let has_l = inner.iter().any(|&c| matches!(c, Class::L | Class::En));
            let resolved = if has_r {
                Class::R
            } else if has_l {
                // Inside a cohesive LTR identifier (`log(2026)`), stay L; when surrounded by RTL
                // or line edges (`ניתוח (Ctrl+Q)`), resolve to base RTL so visual parens stay `(Ctrl+Q)`.
                let left_l = open_idx > 0 && matches!(classes[open_idx - 1], Class::L | Class::En);
                let right_l = i + 1 < classes.len()
                    && matches!(classes[i + 1], Class::L | Class::En | Class::N)
                    && i + 2 < classes.len()
                    && is_token_glue(graphemes[i + 1])
                    && matches!(classes[i + 2], Class::L | Class::En);
                if left_l || right_l {
                    Class::L
                } else {
                    Class::R
                }
            } else {
                prev_strong(&classes, open_idx).unwrap_or(Class::R)
            };
            classes[open_idx] = resolved;
            classes[i] = resolved;
        }
    }

    // Resolve remaining neutrals (UAX #9 N1 & N2).
    let mut i = 0;
    while i < classes.len() {
        if classes[i] != Class::N {
            i += 1;
            continue;
        }
        let start = i;
        while i < classes.len() && classes[i] == Class::N {
            i += 1;
        }
        let prev = prev_strong(&classes, start);
        let next = next_strong(&classes, i - 1);
        let fill = match (prev, next) {
            (Some(Class::L | Class::En), Some(Class::L | Class::En)) => Class::L,
            _ => Class::R,
        };
        for c in &mut classes[start..i] {
            *c = fill;
        }
    }

    // Assign resolved BiDi levels (1 = RTL, 2 = embedded LTR/number).
    let mut items: Vec<(Cow<'_, str>, u8, bool, usize)> = graphemes
        .into_iter()
        .zip(classes)
        .zip(orig_classes)
        .enumerate()
        .map(|(orig_idx, ((g, c), orig))| {
            let level = match c {
                Class::R | Class::N => 1,
                Class::L | Class::En => 2,
            };
            let text = if level % 2 == 1 {
                mirror_grapheme(g)
            } else {
                Cow::Borrowed(g)
            };
            (text, level, level % 2 == 1 && orig == Class::R, orig_idx)
        })
        .collect();

    // UAX #9 L2: reverse contiguous runs at level >= 2, then reverse entire line (level >= 1).
    let mut start = 0;
    while start < items.len() {
        if items[start].1 >= 2 {
            let mut end = start + 1;
            while end < items.len() && items[end].1 >= 2 {
                end += 1;
            }
            items[start..end].reverse();
            start = end;
        } else {
            start += 1;
        }
    }
    items.reverse();
    items
}

/// Reorders a single logical line for left-to-right visual order in BiDi unit tests.
#[cfg(test)]
pub fn reorder_rtl_line(line: &str) -> String {
    let items = visual_items(line);
    let mut out = String::with_capacity(line.len());
    for (g, _, _, _) in items {
        out.push_str(&g);
    }
    out
}

/// Splits a single logical line into visually ordered left-to-right `LayoutJob` sections for
/// `epaint` / `harfrust`.
///
/// Each contiguous strong-RTL script run (`Class::R` letters/marks) is kept in logical character
/// order so `harfrust` (`guess_segment_properties`) shapes and reverses it **once**, while
/// surrounding neutrals, mirrored delimiters, and LTR/numeric runs stay in visual LTR order.
/// Each Arabic-Indic digit is a section of its own ([`push_ltr_sections`]).
pub fn visual_sections(line: &str) -> Vec<String> {
    visual_tagged_sections(&[(line, 0)])
        .into_iter()
        .map(|(section, _)| section)
        .collect()
}

/// Appends left-to-right `graphemes` as sections, with each Arabic-Indic digit alone.
///
/// `epaint` shapes each section separately and lets `harfrust` guess its direction from the
/// script. These digits read as Arabic, so a section holding them is drawn right to left, along
/// with any Latin text in it. A section of one digit has no order to reverse.
fn push_ltr_sections<'a>(
    sections: &mut Vec<(String, usize)>,
    graphemes: impl Iterator<Item = &'a str>,
    tag: usize,
) {
    let mut chunk = String::new();
    for g in graphemes {
        if g.chars().any(is_arabic_digit) {
            if !chunk.is_empty() {
                sections.push((std::mem::take(&mut chunk), tag));
            }
            sections.push((g.to_owned(), tag));
        } else {
            chunk.push_str(g);
        }
    }
    if !chunk.is_empty() {
        sections.push((chunk, tag));
    }
}

/// Splits tagged logical spans on one line into visually ordered `(text, tag)` `LayoutJob`
/// sections so multi-colour RTL lines keep each span's colour and `harfrust` shaping order.
pub fn visual_tagged_sections(spans: &[(&str, usize)]) -> Vec<(String, usize)> {
    let mut line = String::new();
    let mut tags = Vec::new();
    for &(part, tag) in spans {
        for g in part.graphemes(true) {
            if !is_bidi_format(g) {
                line.push_str(g);
                tags.push(tag);
            }
        }
    }
    if line.is_empty() {
        return Vec::new();
    }
    let mut sections = Vec::new();
    if !contains_rtl(&line) {
        for &(part, tag) in spans {
            push_ltr_sections(&mut sections, part.graphemes(true), tag);
        }
        return sections;
    }
    let items = visual_items(&line);
    let mut idx = 0;
    while idx < items.len() {
        let is_rtl_script = items[idx].2;
        let tag = tags[items[idx].3];
        let start = idx;
        while idx < items.len() && items[idx].2 == is_rtl_script && tags[items[idx].3] == tag {
            idx += 1;
        }
        if is_rtl_script {
            let mut chunk = String::new();
            // `items` is in visual LTR order; restore logical order within this RTL-script span
            // so `harfrust` shapes it RTL once without double-reversing.
            for (g, _, _, _) in items[start..idx].iter().rev() {
                chunk.push_str(g);
            }
            sections.push((chunk, tag));
        } else {
            let run = items[start..idx].iter().map(|(g, _, _, _)| g.as_ref());
            push_ltr_sections(&mut sections, run, tag);
        }
    }
    sections
}

/// Converts logical `text` into visual left-to-right order in BiDi unit tests.
///
/// Pure LTR strings (ASCII paths, URLs, version numbers) are returned borrowed when they contain
/// neither RTL letters nor mirrored punctuation in an RTL context, and multiline text preserves
/// logical line order top-to-bottom.
#[cfg(test)]
pub fn visual_order(text: &str) -> Cow<'_, str> {
    if !contains_rtl(text) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut first = true;
    for line in text.split('\n') {
        if !first {
            out.push('\n');
        }
        first = false;
        out.push_str(&reorder_rtl_line(line));
    }
    Cow::Owned(out)
}

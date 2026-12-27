//! Hebrew catalog parsing, message lookup, placeholder formatting, and CLDR plurals.
//!
//! The catalog is `he.tsv` and, while the screens are redrawn (UI-01), one file per flow under
//! `he/`, so work side by side never changes the same file. Two files may hold the same row only
//! with the same translation (`flow_tests.rs`).
//! shortcut: twelve files, fold `he/` back into `he.tsv` when UI-01 closes.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

use super::locale::{Lang, current};

/// Every file of the Hebrew catalog, with its name for error messages.
pub(crate) const HE_FILES: [(&str, &str); 12] = [
    ("he.tsv", include_str!("he.tsv")),
    ("he/home.tsv", include_str!("he/home.tsv")),
    ("he/settings.tsv", include_str!("he/settings.tsv")),
    ("he/nearby.tsv", include_str!("he/nearby.tsv")),
    ("he/calendar.tsv", include_str!("he/calendar.tsv")),
    ("he/prejoin.tsv", include_str!("he/prejoin.tsv")),
    ("he/joining.tsv", include_str!("he/joining.tsv")),
    ("he/call.tsv", include_str!("he/call.tsv")),
    ("he/panels.tsv", include_str!("he/panels.tsv")),
    ("he/menus.tsv", include_str!("he/menus.tsv")),
    ("he/sharing.tsv", include_str!("he/sharing.tsv")),
    ("he/leaving.tsv", include_str!("he/leaving.tsv")),
];

struct Catalog {
    plain: HashMap<&'static str, &'static str>,
    plurals: HashMap<&'static str, [&'static str; 4]>,
}

pub(crate) fn unescape(raw: &str) -> Cow<'_, str> {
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

/// A row: its context (empty or `@plural`), the English and the Hebrew, still escaped.
pub(crate) type Entry = (&'static str, &'static str, &'static str);

/// Every row of every file, and what is wrong with the rows that cannot be read.
pub(crate) fn he_entries() -> (Vec<Entry>, Vec<String>) {
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for (name, tsv) in HE_FILES {
        let (rows, wrong) = parse_entries(tsv);
        entries.extend(rows);
        errors.extend(wrong.into_iter().map(|why| format!("{name} {why}")));
    }
    (entries, errors)
}

pub(crate) fn parse_entries(tsv: &'static str) -> (Vec<Entry>, Vec<String>) {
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
        let (entries, errors) = he_entries();
        if !errors.is_empty() {
            crate::note!("Hebrew catalog: {} malformed row(s): {errors:?}", errors.len());
        }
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
                match (
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                ) {
                    (Some(one), Some(two), Some(other), maybe_many, None) => {
                        let many = maybe_many.unwrap_or(other);
                        plurals.insert(src, [one, two, other, many]);
                    }
                    _ => {
                        crate::note!("he.tsv: malformed @plural row for {src:?}");
                    }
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
/// Uses Hebrew's CLDR split (`one` for `1`, `two` for `2`, `many` for `count > 10 && count % 10 == 0`
/// using the optional 4th form or falling back to `other`, and `other` otherwise) when Hebrew is
/// active, or the two-form English source template otherwise.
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
                select_hebrew_plural_form(forms, count)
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

pub(crate) fn select_hebrew_plural_form<'a>(forms: &[&'a str; 4], count: usize) -> &'a str {
    if count == 1 {
        forms[0]
    } else if count == 2 {
        forms[1]
    } else if count > 10 && count.is_multiple_of(10) {
        forms[3]
    } else {
        forms[2]
    }
}

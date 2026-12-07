//! Language definitions, BCP-47 / POSIX tag normalization, OS locale detection, and active state.

use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(test)]
use std::cell::Cell;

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

fn is_c_locale(val: &str) -> bool {
    let trimmed = val.trim();
    trimmed == "C" || trimmed == "POSIX" || trimmed.starts_with("C.")
}

/// Resolves the preferred language from POSIX locale environment variables (giving `LANGUAGE`
/// priority over `LC_ALL`/`LC_MESSAGES`/`LANG` unless the effective locale is `C`/`POSIX`, per
/// gettext rules) and then OS-native preferred language tags, falling back to English.
pub(crate) fn system_language_from(
    get_env: impl Fn(&str) -> Option<String>,
    os_langs: impl FnOnce() -> Vec<String>,
) -> Lang {
    let non_empty = |key: &str| get_env(key).filter(|v| !v.trim().is_empty());
    let lc_all = non_empty("LC_ALL");
    let lc_messages = non_empty("LC_MESSAGES");
    let lang_var = non_empty("LANG");
    let effective = lc_all
        .as_deref()
        .or(lc_messages.as_deref())
        .or(lang_var.as_deref());

    if effective.is_some_and(is_c_locale) {
        return Lang::En;
    }
    if let Some(list) = non_empty("LANGUAGE") {
        let mut has_entry = false;
        for item in list.split(':') {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            has_entry = true;
            if is_c_locale(trimmed) {
                return Lang::En;
            }
            if let Some(lang) = Lang::from_tag(trimmed) {
                return lang;
            }
        }
        if has_entry {
            return Lang::En;
        }
    }
    if let Some(val) = effective {
        return Lang::from_tag(val).unwrap_or(Lang::En);
    }
    for tag in os_langs() {
        if let Some(lang) = Lang::from_tag(&tag) {
            return lang;
        }
    }
    Lang::En
}

/// Detects the host OS preferred language from POSIX locale environment variables and native
/// OS APIs (Win32 Globalization on Windows, Core Foundation on macOS), falling back to English.
pub fn system_language() -> Lang {
    system_language_from(
        |key| std::env::var(key).ok(),
        veil_media::platform::preferred_languages,
    )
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

/// Sets the active UI language for the current test thread.
#[cfg(test)]
pub fn set_current(lang: Lang) {
    TEST_LANG.with(|cell| cell.set(Some(lang)));
}

/// Initializes the active UI language from saved preference (`None` = follow system locale).
pub fn init_from_preference(saved: Option<&str>) {
    let lang = saved
        .and_then(Lang::from_tag)
        .unwrap_or_else(system_language);
    #[cfg(test)]
    TEST_LANG.with(|cell| cell.set(Some(lang)));
    #[cfg(not(test))]
    CURRENT_LANG.store(lang as u8, Ordering::Relaxed);
}

/// Whether the active UI language reads right-to-left.
pub fn is_rtl() -> bool {
    current().is_rtl()
}

//! Preferred UI language lookup through Win32 Globalization APIs.
//!
//! Used by `veil-app` to choose the initial interface language without spawning a subprocess.

use windows::Win32::Globalization::{
    GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
};
use windows::core::PWSTR;

/// Returns the signed-in user's preferred BCP-47 UI language tags, most preferred first.
/// Falls back to the system default locale name only when the UI language list is empty.
pub fn preferred_languages() -> Vec<String> {
    let tags = preferred_ui_languages();
    if !tags.is_empty() {
        return tags;
    }
    default_locale_name().into_iter().collect()
}

fn preferred_ui_languages() -> Vec<String> {
    let mut num_languages = 0u32;
    let mut buf_len = 0u32;
    // SAFETY: Passing `None` queries the required UTF-16 buffer length in `buf_len`.
    let first = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut num_languages, None, &mut buf_len)
    };
    if first.is_err() || buf_len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; buf_len as usize];
    // SAFETY: `buf` is a mutable UTF-16 slice of `buf_len` elements owned by this function.
    let second = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut num_languages,
            Some(PWSTR(buf.as_mut_ptr())),
            &mut buf_len,
        )
    };
    if second.is_err() {
        return Vec::new();
    }
    let used = (buf_len as usize).min(buf.len());
    buf[..used]
        .split(|&c| c == 0)
        .filter(|slice| !slice.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

fn default_locale_name() -> Option<String> {
    // LOCALE_NAME_MAX_LENGTH is 85 UTF-16 units including the terminating NUL.
    let mut buf = [0u16; 85];
    // SAFETY: `buf` is a writable stack buffer of 85 UTF-16 units matching `GetUserDefaultLocaleName`.
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if len <= 1 {
        return None;
    }
    let end = ((len as usize).saturating_sub(1)).min(buf.len());
    let tag = String::from_utf16_lossy(&buf[..end]);
    (!tag.trim().is_empty()).then_some(tag)
}

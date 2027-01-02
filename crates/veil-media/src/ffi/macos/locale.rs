//! Preferred UI language lookup through Core Foundation (`CFLocaleCopyPreferredLanguages`).
//!
//! Avoids spawning `/usr/bin/defaults` at start-up.

use objc2_core_foundation::{CFArray, CFLocale, CFRetained, CFString};

/// Returns the user's preferred BCP-47 language tags, most preferred first.
pub fn preferred_languages() -> Vec<String> {
    let Some(array) = CFLocale::preferred_languages() else {
        return Vec::new();
    };
    // SAFETY: `CFLocaleCopyPreferredLanguages` returns an immutable `CFArray` of `CFString` tags.
    let strings: CFRetained<CFArray<CFString>> = unsafe { CFRetained::cast_unchecked(array) };
    strings.iter().map(|s| s.to_string()).collect()
}

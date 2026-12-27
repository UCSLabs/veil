//! Changing the interface language while Veil is open.

/// Uses `language` from now on, and drops an error on Home that was written in the old one.
pub(super) fn apply_language(
    current: &mut Option<String>,
    home_error: &mut Option<String>,
    home_error_localized: &mut bool,
    language: Option<String>,
) {
    let prev = crate::i18n::current();
    *current = language;
    crate::i18n::init_from_preference(current.as_deref());
    if crate::i18n::current() != prev && *home_error_localized {
        *home_error = None;
        *home_error_localized = false;
    }
}

#[cfg(test)]
mod tests {
    use super::apply_language;

    #[test]
    fn switching_language_clears_only_localized_home_error() {
        let _guard = crate::i18n::lock_lang_for_test();
        let mut language = Some("en".to_owned());
        crate::i18n::init_from_preference(language.as_deref());
        let mut home_error =
            Some(crate::i18n::tr("Paste the invite link you were sent.").to_owned());
        let mut home_error_localized = true;

        // Switching to Hebrew clears the stale English localized error.
        apply_language(
            &mut language,
            &mut home_error,
            &mut home_error_localized,
            Some("he".to_owned()),
        );
        assert!(home_error.is_none());
        assert!(!home_error_localized);
        assert_eq!(crate::i18n::current(), crate::i18n::Lang::He);

        // Selecting the same resolved language preserves the error.
        home_error = Some(String::from("שגיאה"));
        home_error_localized = true;
        apply_language(
            &mut language,
            &mut home_error,
            &mut home_error_localized,
            Some("he".to_owned()),
        );
        assert_eq!(home_error.as_deref(), Some("שגיאה"));
        assert!(home_error_localized);

        // Switching back to English clears the stale Hebrew localized error.
        apply_language(
            &mut language,
            &mut home_error,
            &mut home_error_localized,
            Some("en".to_owned()),
        );
        assert!(home_error.is_none());
        assert!(!home_error_localized);
        assert_eq!(crate::i18n::current(), crate::i18n::Lang::En);

        // Operational errors (non-localized) are preserved across language switches.
        home_error = Some(String::from("UDP socket bind failed: address in use"));
        home_error_localized = false;
        apply_language(
            &mut language,
            &mut home_error,
            &mut home_error_localized,
            Some("he".to_owned()),
        );
        assert_eq!(
            home_error.as_deref(),
            Some("UDP socket bind failed: address in use")
        );
        assert!(!home_error_localized);
        crate::i18n::set_current(crate::i18n::Lang::En);
    }
}

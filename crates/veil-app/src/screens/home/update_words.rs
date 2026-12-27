//! The updater's own words (`update/`), put into the language in use. The updater reports plain
//! English with values inside, so each pattern has a template here.

/// Translates an updater step string, separating dynamic `"Downloading <amount>"` suffixes so
/// progress percentages and megabytes use a translated template.
pub(super) fn translate_install_step(step: &str) -> String {
    if let Some(amount) = step.strip_prefix("Downloading ") {
        return crate::i18n::trf("Downloading {amount}", &[("amount", amount)]);
    }
    match step {
        "Starting" => crate::i18n::tr("Starting").to_owned(),
        "Checking the release" => crate::i18n::tr("Checking the release").to_owned(),
        "Installing" => crate::i18n::tr("Installing").to_owned(),
        _ => crate::i18n::tr(step).to_owned(),
    }
}

pub(super) fn translate_install_failure(why: &str) -> String {
    match why {
        "this copy of Veil is updated by hand"
        | "cannot start the download"
        | "update stopped: Local only is enabled"
        | "the download timed out"
        | "invalid release URL"
        | "the release URL must use HTTPS"
        | "the redirect has no valid location"
        | "too many release redirects"
        | "the release does not have this file"
        | "the release key is not valid"
        | "the release signature is the wrong size"
        | "the release signature does not match Veil's release key"
        | "the checksum list is not text"
        | "the download does not match the signed checksum, so it was deleted"
        | "an unexpected HTTP request was attempted"
        | "cannot find the AppImage's folder"
        | "cannot find Veil's folder"
        | "no download folder"
        | "not a Windows install"
        | "not a macOS app"
        | "not an AppImage" => return crate::i18n::tr(why).to_owned(),
        _ => {}
    }
    if let Some(code) = why.strip_prefix("GitHub answered ") {
        return crate::i18n::trf("GitHub answered {code}", &[("code", code)]);
    }
    if let Some(name) = why
        .strip_prefix("the checksum list names ")
        .and_then(|rest| rest.strip_suffix(" twice"))
    {
        return crate::i18n::trf("the checksum list names {name} twice", &[("name", name)]);
    }
    if let Some(name) = why.strip_prefix("the signed checksum list does not name ") {
        return crate::i18n::trf(
            "the signed checksum list does not name {name}",
            &[("name", name)],
        );
    }
    for (prefix, template) in [
        (
            "could not reach GitHub (",
            "could not reach GitHub ({detail})",
        ),
        ("the download failed (", "the download failed ({detail})"),
        (
            "could not keep the download (",
            "could not keep the download ({detail})",
        ),
        ("could not save (", "could not save ({detail})"),
        (
            "cannot make a download folder (",
            "cannot make a download folder ({detail})",
        ),
        ("cannot replace Veil (", "cannot replace Veil ({detail})"),
        (
            "cannot start the install (",
            "cannot start the install ({detail})",
        ),
        ("cannot find Veil (", "cannot find Veil ({detail})"),
        (
            "cannot prepare the install (",
            "cannot prepare the install ({detail})",
        ),
        (
            "cannot mount the update (",
            "cannot mount the update ({detail})",
        ),
    ] {
        if let Some(detail) = why
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return crate::i18n::trf(template, &[("detail", detail)]);
        }
    }
    if let Some(rest) = why.strip_prefix("cannot start ")
        && let Some((program, detail)) = rest.split_once(" (")
        && let Some(detail) = detail.strip_suffix(')')
    {
        return crate::i18n::trf(
            "cannot start {program} ({detail})",
            &[("program", program), ("detail", detail)],
        );
    }
    if let Some(rest) = why.strip_prefix("cannot write to ")
        && let Some((folder, detail)) = rest.split_once(" (")
        && let Some(detail) = detail.strip_suffix(')')
    {
        return crate::i18n::trf(
            "cannot write to {folder} ({detail})",
            &[("folder", folder), ("detail", detail)],
        );
    }
    if let Some((program, rest)) = why.split_once(" failed (")
        && let Some((status, reason)) = rest.split_once("): ")
    {
        return crate::i18n::trf(
            "{program} failed ({status}): {why}",
            &[("program", program), ("status", status), ("why", reason)],
        );
    }
    why.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{translate_install_failure, translate_install_step};

    #[test]
    fn install_step_translates_dynamic_download_progress() {
        let _guard = crate::i18n::lock_lang_for_test();
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
            assert_eq!(translate_install_step("Downloading 50%"), "Downloading 50%");
            assert_eq!(
                translate_install_step("Downloading 12 MB"),
                "Downloading 12 MB"
            );
        }
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        assert_eq!(translate_install_step("Starting"), "התחלה");
        assert_eq!(translate_install_step("Downloading 50%"), "הורדה 50%");
        assert_eq!(translate_install_step("Downloading 12 MB"), "הורדה 12 MB");
        assert_eq!(translate_install_step("Installing"), "התקנה");
    }

    #[test]
    fn install_failure_translates_formatted_updater_reasons() {
        let _lock = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        assert_eq!(
            translate_install_failure("the download failed (connection reset)"),
            "ההורדה נכשלה (connection reset)"
        );
        assert_eq!(
            translate_install_failure("could not reach GitHub (timed out)"),
            "לא ניתן היה ליצור קשר עם GitHub (timed out)"
        );
        assert_eq!(
            translate_install_failure("GitHub answered 503"),
            "GitHub השיב בקוד 503"
        );
        assert_eq!(
            translate_install_failure("the signed checksum list does not name veil.dmg"),
            "רשימת סכומי הבדיקה החתומה אינה כוללת את veil.dmg"
        );
        assert_eq!(
            translate_install_failure("the checksum list names veil.dmg twice"),
            "רשימת סכומי הבדיקה כוללת את veil.dmg פעמיים"
        );
        assert_eq!(
            translate_install_failure("cannot replace Veil (Permission denied (os error 13))"),
            "לא ניתן להחליף את Veil (Permission denied (os error 13))"
        );
        assert_eq!(
            translate_install_failure(
                "cannot start /usr/bin/hdiutil (No such file or directory (os error 2))"
            ),
            "לא ניתן להפעיל את /usr/bin/hdiutil (No such file or directory (os error 2))"
        );
        assert_eq!(
            translate_install_failure(
                "cannot write to /Applications/.Veil.app.update (cannot start /usr/bin/ditto (No such file or directory))"
            ),
            "לא ניתן לכתוב אל /Applications/.Veil.app.update (cannot start /usr/bin/ditto (No such file or directory))"
        );
        assert_eq!(
            translate_install_failure("hdiutil failed (exit status: 1): resource busy"),
            "hdiutil נכשל (exit status: 1): resource busy"
        );
    }
}

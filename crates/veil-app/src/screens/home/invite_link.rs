//! Reads a pasted invite link, or says plainly what is wrong with it. Nothing here opens a device
//! or the network.

use std::time::{SystemTime, UNIX_EPOCH};

use veil_security::short_invite::InviteLink;

/// Reads an invite link, or says plainly what is wrong with it.
pub(crate) fn check_invite(text: &str) -> Result<InviteLink, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(crate::i18n::tr("Paste the invite link you were sent.").to_owned());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    InviteLink::parse(text, now).map_err(|e| {
        if matches!(e, veil_security::SecurityError::Expired) {
            return crate::i18n::tr("This link has expired. Ask for a new one.").to_owned();
        }
        let reason = invite_error_reason(&e);
        crate::i18n::trf(
            "This invite link does not work: {error}",
            &[("error", &reason)],
        )
    })
}

fn invite_error_reason(err: &veil_security::SecurityError) -> String {
    use veil_security::SecurityError;
    match err {
        SecurityError::BadSignature => crate::i18n::tr("signature did not verify").to_owned(),
        SecurityError::BadKey => crate::i18n::tr("key is not valid").to_owned(),
        SecurityError::Malformed(part) => {
            let part_tr = crate::i18n::tr(part);
            crate::i18n::trf("malformed input: {part}", &[("part", part_tr)])
        }
        SecurityError::Expired => crate::i18n::tr("invite has expired").to_owned(),
        SecurityError::TooLarge => crate::i18n::tr("input is too large").to_owned(),
        SecurityError::UnknownKey => crate::i18n::tr("frame uses an unknown key").to_owned(),
        SecurityError::Replay => crate::i18n::tr("frame was replayed or is too old").to_owned(),
        SecurityError::Decrypt => crate::i18n::tr("decryption failed").to_owned(),
        SecurityError::Encrypt => crate::i18n::tr("encryption failed").to_owned(),
        SecurityError::CounterExhausted => {
            crate::i18n::tr("frame counter exhausted, rekey required").to_owned()
        }
    }
}

//! Reads a pasted invite link, or says plainly what is wrong with it. Nothing here opens a device
//! or the network.

use std::time::{SystemTime, UNIX_EPOCH};

use veil_security::short_invite::InviteLink;

/// Reads an invite link, or says plainly what is wrong with it.
pub(crate) fn check_invite(text: &str) -> Result<InviteLink, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Paste the invite link you were sent.".to_owned());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    InviteLink::parse(text, now).map_err(|e| {
        if matches!(e, veil_security::SecurityError::Expired) {
            return "This link has expired. Ask for a new one.".to_owned();
        }
        format!("This invite link does not work: {e}")
    })
}

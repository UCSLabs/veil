//! Reads a pasted invite link, or says plainly what is wrong with it. Nothing here opens a device
//! or the network.

use std::time::{SystemTime, UNIX_EPOCH};

use veil_security::short_invite::InviteLink;

/// Why a link was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub problem: String,
    /// A newer Veil might read it. Not so for an empty field or a link that has expired.
    pub maybe_newer: bool,
}

impl Refusal {
    /// What to show. `update_out` is whether a newer Veil can be had.
    pub fn said(self, update_out: bool) -> String {
        if self.maybe_newer && update_out {
            return format!(
                "{} It may be from a newer Veil: update Veil, then try again.",
                self.problem
            );
        }
        self.problem
    }
}

/// Reads an invite link, or says plainly what is wrong with it.
pub(crate) fn check_invite(text: &str) -> Result<InviteLink, Refusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal {
            problem: "Paste the invite link you were sent.".to_owned(),
            maybe_newer: false,
        });
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    InviteLink::parse(text, now).map_err(|e| {
        if matches!(e, veil_security::SecurityError::Expired) {
            return Refusal {
                problem: "This link has expired. Ask for a new one.".to_owned(),
                maybe_newer: false,
            };
        }
        Refusal {
            problem: format!("This invite link does not work: {e}"),
            maybe_newer: true,
        }
    })
}

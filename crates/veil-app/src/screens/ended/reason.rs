//! What the end screen says for each reason a call ends: a short title, one line of detail and
//! a badge.
//!
//! Purpose: the engine gives one English sentence, sometimes with a technical error on the end.
//! A person needs the few words of it that help, and the rest one hover away.
//!
//! Invariants:
//! - A reason this file does not know is shown in full, as it came. Nothing is ever hidden. It
//!   looks like a fault, and nothing is claimed about whether you were in the call.
//! - Where words of the engine's are left off the screen, [`Said::hint`] has them all.
//! - Being removed and being turned away never look like an ordinary end (WRD-10).
//! - The sentences here are the engine's own. A test looks each one up in its source.

use crate::icons::Icon;

/// What stands above the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    /// Veil's mark: the call ended as calls do.
    Logo,
    /// Someone decided it, or it needs something from you.
    Quiet(Icon),
    /// Something did not work.
    Warn(Icon),
}

/// The words for one reason, in English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said<'a> {
    pub badge: Badge,
    pub title: &'a str,
    pub detail: &'a str,
    /// The engine's whole sentence, when the screen shows less than it says.
    pub hint: &'a str,
    /// You were in the call, so its name and length mean something.
    pub joined: bool,
}

pub(super) const NEW_LINK: &str = "Ask the host for a new link.";
const REPORT: &str = "The connection report may say why.";
const NO_START: &str = "The call did not start";
const NO_HOST: &str = "Couldn't reach the host";

/// The engine's sentence, then the badge, the title and the detail. The detail is `SAME` where
/// the sentence is already short and plain.
type Known = (&'static str, Badge, &'static str, &'static str);
const SAME: &str = "=";

/// Above a reason this file does not know.
pub(super) const UNKNOWN: &str = "The call stopped";

/// Reasons that end a call you were in.
pub(super) const DURING: &[Known] = &[
    ("You left the call", Badge::Logo, "You left the call", ""),
    (
        "You ended the call for everyone.",
        Badge::Logo,
        "You ended the call",
        "",
    ),
    (
        "The host ended the call.",
        Badge::Logo,
        "The host ended the call",
        "",
    ),
    (
        "The host removed you from the call.",
        Badge::Quiet(Icon::People),
        "You were removed",
        SAME,
    ),
    (
        "The connection to the host could not be restored. Join with a new invite.",
        Badge::Warn(Icon::Signal),
        "The connection was lost",
        NEW_LINK,
    ),
    (
        "The call was lost while the host changed. Ask for a new link.",
        Badge::Warn(Icon::Signal),
        "The connection was lost",
        SAME,
    ),
    (
        "The call became too busy to keep up. Join again with a new invite.",
        Badge::Warn(Icon::Warn),
        "The call became too busy",
        NEW_LINK,
    ),
    (
        "The call became too busy while connecting. Join again with a new invite.",
        Badge::Warn(Icon::Warn),
        "The call became too busy",
        "It happened while connecting. Ask the host for a new link.",
    ),
    (
        "The call became too busy to keep up. Start a new call.",
        Badge::Warn(Icon::Warn),
        "The call became too busy",
        "Start a new call.",
    ),
    (
        "The call stopped unexpectedly.",
        Badge::Warn(Icon::Warn),
        "The call stopped unexpectedly",
        "",
    ),
];

/// Reasons that end a call before you are in it.
pub(super) const BEFORE: &[Known] = &[
    // A link is spent by the knock, so the same one never works twice.
    (
        "The host did not let you in.",
        Badge::Quiet(Icon::People),
        "The host didn't let you in",
        NEW_LINK,
    ),
    (
        "The call is full.",
        Badge::Quiet(Icon::People),
        "The call is full",
        "Ask for a new link once someone leaves.",
    ),
    (
        "This invite link was already used or has expired. Each link lets one person in, so ask the host for your own.",
        Badge::Quiet(Icon::Link),
        "This link no longer works",
        "It was already used or has expired. Ask the host for your own.",
    ),
    (
        "This invite is for a call that has ended.",
        Badge::Quiet(Icon::Link),
        "Call ended",
        SAME,
    ),
    (
        "The host changed. Ask for a new link.",
        Badge::Quiet(Icon::Link),
        "The host changed",
        NEW_LINK,
    ),
    (
        "This invite link is no longer available. Ask the host for a new one.",
        Badge::Quiet(Icon::Link),
        "This link no longer works",
        NEW_LINK,
    ),
    (
        "This invite link has expired. Ask the host for a new one.",
        Badge::Quiet(Icon::Link),
        "This link has expired",
        NEW_LINK,
    ),
    (
        "This invite link does not work.",
        Badge::Quiet(Icon::Link),
        "This link does not work",
        NEW_LINK,
    ),
    (
        "Local only needs the full invitation. Ask the host to use Full link or show its QR code.",
        Badge::Quiet(Icon::Link),
        "Local only needs the full link",
        "Ask the host to use Full link or show its QR code.",
    ),
    (
        "Update Veil to join this call.",
        Badge::Quiet(Icon::Refresh),
        "Update Veil to join",
        "This call needs a newer version.",
    ),
    (
        "The host did not answer.",
        Badge::Warn(Icon::Signal),
        NO_HOST,
        "The link may have expired, or the host has left.",
    ),
    (
        "This invite has no address your network can reach. The host's router did not open a port: ask the host to turn on UPnP, or to forward a port (Settings > Connection).",
        Badge::Warn(Icon::Signal),
        NO_HOST,
        "The host's router did not open a port. Ask them to turn on UPnP or forward a port.",
    ),
    (
        "Could not reach the call for this invite link. The call may have ended, or your network may block it: ask the host for the full link.",
        Badge::Warn(Icon::Signal),
        "Couldn't reach the call",
        "It may have ended, or your network may block it. Ask the host for the full link.",
    ),
    (
        "Hide my address needs a relay, and Local only uses none. Turn one of them off in Settings > Connection.",
        Badge::Quiet(Icon::Settings),
        NO_START,
        "Hide my address and Local only do not work together. Turn one off in Connection.",
    ),
    (
        "The rendezvous server in Settings > Connection does not let this device host. Send its owner your device key (Copy device key in Settings).",
        Badge::Warn(Icon::Signal),
        NO_START,
        "Your rendezvous server does not let this device host. Send its owner your device key.",
    ),
    (
        "Cannot make an invite.",
        Badge::Warn(Icon::Warn),
        NO_START,
        "Veil could not make an invite.",
    ),
];

/// Reasons with a technical error on the end: how the sentence begins, and whether you were in
/// the call.
pub(super) const WITH_ERROR: &[(Known, bool)] = &[
    (
        (
            "Could not reach the host. Its firewall may be blocking Veil. (",
            Badge::Warn(Icon::Signal),
            NO_HOST,
            "It may have left, or its firewall may be blocking Veil.",
        ),
        false,
    ),
    (
        (
            "Could not reach the call: ",
            Badge::Warn(Icon::Signal),
            "Couldn't reach the call",
            REPORT,
        ),
        false,
    ),
    (
        (
            "Cannot open the ",
            Badge::Warn(Icon::Signal),
            NO_START,
            "Veil could not open the network.",
        ),
        false,
    ),
    (
        (
            "Cannot reach the ",
            Badge::Warn(Icon::Signal),
            NO_START,
            "Veil could not reach a server you set in Connection.",
        ),
        false,
    ),
    (
        (
            "The call failed: ",
            Badge::Warn(Icon::Warn),
            "The call failed",
            REPORT,
        ),
        true,
    ),
];

/// What to say for `reason`, the engine's own sentence.
pub fn said(reason: &str) -> Said<'_> {
    let plain = reason.trim_end_matches('.');
    let whole = |list: &[Known]| {
        let same = |known: &&Known| known.0.trim_end_matches('.') == plain;
        list.iter().find(same).copied()
    };
    let begins = |(known, _): &&(Known, bool)| reason.starts_with(known.0);
    let (known, joined) = if let Some(known) = whole(DURING) {
        (known, true)
    } else if let Some(known) = whole(BEFORE) {
        (known, false)
    } else if let Some(&(known, joined)) = WITH_ERROR.iter().find(begins) {
        (known, joined)
    } else {
        return Said {
            badge: Badge::Warn(Icon::Warn),
            title: UNKNOWN,
            detail: reason,
            hint: "",
            joined: false,
        };
    };
    let (_, badge, title, detail) = known;
    let same = detail == SAME;
    // The title alone says it all when only the full stop is gone.
    let complete = same || plain == title;
    Said {
        badge,
        title,
        detail: if same { reason } else { detail },
        hint: if complete { "" } else { reason },
        joined,
    }
}

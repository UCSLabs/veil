//! What a call says while you are on the way in: starting, reaching the host, waiting in the
//! lobby, and linking to the others. The host's empty stage is `invite.rs`.
//!
//! Invariant: waiting in the lobby is always said on screen, never left to look like a call.

use crate::model::{Call, CallStatus};

/// The line that says where joining stands, or `None` once there is nothing to wait for.
pub fn line(call: &Call) -> Option<&'static str> {
    let alone = call.participants.len() < 2;
    match &call.status {
        CallStatus::Connecting if call.is_host => Some("Starting the call…"),
        // Direct, then hole punching, then the relay: up to about 30 s over the internet.
        CallStatus::Connecting => Some("Reaching the host. This can take up to 30 seconds."),
        CallStatus::Lobby => Some("Waiting for the host to let you in."),
        CallStatus::Live if alone && !call.is_host => Some("Connecting to the others…"),
        CallStatus::Live | CallStatus::Reconnecting | CallStatus::Ended(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_is_always_said_and_a_hosts_empty_call_is_not() {
        let now = std::time::Instant::now();
        let mut call = Call::live("t".into(), "Ana", false, now);
        call.status = CallStatus::Lobby;
        assert_eq!(line(&call), Some("Waiting for the host to let you in."));
        let mut host = Call::live("t".into(), "Ana", true, now);
        host.status = CallStatus::Live;
        assert_eq!(line(&host), None);
        host.status = CallStatus::Connecting;
        assert_eq!(line(&host), Some("Starting the call…"));
    }
}

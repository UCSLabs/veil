//! Who may be in a rendezvous room.
//!
//! Purpose: a room is named by its tag and its host's key ([`RoomKey`]). The host opens it and
//! keeps two lists: keys it allows (members, and joiners in its lobby) and lobby passes it has
//! open (`veil_security::invite::lobby_pass` of each unused invite). Anyone else is refused.
//!
//! Invariants:
//! - The host is always entitled to its own room.
//! - A pass admits one key at a time. A key that gets onto the allow list gives its pass up.
//! - [`Room::allow`] replaces both lists and drops every member they no longer cover, so a
//!   declined joiner or removed member leaves the room with its pass or listing.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;

use tokio::sync::mpsc;
use veil_security::PublicId;

use crate::protocol::ServerMsg;

pub(crate) struct Member {
    /// The endpoint this member registered from. The handshake proved it.
    pub registered: SocketAddr,
    pub outbox: mpsc::Sender<ServerMsg>,
    pub conn: quinn::Connection,
    /// The lobby pass this member registered with, if it was not on the allow list.
    pub pass: Option<[u8; 32]>,
}

impl Member {
    /// Where a peer should dial this member. Read at each introduction, not kept from
    /// registration: a member whose router gave it a new mapping keeps its link, and the
    /// address from registration would send every punch to a port that no longer answers.
    /// Never addresses the member claims.
    pub fn addrs(&self) -> Vec<SocketAddr> {
        vec![dialable(self.registered, plain(self.conn.remote_address()))]
    }
}

/// The endpoint to give out for a link that registered from `proven` and uses `current` now.
///
/// QUIC switches a link to a new address as soon as one authenticated packet arrives from it,
/// before the return path is checked, and `remote_address` already names it. A member could
/// send one packet from a forged source to point its peers at a third party. So `current` is
/// given out only when it is on the proven IP address, where a forged source gains nothing:
/// that is a router's new mapping, a change of port alone.
///
/// shortcut: a member that moved to another IP address is still introduced at `proven`, so
/// that pair falls back to the relay. Upgrade when the server can prove the return path
/// itself (a nonce the member echoes); quinn does not report path validation.
fn dialable(proven: SocketAddr, current: SocketAddr) -> SocketAddr {
    if current.ip() == proven.ip() {
        current
    } else {
        proven
    }
}

/// An IPv4 peer on a dual-stack socket as plain IPv4, not an IPv4-mapped IPv6 address, as
/// `veil_net::Link::remote_addr` gives it.
fn plain(addr: SocketAddr) -> SocketAddr {
    match addr {
        SocketAddr::V6(v6) if v6.ip().to_ipv4_mapped().is_none() => addr,
        _ => SocketAddr::new(addr.ip().to_canonical(), addr.port()),
    }
}

/// A room is named by its tag and its host's key.
pub(crate) type RoomKey = ([u8; 32], PublicId);

pub(crate) struct Room {
    pub members: HashMap<PublicId, Member>,
    /// Keys the host allows, besides itself.
    pub allowed: HashSet<PublicId>,
    /// Lobby passes the host has open.
    pub passes: HashSet<[u8; 32]>,
}

impl Room {
    pub fn new() -> Self {
        Self {
            members: HashMap::new(),
            allowed: HashSet::new(),
            passes: HashSet::new(),
        }
    }

    /// Whether `key` may stay in this room, hosted by `host`.
    pub fn entitled(&self, host: PublicId, key: PublicId, pass: Option<&[u8; 32]>) -> bool {
        key == host || self.allowed.contains(&key) || pass.is_some_and(|p| self.passes.contains(p))
    }

    /// Whether another member already registered with `pass`.
    pub fn pass_taken(&self, pass: &[u8; 32]) -> bool {
        self.members.values().any(|m| m.pass.as_ref() == Some(pass))
    }

    /// Replaces the allow list and open passes, and drops every member they no longer
    /// cover. Returns the dropped keys, whose sessions and requests the caller forgets.
    pub fn allow(
        &mut self,
        host: PublicId,
        members: Vec<PublicId>,
        passes: Vec<[u8; 32]>,
    ) -> Vec<PublicId> {
        self.allowed = members.into_iter().collect();
        self.passes = passes.into_iter().collect();
        // A member now on the allow list no longer needs its pass, which frees the pass.
        for (device, member) in &mut self.members {
            if self.allowed.contains(device) {
                member.pass = None;
            }
        }
        let dropped: Vec<PublicId> = self
            .members
            .iter()
            .filter(|(device, m)| !self.entitled(host, **device, m.pass.as_ref()))
            .map(|(device, _)| *device)
            .collect();
        for device in &dropped {
            if let Some(member) = self.members.remove(device) {
                member.conn.close(0u32.into(), b"registration revoked");
            }
        }
        dropped
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_mapped_ipv4_endpoint_is_given_out_as_plain_ipv4() {
        let sa = |text: &str| text.parse::<SocketAddr>().unwrap();
        assert_eq!(plain(sa("[::ffff:203.0.113.7]:7710")), sa("203.0.113.7:7710"));
        assert_eq!(plain(sa("203.0.113.7:7710")), sa("203.0.113.7:7710"));
        assert_eq!(plain(sa("[2a00:23c5::1]:7710")), sa("[2a00:23c5::1]:7710"));
        // A link-local endpoint keeps the interface it was seen on.
        assert_eq!(plain(sa("[fe80::1%7]:7710")), sa("[fe80::1%7]:7710"));
    }

    #[test]
    fn only_a_new_port_on_the_proven_address_is_given_out() {
        let sa = |text: &str| text.parse::<SocketAddr>().unwrap();
        let proven = sa("203.0.113.7:7710");
        // A router's new mapping: same address, new port.
        assert_eq!(dialable(proven, sa("203.0.113.7:40112")), sa("203.0.113.7:40112"));
        assert_eq!(dialable(proven, proven), proven);
        // Another address may be a forged source that QUIC has not checked yet.
        assert_eq!(dialable(proven, sa("198.51.100.9:7710")), proven);
        assert_eq!(dialable(proven, sa("[2a00:23c5::1]:7710")), proven);
    }
}

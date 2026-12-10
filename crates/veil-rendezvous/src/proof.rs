//! Proof of the address a member is dialled at.
//!
//! The server tells peers to dial a member at an address the member has proven, never one it
//! claims. Registration proves the first: the member could not finish that handshake without
//! receiving the server's replies there.
//!
//! The address can change while the link stays up, when the member moves network or its router
//! gives it a new mapping. The link's present address is not proof of the new one: QUIC adopts
//! it as soon as one authenticated packet arrives from it, before it checks the return path,
//! so a member could forge it and point its peers at a third party. quinn does not report when
//! that check passes.
//!
//! So the member proves the new address the way it proved the first, with a handshake. It
//! opens a second link from the same socket, which the network maps to the same address as its
//! registered link, and sends [`ClientMsg::ProveEndpoint`]. The server takes the address that
//! handshake came from. A link of its own also keeps old peers working: a server too old to
//! know the message closes only that link, and no client ever receives a message it does not
//! know.
//!
//! Invariants: only the key that is a member can change its own address, and only to an
//! address a handshake with that key came from.

use std::net::SocketAddr;
use std::time::Duration;

use veil_net::Node;
use veil_security::PublicId;

use crate::protocol::{ClientMsg, Refusal, ServerMsg};
use crate::room::RoomKey;
use crate::server::State;
use crate::RendezvousError;

/// How long the server may take to answer a proof once its link is up.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// Server side: `me` proved `proven` with a handshake. Introductions in `room` use it from now.
pub(crate) fn record(s: &mut State, room: RoomKey, me: PublicId, proven: SocketAddr) -> ServerMsg {
    match s.rooms.get_mut(&room).and_then(|r| r.members.get_mut(&me)) {
        Some(member) => {
            member.proven = proven;
            ServerMsg::Registered { observed: proven }
        }
        // Says only that the asker itself is not in that room.
        None => ServerMsg::Refused(Refusal::NotRegistered),
    }
}

/// Client side: proves to the server at `addrs` where this node is now, over a link of its own
/// that is closed afterwards. `node` must be the node registered in `host`'s room, so both
/// links leave from one socket. Returns the address the server will introduce this node at.
///
/// [`RendezvousError::Closed`] means the server is too old to know the message.
pub async fn prove_endpoint(
    node: &Node,
    addrs: &[SocketAddr],
    server: PublicId,
    room_tag: [u8; 32],
    host: PublicId,
) -> Result<SocketAddr, RendezvousError> {
    let link = node.connect(addrs, server).await?;
    let answer = tokio::time::timeout(ANSWER_WAIT, async {
        let (mut out, mut input) = link.open_control().await?.split();
        out.send(&ClientMsg::ProveEndpoint { room_tag, host }).await?;
        input.recv::<ServerMsg>().await
    })
    .await;
    link.close("done");
    match answer {
        Ok(Ok(ServerMsg::Registered { observed })) => Ok(observed),
        Ok(Ok(ServerMsg::Refused(reason))) => Err(RendezvousError::Refused(reason)),
        // An old server closes the link when it cannot read the message.
        Ok(_) => Err(RendezvousError::Closed),
        Err(_) => Err(RendezvousError::Timeout),
    }
}

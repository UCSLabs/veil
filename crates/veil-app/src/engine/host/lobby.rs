//! The host's list of who waits: the knocks it can still answer, the lobby rows on screen, and
//! the names guests knocked with.
//!
//! Invariants:
//! - A guest enters and leaves the list only here, so its knock and its row go together,
//!   whoever decided: the host, a moderator, or the guest by giving up.
//! - Someone who does not get in is [`forget`]-ed: their name does not stay for the call.

use std::time::Instant;

use veil_security::PublicId;

use crate::engine::session::Session;
use crate::engine::view::Knocker;

/// Who waits, oldest first: the id the interface uses, and the device key.
pub(super) type Knocks = Vec<(u32, PublicId)>;

/// Shows a guest who knocked with `name`.
pub(super) fn arrive(session: &mut Session, knocks: &mut Knocks, device: PublicId, name: &str) {
    let id = session.ids.id(device);
    let knocker = Knocker {
        id,
        device,
        name: session.knocked_as(device, name),
        safety: session.safety_with(&device),
        since: Instant::now(),
    };
    knocks.push((id, device));
    session.evidence().update(|view| view.lobby.push(knocker));
}

/// Takes a guest off the list, keeping the name they knocked with: they were let in.
pub(super) fn leave(session: &Session, knocks: &mut Knocks, device: &PublicId) {
    knocks.retain(|(_, d)| d != device);
    session
        .evidence()
        .update(|view| view.lobby.retain(|k| k.device != *device));
}

/// Takes a guest who did not get in off the list, and forgets their name.
pub(super) fn forget(session: &mut Session, knocks: &mut Knocks, device: &PublicId) {
    leave(session, knocks, device);
    session.forget_name(device);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use veil_call::{AppMessage, Moderation};

    use super::*;
    use crate::engine::host::forwarder_check::integration::Call;
    use crate::engine::host::moderated;
    use crate::engine::short;
    use crate::media::lock;
    use crate::model::Action;

    const ANA: PublicId = PublicId([7; 32]);
    const BO: PublicId = PublicId([8; 32]);
    const MODERATOR: PublicId = PublicId([9; 32]);

    fn rows(session: &Session) -> Vec<PublicId> {
        lock(&session.evidence().view)
            .lobby
            .iter()
            .map(|k| k.device)
            .collect()
    }

    fn unnamed(device: &PublicId) -> String {
        format!("Guest {}", short(device))
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_moderators_decline_clears_the_row_and_the_name() {
        let mut call = Call::start().await;
        let (host, session) = (&call.host, &mut call.session);
        let mut knocks = Knocks::new();
        arrive(session, &mut knocks, ANA, "Ana");
        arrive(session, &mut knocks, BO, "Bo");
        assert_eq!(rows(session), [ANA, BO]);
        let moderator = session.ids.id(MODERATOR);
        session.set_moderator(moderator, true).await;

        let decline = AppMessage::Moderate(Moderation::Decline(ANA.0));
        session.on_moderation(MODERATOR, &decline);
        moderated::carry_out(host, session, &mut knocks).await;

        assert_eq!(rows(session), [BO], "only the declined guest's row goes");
        assert_eq!(knocks.len(), 1);
        assert_eq!(session.name_for(&ANA), unnamed(&ANA));
        assert_eq!(session.name_for(&BO), "Bo");
    }

    /// The host declines Ana, she knocks again, and only then does a moderator's Admit, chosen
    /// for the first knock while links were being made, get its turn.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn an_admit_from_before_a_decline_never_answers_the_next_knock() {
        let mut call = Call::start().await;
        let (host, session) = (&call.host, &mut call.session);
        let mut knocks = Knocks::new();
        let moderator = session.ids.id(MODERATOR);
        session.set_moderator(moderator, true).await;
        arrive(session, &mut knocks, ANA, "Ana");
        let id = session.ids.id(ANA);
        let late = crate::engine::guest::tests::sent_after_link_up(vec![Action::Admit(id)]).await;

        moderated::act(host, session, &mut knocks, Action::Decline(id)).await;
        assert!(rows(session).is_empty());
        arrive(session, &mut knocks, ANA, "Ana");
        for action in late {
            assert_eq!(action, Action::Admit(id));
            let admit = AppMessage::Moderate(Moderation::Admit(ANA.0));
            session.on_moderation(MODERATOR, &admit);
        }
        moderated::carry_out(host, session, &mut knocks).await;
        assert_eq!(rows(session), [ANA], "the second knock still waits for a decision");
        assert_eq!(knocks.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn letting_someone_in_clears_the_row_and_keeps_the_name() {
        let mut call = Call::start().await;
        let (host, session) = (&call.host, &mut call.session);
        let mut knocks = Knocks::new();
        arrive(session, &mut knocks, ANA, "Ana");
        let id = session.ids.id(ANA);
        moderated::act(host, session, &mut knocks, Action::Admit(id)).await;
        assert!(rows(session).is_empty() && knocks.is_empty());
        assert_eq!(session.name_for(&ANA), "Ana");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_guest_who_gives_up_leaves_nothing_behind() {
        let mut call = Call::start().await;
        let session = &mut call.session;
        let mut knocks = Knocks::new();
        arrive(session, &mut knocks, ANA, "Ana");
        forget(session, &mut knocks, &ANA);
        assert!(rows(session).is_empty() && knocks.is_empty());
        assert_eq!(session.name_for(&ANA), unnamed(&ANA));
    }
}

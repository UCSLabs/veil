//! What moderators may do, carried out by the host.

use super::*;

/// A call with Hana hosting, Gil, and Ana, everyone knowing the others' names.
async fn three() -> (Side, Side, Side) {
    let mut host = hosting(meshed()).await;
    let mut gil = admit(&mut host, "Gil", meshed()).await;
    let mut ana = admit(&mut host, "Ana", meshed()).await;
    linked(&mut [&mut host, &mut gil, &mut ana]).await;
    for (side, other) in [(&mut host, "Ana"), (&mut gil, "Ana"), (&mut ana, "Gil")] {
        side.id_of(other).await;
    }
    (host, gil, ana)
}

async fn make_moderator(host: &mut Side, moderator: &mut Side, name: &str) {
    let id = host.id_of(name).await;
    host.engine.act(Action::Moderator(id, true));
    moderator.until("the role", |c| c.you_moderate).await;
    host.until("the role shown", |c| c.moderators == [id]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_moderator_sees_the_lobby_and_lets_someone_in() {
    let (mut host, mut gil, _ana) = three().await;
    make_moderator(&mut host, &mut gil, "Gil").await;
    let mut priya = Side::guest("Priya", &host, meshed());
    gil.until("the lobby", |c| c.lobby.len() == 1).await;
    gil.engine.act(Action::Admit(gil.call.lobby[0].id));
    priya.until("admission", |c| c.participants.len() == 4).await;
    host.until("empty lobby", |c| c.lobby.is_empty()).await;
    gil.until("empty lobby", |c| c.lobby.is_empty()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_moderator_mutes_and_removes_through_the_host() {
    let (mut host, mut gil, mut ana) = three().await;
    make_moderator(&mut host, &mut gil, "Gil").await;
    ana.until("the moderator", |c| c.moderators.len() == 1).await;
    let id = gil.id_of("Ana").await;
    gil.engine.act(Action::Mute(id));
    ana.until("mute", |c| c.mute_asked.is_some()).await;
    assert_eq!(ana.call.mute_asked.as_deref(), Some("Gil"));
    gil.engine.act(Action::Remove(id));
    assert_eq!(ana.until_ended().await, "The host removed you from the call.");
    host.until("two people", |c| c.participants.len() == 2).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_without_the_role_can_do_neither() {
    let (mut host, mut gil, mut ana) = three().await;
    let id = gil.id_of("Ana").await;
    gil.engine.act(Action::Remove(id));
    gil.engine.act(Action::Mute(id));
    // Gil's own side drops both, so this says nothing about the host. Its rule has a test of its
    // own: `the_host_takes_requests_from_moderators_only_and_cannot_be_removed`.
    gil.call.send("still here?", Instant::now());
    gil.act_on_outbox();
    for side in [&mut host, &mut ana] {
        side.until("message", |c| !c.chat.is_empty()).await;
        assert_eq!(side.call.participants.len(), 3);
    }
    assert!(ana.call.mute_asked.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn taking_the_role_back_hides_the_lobby_again() {
    let (mut host, mut gil, _ana) = three().await;
    make_moderator(&mut host, &mut gil, "Gil").await;
    let _priya = Side::guest("Priya", &host, meshed());
    gil.until("the lobby", |c| c.lobby.len() == 1).await;
    let id = host.id_of("Gil").await;
    host.engine.act(Action::Moderator(id, false));
    gil.until("no role", |c| !c.you_moderate && c.lobby.is_empty()).await;
    host.until("still waiting", |c| c.lobby.len() == 1 && c.moderators.is_empty()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_host_removes_someone_and_the_keys_move_on() {
    let (mut host, mut gil, mut ana) = three().await;
    let epoch = host.call.epoch;
    let id = host.id_of("Ana").await;
    host.engine.act(Action::Remove(id));
    assert_eq!(ana.until_ended().await, "The host removed you from the call.");
    host.until("a new epoch", |c| c.epoch > epoch && c.participants.len() == 2).await;
    let now = host.call.epoch;
    gil.until("the same epoch", |c| c.epoch == now && c.participants.len() == 2).await;
}

//! What moderators may do, carried out by the host.

use std::sync::atomic::Ordering;

use super::*;
use crate::engine::view::Knocker;
use crate::media::lock;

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
async fn a_moderators_clicks_during_a_link_up_are_carried_out_after_it() {
    let (mut host, mut gil, mut ana) = three().await;
    make_moderator(&mut host, &mut gil, "Gil").await;
    let (hana, ana_id) = (gil.id_of("Hana").await, gil.id_of("Ana").await);
    let used = host.call.invite_full.clone();
    let _priya = Side::guest("Priya", &host, meshed());
    host.until("Priya", |c| c.lobby.len() == 1 && c.invite_full != used).await;
    let priya = host.call.lobby[0].id;
    let _bo = Side::guest("Bo", &host, meshed());
    gil.until("both in the lobby", |c| c.lobby.len() == 2).await;
    host.until("both in the lobby", |c| c.lobby.len() == 2).await;
    // Ids differ on each side, and a lobby row is not named yet, so Bo is found by device.
    let knocker = |side: &Side, of: &dyn Fn(&Knocker) -> bool| {
        lock(&side.engine.shared.view).lobby.iter().find(|k| of(k)).cloned().expect("waiting")
    };
    let waiting = knocker(&host, &|k| k.id != priya);
    let bo = knocker(&gil, &|k| k.device == waiting.device).id;

    // Gil has to link up with Priya, and is kept there.
    let shared = gil.engine.shared.clone();
    let closed = shared.link_gate.closed.lock().await;
    host.engine.act(Action::Admit(priya));
    gil.until("the link-up", |_| shared.link_gate.waiting.load(Ordering::SeqCst)).await;
    // The link-up answers Stay at once, so the question closing shows that it took in every
    // click before it.
    shared.update(|view| view.handover.relay_ask = Some("Hana".into()));
    for click in [
        Action::Admit(bo),
        Action::Mute(hana),
        Action::Remove(ana_id),
        Action::RelayChange(true),
    ] {
        gil.engine.act(click);
    }
    gil.until("the clicks taken in", |c| c.handover.relay_ask.is_none()).await;
    assert!(gil.call.lobby.iter().all(|w| w.id != bo), "the row goes at once");
    assert!(gil.call.handover.notice.is_none(), "nobody to choose yet");

    drop(closed);
    gil.until("Bo back, with the reason", |c| {
        c.lobby.iter().any(|w| w.id == bo) && c.handover.notice.is_some()
    })
    .await;
    host.until("the mute", |c| c.mute_asked.as_deref() == Some("Gil")).await;
    assert_eq!(ana.until_ended().await, "The host removed you from the call.");
    host.until("Bo still waiting", |c| {
        c.participants.len() == 3 && c.lobby.len() == 1 && c.lobby[0].id == waiting.id
    })
    .await;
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

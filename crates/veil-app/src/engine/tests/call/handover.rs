//! A persistent call changing host (ADR 0010).

use std::sync::atomic::Ordering;

use super::*;
use crate::media::lock;
use crate::model::verify_ask;

fn persistent() -> NetConfig {
    NetConfig {
        persistent: true,
        ..meshed()
    }
}

/// Hana hosting a persistent call with Gil and Ana in it.
async fn call() -> (Side, Side, Side) {
    let mut host = hosting(persistent()).await;
    let mut gil = admit(&mut host, "Gil", meshed()).await;
    let mut ana = admit(&mut host, "Ana", meshed()).await;
    linked(&mut [&mut host, &mut gil, &mut ana]).await;
    host.id_of("Gil").await;
    ana.id_of("Gil").await;
    (host, gil, ana)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_offer_to_host_and_an_ask_to_verify_made_during_a_link_up_are_sent_after_it() {
    let (mut host, mut gil, _ana) = call().await;
    let (gil_id, hana) = (host.id_of("Gil").await, gil.id_of("Hana").await);
    let _priya = Side::guest("Priya", &host, meshed());
    host.until("Priya", |c| c.lobby.len() == 1).await;

    // Gil has to link up with Priya, and is kept there.
    let shared = gil.engine.shared.clone();
    let closed = shared.link_gate.closed.lock().await;
    host.engine.act(Action::Admit(host.call.lobby[0].id));
    gil.until("the link-up", |_| shared.link_gate.waiting.load(Ordering::SeqCst)).await;
    // The question closing shows that the link-up took in both clicks before its answer.
    shared.update(|view| view.handover.relay_ask = Some("Hana".into()));
    for click in [Action::AvailableToHost(true), Action::AskVerify(hana), Action::RelayChange(true)] {
        gil.engine.act(click);
    }
    gil.until("the clicks taken in", |c| c.handover.relay_ask.is_none()).await;
    assert!(lock(&host.engine.shared.view).handover.choices.is_empty(), "not sent yet");

    drop(closed);
    host.until("the offer", |c| c.handover.choices.iter().any(|s| s.id == gil_id)).await;
    host.until("the ask", |c| {
        c.verify_ask
            .as_ref()
            .is_some_and(|ask| ask.id == gil_id && ask.stage == verify_ask::Stage::Incoming { same: true })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_available_member_takes_over_and_the_call_goes_on() {
    let (mut host, mut gil, mut ana) = call().await;
    assert!(gil.call.handover.persistent);
    let id = host.id_of("Gil").await;
    gil.engine.act(Action::AvailableToHost(true));
    host.until("a choice", |c| c.handover.choices.iter().any(|s| s.id == id)).await;
    assert_eq!(host.call.handover.choices.len(), 1, "Ana did not offer");
    host.engine.act(Action::HandOver(Some(id)));
    assert_eq!(host.until_ended().await, "left");
    gil.until("hosting", |c| c.is_host && c.participants.len() == 2).await;
    ana.until("the new host", |c| {
        c.participants.len() == 2 && c.participants[1].is_host && c.participants[1].name == "Gil"
    })
    .await;
    assert!(!ana.call.is_host);

    // The new host's own invite works.
    gil.until("an invite", |c| !c.invite_full.is_empty()).await;
    let _priya = admit(&mut gil, "Priya", meshed()).await;
    ana.until("Priya", |c| c.participants.len() == 3).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_handover_with_nobody_available_leaves_you_the_host() {
    let (mut host, mut gil, mut ana) = call().await;
    host.engine.act(Action::HandOver(None));
    host.until("failure", |c| c.handover.stage == Stage::Failed).await;
    assert!(host.call.is_host && host.call.status == CallStatus::Live);
    // Sent after the failure, so whatever the failure told a guest has arrived before it.
    host.engine.act(Action::Chat(1, "Still here".into()));
    for side in [&mut gil, &mut ana] {
        side.until("message", |c| !c.chat.is_empty()).await;
        assert!(!side.call.is_host && side.call.status == CallStatus::Live);
        let hosts = side.call.participants.iter().filter(|p| p.is_host);
        assert_eq!(hosts.map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Hana"]);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leaving_with_nobody_available_ends_the_call_for_everyone() {
    let (mut host, mut gil, mut ana) = call().await;
    host.leave();
    assert_eq!(host.until_ended().await, "left");
    for side in [&mut gil, &mut ana] {
        assert_eq!(side.until_ended().await, "The host ended the call.");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_local_only_call_can_be_handed_over_too() {
    let config = NetConfig {
        persistent: true,
        ..local()
    };
    let mut host = hosting(config).await;
    let mut gil = admit(&mut host, "Gil", local()).await;
    linked(&mut [&mut host, &mut gil]).await;
    let id = host.id_of("Gil").await;
    gil.engine.act(Action::AvailableToHost(true));
    host.until("a choice", |c| c.handover.choices.iter().any(|s| s.id == id)).await;
    host.leave();
    host.until_ended().await;
    gil.until("hosting", |c| c.is_host && c.participants.len() == 1).await;
}

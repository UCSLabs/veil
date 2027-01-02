//! Tests for the guest loop's link-up buffering (`guest.rs`).
#![allow(clippy::unwrap_used)]

use std::future::pending;
use std::time::Duration;

use tokio::sync::mpsc::{Sender, UnboundedSender, channel, unbounded_channel};

use super::super::view::Knocker;
use super::*;

type Channels = (
    Sender<MemberEvent>,
    Receiver<MemberEvent>,
    UnboundedSender<Command>,
    UnboundedReceiver<Command>,
);

fn channels() -> Channels {
    let (event_tx, events) = channel(veil_call::EVENT_BACKLOG + 1);
    let (command_tx, commands) = unbounded_channel();
    (event_tx, events, command_tx, commands)
}

#[tokio::test]
async fn the_host_ending_the_call_interrupts_a_link_up() {
    let (event_tx, mut events, _command_tx, mut commands) = channels();
    event_tx.try_send(MemberEvent::Closed).unwrap();
    let result = link_up(
        pending(),
        &mut events,
        &mut commands,
        &mut Held::default(),
        None,
    )
    .await;
    assert_eq!(result, Err("The host ended the call.".to_string()));
}

#[tokio::test]
async fn being_removed_interrupts_a_link_up() {
    let (event_tx, mut events, _command_tx, mut commands) = channels();
    event_tx.try_send(MemberEvent::Removed).unwrap();
    let result = link_up(
        pending(),
        &mut events,
        &mut commands,
        &mut Held::default(),
        None,
    )
    .await;
    assert_eq!(
        result,
        Err("The host removed you from the call.".to_string())
    );
}

#[tokio::test]
async fn leaving_interrupts_a_link_up() {
    let (_event_tx, mut events, command_tx, mut commands) = channels();
    command_tx
        .send(Command::Leave)
        .map_err(|_| "closed")
        .unwrap();
    let result = link_up(
        pending(),
        &mut events,
        &mut commands,
        &mut Held::default(),
        None,
    )
    .await;
    assert_eq!(result, Ok(Flow::Leave));
}

#[tokio::test]
async fn other_arrivals_wait_in_order_until_the_link_up_ends() {
    let (event_tx, mut events, command_tx, mut commands) = channels();
    event_tx
        .try_send(MemberEvent::PlanRefused(CallError::Closed))
        .unwrap();
    event_tx
        .try_send(MemberEvent::PlanRefused(CallError::Timeout))
        .unwrap();
    for text in ["first", "second"] {
        let chat = Command::Act(Action::Chat(1, text.into()));
        command_tx.send(chat).map_err(|_| "closed").unwrap();
    }
    let mut held = Held::default();
    let linking = tokio::time::sleep(Duration::from_millis(50));
    let result = link_up(linking, &mut events, &mut commands, &mut held, None).await;
    assert_eq!(result, Ok(Flow::Stay));
    assert!(matches!(
        held.events.make_contiguous(),
        [
            MemberEvent::PlanRefused(CallError::Closed),
            MemberEvent::PlanRefused(CallError::Timeout)
        ]
    ));
    assert_eq!(
        held.chat,
        [
            Action::Chat(1, "first".into()),
            Action::Chat(1, "second".into())
        ]
    );
}

#[tokio::test]
async fn clicks_wait_for_the_link_up_and_only_the_newest_switch_counts() {
    let (_event_tx, mut events, command_tx, mut commands) = channels();
    for action in [
        Action::AvailableToHost(false),
        Action::Hand(true),
        Action::AvailableToHost(true),
        Action::Mute(2),
        Action::Hand(false),
    ] {
        let sent = command_tx.send(Command::Act(action));
        sent.map_err(|_| "closed").unwrap();
    }
    let mut held = Held::default();
    // Commands keep their order, so leaving last means every choice above was taken in.
    let left = command_tx.send(Command::Leave);
    left.map_err(|_| "closed").unwrap();
    let result = link_up(pending(), &mut events, &mut commands, &mut held, None).await;
    assert_eq!(result, Ok(Flow::Leave));
    assert_eq!((held.available, held.hand), (Some(true), Some(false)));
    assert_eq!(held.asks, [Action::Mute(2)]);
}

#[test]
fn everything_kept_is_handed_over_once_and_in_order() {
    let mut held = Held {
        events: [MemberEvent::Reconnecting, MemberEvent::Reconnected].into(),
        chat: [Action::Chat(1, "hi".into())].into(),
        hand: Some(true),
        asks: [Action::Mute(2), Action::Remove(3)].into(),
        undecided: true,
        available: Some(false),
        stay: true,
    };
    assert!(matches!(held.next(), Some(Due::LobbyAgain)));
    assert!(matches!(held.next(), Some(Due::StayWithRelay)), "before a later host change");
    assert!(matches!(held.next(), Some(Due::Event(MemberEvent::Reconnecting))));
    assert!(matches!(held.next(), Some(Due::Event(MemberEvent::Reconnected))));
    assert!(matches!(held.next(), Some(Due::Say(Action::Chat(1, _)))));
    assert!(matches!(held.next(), Some(Due::Hand(true))));
    assert!(matches!(held.next(), Some(Due::Ask(Action::Mute(2)))));
    assert!(matches!(held.next(), Some(Due::Ask(Action::Remove(3)))));
    assert!(matches!(held.next(), Some(Due::Available(false))));
    assert!(held.next().is_none());
}

/// What a guest still sends after a link-up in which the person chose `actions`.
async fn sent_after_link_up(actions: Vec<Action>) -> Vec<Action> {
    link_up_with(actions, None).await.asks.into()
}

/// Link-up state once each of `actions` was taken in.
async fn link_up_with(actions: Vec<Action>, shared: Option<&Shared>) -> Held {
    let (_event_tx, mut events, command_tx, mut commands) = channels();
    let actions = actions.into_iter().map(Command::Act);
    for command in actions.chain([Command::Leave]) {
        command_tx.send(command).map_err(|_| "closed").unwrap();
    }
    let mut held = Held::default();
    let result = link_up(pending(), &mut events, &mut commands, &mut held, shared).await;
    assert_eq!(result, Ok(Flow::Leave));
    held
}

#[tokio::test]
async fn a_lobby_choice_is_never_sent_late_and_says_nothing_before_the_row_is_back() {
    for choice in [Action::Admit(4), Action::Decline(4)] {
        let shared = Shared::new(eframe::egui::Context::default());
        let held = link_up_with(vec![choice, Action::Mute(2)], Some(&shared)).await;
        assert_eq!(held.asks, [Action::Mute(2)]);
        assert!(held.undecided);
        assert!(crate::media::lock(&shared.view).handover.notice.is_none());
    }
}

#[test]
fn choose_again_is_said_only_with_someone_to_choose() {
    let shared = Shared::new(eframe::egui::Context::default());
    let notice = || crate::media::lock(&shared.view).handover.notice.clone();
    shared.update(say_undecided);
    assert_eq!(notice(), None);
    shared.update(|view| {
        view.lobby.push(Knocker {
            id: 4,
            device: veil_security::PublicId([4; 32]),
            name: "Bo".into(),
            safety: String::new(),
            since: std::time::Instant::now(),
        });
    });
    shared.update(say_undecided);
    assert_eq!(notice().as_deref(), Some(UNDECIDED));
}

#[tokio::test]
async fn staying_with_the_new_relay_is_kept_and_the_question_closes() {
    let shared = Shared::new(eframe::egui::Context::default());
    shared.update(|view| view.handover.relay_ask = Some("Ana".into()));
    let held = link_up_with(vec![Action::RelayChange(true)], Some(&shared)).await;
    assert!(held.stay);
    assert_eq!(crate::media::lock(&shared.view).handover.relay_ask, None);
}

#[tokio::test]
async fn refusing_the_new_relay_leaves_during_a_link_up() {
    let (_event_tx, mut events, command_tx, mut commands) = channels();
    let sent = command_tx.send(Command::Act(Action::RelayChange(false)));
    sent.map_err(|_| "closed").unwrap();
    let mut held = Held::default();
    let linking = link_up(pending(), &mut events, &mut commands, &mut held, None);
    let result = tokio::time::timeout(Duration::from_secs(5), linking).await;
    assert_eq!(result.unwrap(), Ok(Flow::Leave));
}

#[tokio::test]
async fn withdrawing_a_waiting_verify_ask_works_with_no_place_left() {
    let mut actions = vec![Action::Mute(2); HELD_CHAT - 1];
    actions.extend([Action::AskVerify(3), Action::AnswerVerify(3, false)]);
    let asks = sent_after_link_up(actions).await;
    assert_eq!(asks, vec![Action::Mute(2); HELD_CHAT - 1]);
    // One that left before the link-up still has to be withdrawn at the other side.
    let sent = sent_after_link_up(vec![Action::AnswerVerify(3, false)]).await;
    assert_eq!(sent, [Action::AnswerVerify(3, false)]);
}

#[tokio::test]
async fn a_continuous_event_producer_cannot_grow_link_up_storage() {
    let (event_tx, mut events, _command_tx, mut commands) = channels();
    let producer = tokio::spawn(async move {
        for _ in 0..10_000 {
            if event_tx
                .send(MemberEvent::PlanRefused(CallError::Timeout))
                .await
                .is_err()
            {
                break;
            }
        }
    });
    let mut held = Held::default();
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        link_up(pending(), &mut events, &mut commands, &mut held, None),
    )
    .await
    .unwrap();
    assert_eq!(result, Err(LINK_UP_OVERLOAD.into()));
    assert_eq!(held.events.len(), HELD_EVENTS);
    drop(events);
    producer.await.unwrap();
}

#[tokio::test]
async fn excess_chat_cannot_grow_link_up_storage() {
    let (_event_tx, mut events, command_tx, mut commands) = channels();
    for id in 0..=HELD_CHAT {
        command_tx
            .send(Command::Act(Action::Chat(id as u64, "hello".into())))
            .map_err(|_| "closed")
            .unwrap();
    }
    let mut held = Held::default();
    let result = link_up(pending(), &mut events, &mut commands, &mut held, None).await;
    assert_eq!(result, Err(LINK_UP_OVERLOAD.into()));
    assert_eq!(held.chat.len(), HELD_CHAT);
}

#[test]
fn held_chat_checks_payload_limits_and_terminal_events_always_interrupt() {
    let mut held = Held::default();
    let limit = veil_call::app_msg::MAX_CHAT_CHARS;
    assert!(held.said(Action::Chat(1, "🦀".repeat(limit))).is_ok());
    assert!(held.said(Action::Chat(2, "🦀".repeat(limit + 1))).is_err());
    assert!(
        held.said(Action::React(3, "x".repeat(1_000), true))
            .is_err()
    );
    assert_eq!(held.chat.len(), 1);
    for _ in 0..HELD_EVENTS {
        held.event(MemberEvent::Reconnecting).unwrap();
    }
    assert_eq!(
        held.event(MemberEvent::Removed),
        Err("The host removed you from the call.".into())
    );
    assert!(
        held.event(MemberEvent::Overloaded)
            .unwrap_err()
            .contains("too busy")
    );
    assert_eq!(held.events.len(), HELD_EVENTS);
}

#[test]
fn join_errors_read_plainly() {
    assert_eq!(
        join_error(&CallError::Timeout, false),
        "The host did not answer."
    );
    assert!(join_error(&CallError::Closed, false).starts_with("Could not reach the call"));
    let unreachable = CallError::Net(veil_net::NetError::Timeout);
    // Allow guests is Windows host advice and was wrong for other hosts: the host's own
    // screens say it, a guest's do not.
    let text = join_error(&unreachable, false);
    assert!(
        text.starts_with("Could not reach the host. Its firewall may be blocking Veil. ("),
        "{text}"
    );
    assert!(!text.contains("Allow guests"), "{text}");
    let text = join_error(&unreachable, true);
    assert!(
        text.contains("did not open a port: ask the host to turn on UPnP, or to forward a port (Settings > Connection)."),
        "one space at each line join: {text}"
    );
}

#[test]
fn an_invite_with_only_private_addresses_reaches_nobody_outside() {
    let addr = |text: &str| -> std::net::SocketAddr { text.parse().unwrap() };
    let (lan, v6) = (addr("192.168.1.20:7710"), addr("[2a00:23c5::1]:7710"));
    let lan_relay = [addr("192.168.1.20:5000")];
    let private = [lan, addr("127.0.0.1:7710"), addr("[fe80::1]:7710")];
    assert!(none_reachable(&private, &lan_relay, true));
    assert!(
        none_reachable(&[lan, v6], &lan_relay, false),
        "IPv6 only, and this device has none"
    );
    assert!(
        !none_reachable(&[lan, v6], &lan_relay, true),
        "both have IPv6"
    );
    let public = [addr("81.2.69.160:7710"), lan];
    assert!(
        !none_reachable(&public, &lan_relay, false),
        "a public IPv4 address"
    );
    let v6_relay = [addr("[2a00:23c5::1]:5000"), lan_relay[0]];
    assert!(
        none_reachable(&[lan, v6], &v6_relay, false),
        "the host's own rendezvous on IPv6 is no use without IPv6"
    );
    assert!(!none_reachable(&[lan, v6], &v6_relay, true), "with IPv6 it is");
    let v4_relay = [addr("20.162.27.20:4433")];
    assert!(
        !none_reachable(&[lan, v6], &v4_relay, false),
        "a public relay"
    );
}

#[test]
fn a_used_invite_is_not_blamed_on_the_host() {
    let used = join_error(&CallError::Refused(RefuseReason::TokenUsed), true);
    assert!(used.contains("ask the host for your own"), "{used}");
    assert!(used.contains("one person"), "{used}");
    let declined = join_error(&CallError::Refused(RefuseReason::DeclinedByHost), true);
    assert_eq!(declined, "The host did not let you in.");
}

//! Whole calls between engines on this machine, over real links, without codecs or devices.
//!
//! Purpose: `host::run` and `guest::run` with everything they do for real (the lobby, keys,
//! plans, sealing, moderation, handover). The test holds the other end of each media queue,
//! where the encoder, decoder and speaker threads would be, so it runs without them. The
//! ignored tests in `engine/loopback.rs` cover those threads.
//!
//! Invariants:
//! - No outside server and no router: two people use Local only. Three use the host's own
//!   rendezvous, because a guest that reached the host over loopback, as only happens with
//!   everyone on one computer, has no address the host could give the others.
//! - Nothing waits a fixed time for something to happen: [`Side::until`] looks again until it
//!   has, or fails with what the call looked like.

use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use tokio::sync::mpsc;
use veil_media::{Codec, VideoHeader};
use veil_security::layer::Layer;
use veil_security::short_invite::InviteLink;

use crate::engine::audio_out::AudioIn;
use crate::engine::plan::NetConfig;
use crate::engine::session::Pipes;
use crate::engine::video_in::VideoIn;
use crate::engine::video_out::{Encoded, VideoControl};
use crate::engine::view::Shared;
use crate::engine::{Command, Engine, Taps, guest, host, invites};
use crate::keystore::KeyStore;
use crate::model::handover::Stage;
use crate::model::verify_ask;
use crate::model::{Action, Call, CallStatus, LinkPath};

mod handover;
mod media;
mod moderation;

/// Long enough for a busy CI machine; a call on one machine takes well under a second.
const PATIENCE: Duration = Duration::from_secs(30);

/// One person: their engine, what their screen shows, and the media ends a test may hold.
struct Side {
    engine: Engine,
    call: Call,
    encoded: mpsc::Sender<Encoded>,
    keyframes: mpsc::Sender<u32>,
    pictures: Receiver<VideoIn>,
    sounds: Receiver<AudioIn>,
    control: Arc<VideoControl>,
}

fn local() -> NetConfig {
    NetConfig {
        local_only: true,
        ..NetConfig::default()
    }
}

/// Settings for a call where guests need links to each other.
fn meshed() -> NetConfig {
    NetConfig::default()
}

impl Side {
    fn host(name: &str, config: NetConfig) -> Self {
        Self::start(name, None, config)
    }

    /// Joins with the newest invite `host` shows.
    fn guest(name: &str, host: &Side, config: NetConfig) -> Self {
        let link = InviteLink::parse(&host.call.invite_full, invites::now_unix());
        Self::start(name, Some(link.expect("the host's invite")), config)
    }

    fn start(name: &str, link: Option<InviteLink>, config: NetConfig) -> Self {
        let keys = KeyStore::open(None);
        let identity = keys.identity();
        let shared = Arc::new(Shared::new(egui::Context::default()));
        shared.update(|view| view.hosting = link.is_none());
        // Nothing reads the camera and screen taps: a test puts encoded pictures in directly.
        let (video, _) = sync_channel(1);
        let (screen, _) = sync_channel(1);
        let (audio, sound) = mpsc::channel(8);
        let (share_audio, share_sound) = mpsc::channel(8);
        let (encoded, encoded_rx) = mpsc::channel(8);
        let (keyframes, keyframes_rx) = mpsc::channel(8);
        let (video_in, pictures) = sync_channel(64);
        let (audio_in, sounds) = sync_channel(64);
        let control = Arc::new(VideoControl::default());
        let pipes = Pipes {
            encoded: encoded_rx,
            sound,
            share_sound,
            keyframes: keyframes_rx,
            video_in,
            audio_in,
            control: control.clone(),
            screen_control: Arc::default(),
            data: Arc::default(),
        };
        let (commands, commands_rx) = mpsc::unbounded_channel();
        let (seen, your_name) = (shared.clone(), name.to_owned());
        let is_host = link.is_none();
        tokio::spawn(async move {
            let shared = seen.clone();
            let result = match link {
                None => host::run(identity, config, &your_name, shared, pipes, commands_rx).await,
                Some(link) => {
                    guest::run(identity, link, config, &your_name, shared, pipes, commands_rx).await
                }
            };
            let reason = result.err().unwrap_or_else(|| "left".into());
            seen.update(|view| view.status = CallStatus::Ended(reason));
        });
        Self {
            engine: Engine {
                runtime: None,
                task: None,
                commands,
                shared,
                keys: Arc::new(Mutex::new(keys)),
                taps: Taps {
                    video,
                    screen,
                    audio,
                    share_sound: share_audio,
                },
                _workers: Vec::new(),
            },
            call: Call::live("Call".into(), name, is_host, Instant::now()),
            encoded,
            keyframes,
            pictures,
            sounds,
            control,
        }
    }

    /// Follows the call until `done`.
    #[track_caller]
    fn until<'a>(
        &'a mut self,
        what: &'a str,
        mut done: impl FnMut(&Call) -> bool + 'a,
    ) -> impl Future<Output = ()> + 'a {
        let at = std::panic::Location::caller();
        async move {
            let deadline = Instant::now() + PATIENCE;
            loop {
                self.engine.sync(&mut self.call, Instant::now());
                if done(&self.call) {
                    return;
                }
                assert!(
                    Instant::now() < deadline,
                    "{at}: no {what}: {:?} {:?}",
                    self.call.status,
                    self.call.participants
                );
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
    }

    async fn until_ended(&mut self) -> String {
        self.until("end", |c| matches!(c.status, CallStatus::Ended(_))).await;
        match &self.call.status {
            CallStatus::Ended(why) => why.clone(),
            _ => String::new(),
        }
    }

    /// The id this side has for `name`, once their name has arrived.
    async fn id_of(&mut self, name: &str) -> u32 {
        self.until(name, |c| c.participants.iter().any(|p| p.name == name)).await;
        let people = &self.call.participants;
        people.iter().find(|p| p.name == name).expect("named").id
    }

    /// Hands over what the interface asked for, as `CallView` does each frame.
    fn act_on_outbox(&mut self) {
        for action in self.call.outbox.drain(..) {
            self.engine.act(action);
        }
    }

    fn leave(&self) {
        let _ = self.engine.commands.send(Command::Leave);
    }
}

async fn hosting(config: NetConfig) -> Side {
    let mut host = Side::host("Hana", config);
    host.until("invite", |c| c.status == CallStatus::Live && !c.invite.is_empty()).await;
    host
}

/// `name` joins, waits in the lobby, and is let in.
async fn admit(host: &mut Side, name: &str, config: NetConfig) -> Side {
    let mut guest = Side::guest(name, host, config);
    let people = host.call.participants.len();
    guest.until("lobby", |c| c.status == CallStatus::Lobby).await;
    host.until("knock", |c| c.lobby.len() == 1).await;
    host.engine.act(Action::Admit(host.call.lobby[0].id));
    host.until("arrival", |c| c.participants.len() == people + 1).await;
    guest
        .until("admission", |c| {
            c.status == CallStatus::Live && c.participants.len() == people + 1
        })
        .await;
    guest
}

/// Both sides have a link to everyone they see.
async fn linked(sides: &mut [&mut Side]) {
    for side in sides {
        side.until("links", |c| {
            c.participants.iter().all(|p| p.is_you || p.path != LinkPath::Pending)
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_waits_in_the_lobby_until_the_host_lets_them_in() {
    let mut host = hosting(local()).await;
    let first = host.call.invite_full.clone();
    assert_eq!(host.call.invite, first, "Local only shows the full link");
    let guest = admit(&mut host, "Gil", local()).await;
    host.until("a fresh invite", |c| c.invite_full != first && c.invites_used == 1).await;
    let (theirs, ours) = (&guest.call.participants[1], &host.call.participants[1]);
    assert!(theirs.is_host && !ours.is_host);
    assert_eq!(theirs.safety, ours.safety, "one safety number, seen from both sides");
    assert_ne!(theirs.side, ours.side);
    assert!(host.call.epoch >= 1 && host.call.epoch == guest.call.epoch);
    assert_eq!(host.call.group, guest.call.group);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn names_chat_reactions_and_hands_cross_both_ways() {
    let mut host = hosting(local()).await;
    let mut guest = admit(&mut host, "Gil", local()).await;
    host.id_of("Gil").await;
    guest.id_of("Hana").await;

    guest.call.send("Hello\nfrom Gil", Instant::now());
    guest.act_on_outbox();
    host.until("message", |c| c.chat.iter().any(|m| m.text == "Hello\nfrom Gil")).await;
    assert_eq!((host.call.chat[0].from.as_str(), host.call.unread), ("Gil", 1));

    let id = host.call.chat[0].id.expect("an id");
    host.call.react(id, "👍");
    host.act_on_outbox();
    guest.until("reaction", |c| c.chat[0].reactions.iter().any(|r| r.emoji == "👍")).await;

    guest.engine.act(Action::Hand(true));
    host.until("raised hand", |c| c.participants[1].hand_raised).await;
    guest.engine.act(Action::Hand(false));
    host.until("lowered hand", |c| !c.participants[1].hand_raised).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_declined_guest_never_sees_the_call() {
    let mut host = hosting(local()).await;
    let mut guest = Side::guest("Gil", &host, local());
    host.until("knock", |c| c.lobby.len() == 1).await;
    host.engine.act(Action::Decline(host.call.lobby[0].id));
    let why = guest.until_ended().await;
    assert!(why.contains("host"), "{why}");
    assert_eq!(guest.call.participants.len(), 1);
    host.until("empty lobby", |c| c.lobby.is_empty()).await;
    assert_eq!(host.call.participants.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_used_invite_lets_nobody_else_in() {
    let mut host = hosting(local()).await;
    let used = InviteLink::parse(&host.call.invite_full, invites::now_unix()).expect("invite");
    let _gil = admit(&mut host, "Gil", local()).await;
    let mut mal = Side::start("Mal", Some(used), local());
    mal.until_ended().await;
    host.until("nobody new", |c| c.lobby.is_empty() && c.participants.len() == 2).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_the_lobby_off_a_guest_comes_straight_in() {
    let mut host = hosting(local()).await;
    let old = host.call.invite_full.clone();
    host.engine.act(Action::Lobby(false));
    // The switch shows off at once, before the gate is. A knock in between waits as usual. The
    // host takes choices in order, so once this link is new, the gate has changed too.
    host.engine.act(Action::InviteUntilEnd(true));
    host.until("a link made after the switch", |c| c.invite_full != old).await;
    assert!(!host.call.lobby_on);
    let first = host.call.invite_full.clone();
    let mut guest = Side::guest("Gil", &host, local());
    guest.until("the call", |c| c.status == CallStatus::Live && c.participants.len() == 2).await;
    host.until("a fresh invite", |c| c.invites_used == 1 && c.invite_full != first).await;
    assert!(host.call.lobby.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leaving_and_ending_each_tell_the_other_side() {
    let mut host = hosting(local()).await;
    let mut gil = admit(&mut host, "Gil", local()).await;
    gil.leave();
    assert_eq!(gil.until_ended().await, "left");
    host.until("Gil to go", |c| c.participants.len() == 1).await;

    let mut ana = admit(&mut host, "Ana", local()).await;
    host.engine.act(Action::EndCall);
    assert_eq!(host.until_ended().await, "left");
    assert_eq!(ana.until_ended().await, "The host ended the call.");
    let report = ana.engine.diagnostics().report;
    assert_eq!(report.end, Some(crate::diagnostics::End::HostEnded));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leaving_the_lobby_cancels_the_join() {
    let mut host = hosting(local()).await;
    let mut guest = Side::guest("Gil", &host, local());
    guest.until("lobby", |c| c.status == CallStatus::Lobby).await;
    guest.leave();
    assert_eq!(guest.until_ended().await, "left");
    host.until("only you", |c| c.participants.len() == 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invite_can_last_until_the_call_ends() {
    let mut host = hosting(local()).await;
    let (hour, link) = (host.call.invite_expires, host.call.invite_full.clone());
    host.engine.act(Action::InviteUntilEnd(true));
    host.until("a longer link", |c| c.invite_full != link).await;
    assert!(host.call.invite_until_end && host.call.invite_expires > hour + 24 * 3_600);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hide_my_address_with_local_only_stops_before_any_socket() {
    let config = NetConfig {
        relay_only: true,
        ..local()
    };
    let host = hosting(local()).await;
    let mut sides = [
        Side::host("Hana", config.clone()),
        Side::guest("Gil", &host, config),
    ];
    for side in &mut sides {
        let why = side.until_ended().await;
        assert!(why.starts_with("Hide my address needs a relay"), "{why}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ask_to_verify_reaches_the_other_side_with_the_same_number() {
    let mut host = hosting(local()).await;
    let mut guest = admit(&mut host, "Gil", local()).await;
    let gil = host.id_of("Gil").await;
    let hana = guest.id_of("Hana").await;
    host.call.ask_verify(gil);
    host.act_on_outbox();
    let incoming = verify_ask::Stage::Incoming { same: true };
    guest
        .until("ask", |c| c.verify_ask.as_ref().is_some_and(|a| a.stage == incoming))
        .await;
    guest.engine.act(Action::AnswerVerify(hana, true));
    let comparing = verify_ask::Stage::Comparing { same: true };
    host.until("answer", |c| c.verify_ask.as_ref().is_some_and(|a| a.stage == comparing)).await;
    assert!(!host.call.participants[1].verified, "a person still has to say so");
    host.engine.act(Action::Verify(gil, true));
    host.until("verified", |c| c.participants[1].verified).await;
}

//! Sound and pictures sealed on one side and opened on the other.

use std::sync::atomic::Ordering;

use super::*;

async fn pair() -> (Side, Side) {
    let mut host = hosting(local()).await;
    let mut guest = admit(&mut host, "Gil", local()).await;
    linked(&mut [&mut host, &mut guest]).await;
    (host, guest)
}

/// Sends again and again until something arrives: media is allowed to be lost.
async fn until_arrives<T>(what: &str, mut send: impl FnMut(), received: &Receiver<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        send();
        tokio::time::sleep(Duration::from_millis(5)).await;
        if let Ok(arrived) = received.try_recv() {
            return arrived;
        }
        assert!(Instant::now() < deadline, "no {what} arrived");
    }
}

fn picture(screen: bool) -> Vec<u8> {
    let header = VideoHeader {
        codec: Codec::H264,
        picture: 5,
        reference: None,
        needs_lower: false,
        screen,
        timestamp_us: 1,
        width: 16,
        height: 16,
    };
    header.write(b"bitstream").expect("payload")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn your_microphone_arrives_as_your_voice() {
    let (host, mut guest) = pair().await;
    let tap = host.engine.taps().audio;
    let send = || {
        let _ = tap.try_send(vec![0.0; 960]);
    };
    let sound = until_arrives("sound", send, &guest.sounds).await;
    assert_eq!(sound.id, guest.id_of("Hana").await);
    assert!(!sound.header.share && !sound.packet.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn computer_sound_arrives_marked_as_the_shares() {
    let (host, guest) = pair().await;
    let tap = guest.engine.taps().share_sound;
    let send = || {
        let _ = tap.try_send(vec![0.0; 1_920]);
    };
    let sound = until_arrives("share sound", send, &host.sounds).await;
    assert!(sound.header.share);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn camera_and_screen_pictures_arrive_as_they_were_encoded() {
    let (host, guest) = pair().await;
    for screen in [false, true] {
        let send = || {
            let _ = host.encoded.try_send(Encoded {
                layer: Layer::BASE,
                payload: picture(screen),
            });
        };
        // A camera picture may still be on its way when the screen's turn comes.
        loop {
            let arrived = until_arrives("picture", send, &guest.pictures).await;
            let header = VideoHeader::read(&arrived.payload).expect("header").0;
            if header.screen == screen {
                assert!(arrived.payload == picture(screen), "screen {screen}");
                break;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_keyframe_request_reaches_the_sender() {
    let (host, mut guest) = pair().await;
    let hana = guest.id_of("Hana").await;
    let asked = &host.control.keyframe;
    asked.store(false, Ordering::Relaxed);
    let deadline = Instant::now() + PATIENCE;
    while !asked.load(Ordering::Relaxed) {
        assert!(Instant::now() < deadline, "the request never arrived");
        let _ = guest.keyframes.try_send(hana);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_link_is_measured_and_the_report_names_nobody() {
    let (host, guest) = pair().await;
    guest.engine.watch(vec![(1, 640.0)]);
    let deadline = Instant::now() + PATIENCE;
    while host.engine.stats().0.links.is_empty() {
        assert!(Instant::now() < deadline, "no link was measured");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let snapshot = host.engine.diagnostics();
    assert!(snapshot.sampled && snapshot.rtt_ms.is_some());
    assert_eq!(snapshot.peers.len(), 1);
    assert!(!snapshot.report.ended);
    let text = snapshot.export(crate::diagnostics::Include::default());
    assert!(!text.contains("Gil") && !text.contains("Hana"));
}

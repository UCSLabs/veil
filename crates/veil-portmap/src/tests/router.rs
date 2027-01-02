//! Leases asked of, renewed at and given back to a router played by the test, on loopback.
//!
//! Purpose: what [`Lease`] does with each kind of answer. Finding a real router (the default
//! gateway, the UPnP search) is not covered here.
//!
//! PCP and NAT-PMP have one fixed port, so each test's router has a loopback address of its
//! own. macOS has 127.0.0.1 only, so those tests do not run there.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[cfg(not(target_os = "macos"))]
use tokio::net::UdpSocket;

use super::super::*;
use crate::upnp::text::RouterUrl;

const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;
const OUTSIDE: Ipv4Addr = Ipv4Addr::new(81, 2, 69, 160);
const PORT: u16 = 47_710;

/// Everything a router was asked, oldest first.
type Asked<T> = Arc<Mutex<Vec<T>>>;

fn asked<T: Clone>(log: &Asked<T>) -> Vec<T> {
    log.lock().unwrap().clone()
}

/// A PCP and NAT-PMP router at 127.0.0.`last`, giving `answer`'s reply to each request.
#[cfg(not(target_os = "macos"))]
async fn router(
    last: u8,
    answer: impl Fn(usize, &[u8]) -> Option<Vec<u8>> + Send + 'static,
) -> (Ipv4Addr, Asked<Vec<u8>>) {
    let ip = Ipv4Addr::new(127, 0, 0, last);
    let socket = UdpSocket::bind((ip, SERVER_PORT)).await.unwrap();
    let log = Asked::default();
    let seen = log.clone();
    tokio::spawn(async move {
        let mut buf = [0u8; 1_100];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            let count = {
                let mut seen = seen.lock().unwrap();
                seen.push(buf[..n].to_vec());
                seen.len()
            };
            if let Some(reply) = answer(count, &buf[..n]) {
                let _ = socket.send_to(&reply, from).await;
            }
        }
    });
    (ip, log)
}

/// A PCP answer: `code` 0 maps `port` on [`OUTSIDE`] for as long as was asked.
#[cfg(not(target_os = "macos"))]
fn pcp_answer(request: &[u8], code: u8, port: u16) -> Vec<u8> {
    let mut answer = request.to_vec();
    answer[1] |= 0x80;
    answer[3] = code;
    answer[42..44].copy_from_slice(&port.to_be_bytes());
    answer[44..60].copy_from_slice(&OUTSIDE.to_ipv6_mapped().octets());
    answer
}

/// A NAT-PMP answer: [`OUTSIDE`] for the address, or a mapping to `port` for two minutes.
#[cfg(not(target_os = "macos"))]
fn natpmp_answer(request: &[u8], port: u16) -> Vec<u8> {
    let mut answer = vec![0, request[1] | 0x80, 0, 0, 0, 0, 0, 1];
    if request.len() == 2 {
        answer.extend(OUTSIDE.octets());
    } else {
        answer.extend(&request[4..6]);
        answer.extend(port.to_be_bytes());
        answer.extend(120u32.to_be_bytes());
    }
    answer
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_pcp_lease_is_renewed_at_the_port_given_and_then_deleted() {
    let (gateway, log) = router(11, |count, request| {
        Some(pcp_answer(request, 0, if count < 3 { 50_001 } else { 50_002 }))
    })
    .await;
    let mut lease = open_pcp(LOCAL, gateway, PORT).await.ok().unwrap();
    assert_eq!(lease.protocol(), Protocol::Pcp);
    assert_eq!(lease.external(), SocketAddrV4::new(OUTSIDE, 50_001));
    assert_eq!(lease.renew_at(), Some(lease.granted + LIFETIME / 2));
    assert_eq!(lease.renew().await, Ok(false));
    assert_eq!(lease.renew().await, Ok(true), "the router moved it");
    assert_eq!(lease.external().port(), 50_002);
    lease.close().await;

    let log = asked(&log);
    let port = |r: &[u8]| u16::from_be_bytes([r[42], r[43]]);
    assert_eq!(port(&log[0]), PORT, "asks for the call's own port first");
    assert_eq!(port(&log[1]), 50_001, "then for the one it was given");
    assert!(log.iter().all(|r| r[24..36] == log[0][24..36]), "one nonce");
    assert_eq!(log[3][4..8], [0; 4], "a lifetime of zero deletes it");
    assert_eq!(port(&log[3]), 50_002, "at the port the router moved it to");
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_pcp_refusal_is_named_and_natpmp_is_tried_only_when_the_router_says_so() {
    let (refuses, _) = router(12, |_, request| Some(pcp_answer(request, 2, 0))).await;
    let Err(Fallback::Failed(why)) = open_pcp(LOCAL, refuses, PORT).await else {
        panic!("a refusal is a failure");
    };
    assert_eq!(why, "not authorised");
    let (older, _) = router(13, |_, _| Some(vec![0, 0x81, 0, 1])).await;
    let answer = open_pcp(LOCAL, older, PORT).await;
    assert!(matches!(answer, Err(Fallback::NatPmp)));
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_refused_renewal_keeps_the_address_and_says_why() {
    let (gateway, _) = router(14, |count, request| {
        Some(pcp_answer(request, if count == 1 { 0 } else { 9 }, PORT))
    })
    .await;
    let mut lease = open_pcp(LOCAL, gateway, PORT).await.ok().unwrap();
    assert_eq!(lease.renew().await, Err("no resources".into()));
    assert_eq!(lease.external(), SocketAddrV4::new(OUTSIDE, PORT));
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_natpmp_lease_keeps_the_routers_address_through_a_renewal() {
    let (gateway, log) = router(15, |_, request| Some(natpmp_answer(request, 50_003))).await;
    let mut lease = open_natpmp(LOCAL, gateway, PORT).await.unwrap();
    assert_eq!(lease.protocol(), Protocol::NatPmp);
    assert_eq!(lease.external(), SocketAddrV4::new(OUTSIDE, 50_003));
    assert_eq!(lease.renew_at(), Some(lease.granted + Duration::from_secs(60)));
    assert_eq!(lease.renew().await, Ok(false));
    assert_eq!(lease.external(), SocketAddrV4::new(OUTSIDE, 50_003));
    lease.close().await;

    let log = asked(&log);
    assert_eq!(log[0], [0, 0], "the address first");
    assert_eq!(log[2][6..8], 50_003u16.to_be_bytes(), "renews what it holds");
    assert_eq!(log[3][6..12], [0; 6], "no port and no lifetime deletes it");
}

#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn a_natpmp_refusal_of_the_address_or_the_mapping_is_named() {
    for (last, refused) in [(16, 0), (17, 1)] {
        let (gateway, _) = router(last, move |_, request| {
            let mut answer = natpmp_answer(request, PORT);
            answer[3] = if request[1] == refused { 2 } else { 0 };
            Some(answer)
        })
        .await;
        let why = open_natpmp(LOCAL, gateway, PORT).await.err();
        assert_eq!(why.as_deref(), Some("not authorised (turned off on the router)"));
    }
}

/// A UPnP router's control address, answering each request with the next of `replies`
/// (a status and a body).
fn igd(replies: Vec<(u16, String)>) -> (upnp::Igd, Asked<String>) {
    let listener = TcpListener::bind((LOCAL, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Asked::default();
    let seen = log.clone();
    std::thread::spawn(move || {
        for (status, body) in replies {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut text = Vec::new();
            let mut buf = [0u8; 4_096];
            while !text.ends_with(b"</s:Envelope>\r\n") {
                match stream.read(&mut buf) {
                    Ok(n) if n > 0 => text.extend(&buf[..n]),
                    _ => break,
                }
            }
            seen.lock().unwrap().push(String::from_utf8(text).unwrap());
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
            let _ = write!(stream, "{head}Connection: close\r\n\r\n{body}");
        }
    });
    let igd = upnp::Igd {
        control: RouterUrl::parse(&format!("http://127.0.0.1:{port}/ctl")).unwrap(),
        service: "urn:schemas-upnp-org:service:WANIPConnection:1".into(),
    };
    (igd, log)
}

fn upnp_lease(igd: upnp::Igd, permanent: bool) -> Lease {
    Lease {
        way: Way::Upnp { igd, permanent },
        local: LOCAL,
        port: PORT,
        external: SocketAddrV4::new(OUTSIDE, 50_004),
        lifetime: (!permanent).then_some(LIFETIME),
        granted: Instant::now(),
    }
}

#[tokio::test]
async fn a_upnp_lease_is_renewed_and_removed_at_its_outside_port() {
    let (igd, log) = igd(vec![(200, String::new()), (200, String::new())]);
    let mut lease = upnp_lease(igd, false);
    assert_eq!(lease.protocol(), Protocol::Upnp);
    assert_eq!(lease.renew().await, Ok(false));
    lease.close().await;
    let log = asked(&log);
    assert!(log[0].contains("WANIPConnection:1#AddPortMapping\""));
    for part in [
        "<NewExternalPort>50004</NewExternalPort>",
        "<NewInternalPort>47710</NewInternalPort>",
        "<NewInternalClient>127.0.0.1</NewInternalClient>",
        "<NewProtocol>UDP</NewProtocol>",
        "<NewLeaseDuration>1200</NewLeaseDuration>",
    ] {
        assert!(log[0].contains(part), "{part} in {}", log[0]);
    }
    assert!(log[1].contains("#DeletePortMapping\""));
    assert!(log[1].contains("<NewExternalPort>50004</NewExternalPort>"));
}

#[tokio::test]
async fn a_permanent_upnp_mapping_never_asks_for_a_lease() {
    let (igd, log) = igd(vec![(200, String::new())]);
    let mut lease = upnp_lease(igd, true);
    assert_eq!(lease.renew_at(), None);
    assert_eq!(lease.renew().await, Ok(false));
    assert_eq!(lease.renew_at(), None);
    assert!(asked(&log)[0].contains("<NewLeaseDuration>0</NewLeaseDuration>"));
}

#[tokio::test]
async fn upnp_errors_keep_their_code_and_say_what_happened() {
    let fault = |code| format!("<s:Fault><errorCode>{code}</errorCode></s:Fault>");
    let (igd, _) = igd(vec![
        (500, fault(upnp::CONFLICT)),
        (500, fault(upnp::ONLY_PERMANENT_LEASES)),
        (503, String::from("busy")),
    ]);
    let mut errors = Vec::new();
    for _ in 0..3 {
        let e = upnp::add(&igd, PORT, LOCAL, PORT, LIFETIME).await.unwrap_err();
        errors.push((e.code, e.text));
    }
    assert_eq!(errors[0].0, Some(upnp::CONFLICT));
    assert_eq!(errors[0].1, "the port is already mapped to another device (718)");
    assert_eq!(errors[1].0, Some(upnp::ONLY_PERMANENT_LEASES));
    assert_eq!(errors[2], (None, "the router answered 503".into()));
}

#[tokio::test]
async fn the_outside_address_is_read_or_reported_missing() {
    let body = "<NewExternalIPAddress>81.2.69.160</NewExternalIPAddress>";
    let (igd, log) = igd(vec![(200, body.into()), (200, "<a/>".into())]);
    assert_eq!(upnp::external_ip(&igd).await.ok(), Some(OUTSIDE));
    assert!(asked(&log)[0].contains("#GetExternalIPAddress\""));
    let missing = upnp::external_ip(&igd).await.unwrap_err();
    assert_eq!(missing.text, "the router gave no external address");
}

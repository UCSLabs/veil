# Veil keeps its own connection layer and revisits iroh after 2.0

Status: accepted (2026-12-27). A decision from reading, not from a test. Nothing was built or
measured.

[iroh](https://www.iroh.computer/) is an open-source Rust library that connects devices by
public key over QUIC, directly where it can and through a relay where it cannot. That overlaps
with `veil-net` and `veil-rendezvous`. It does not cover MLS, the lobby, call plans or media.
The roadmap held it as a comparison task with five conditions. This ADR records the result
for iroh 1.7.0 (2026-12-10).

Veil does not move to iroh now. Two narrower ideas stay open: testing noq, iroh's QUIC library,
in place of quinn, and learning from iroh's relay for NET-01.

## Result against the roadmap's conditions

| Condition | Result for iroh 1.7.0 |
|---|---|
| No mandatory public discovery or default relay | Met with care. The `N0` preset uses n0's DNS and relays; an endpoint can be built without it, and the relay can be self-hosted. Router port mapping is on by default and would need turning off |
| Preserved pinned identities | At risk. Both use Ed25519 keys today. iroh 2.0 is announced as "very soon", will probably make the endpoint ID a hash over Ed25519 and ML-DSA keys, and its interoperability with 1.x is undecided. Veil's device key is also its MLS signature key and the basis of safety codes |
| Local only enforcement | Not met. Veil filters every send and receive at the UDP socket (`crates/veil-net/src/local.rs`). No stable equivalent was found in iroh's endpoint builder; custom transports and path selection are marked unstable |
| Bounded behaviour | Mixed. Ten advisories were published from 2026-10-05 to 2026-12-02, four rated high. All are fixed, and most concern the relay or relay traffic |
| Mobile and recovery performance | Unknown. Needs a real-device test |

## Other reasons to wait

- **Address privacy.** iroh's documentation lists relay-only mode as upcoming. IP transports can
  already be removed, but for a whole endpoint. An open issue
  ([3535](https://github.com/n0-computer/iroh/issues/3535)) reports that direct addresses are
  shared before the application can check who is connecting.
- **Host privacy.** Veil's port knock (`crates/veil-net/src/knock.rs`) hides a host's device key from
  scanners. No equivalent was found in iroh.
- **Open connection faults.** Hole punching can fail for a whole connection on some home routers
  ([4783](https://github.com/n0-computer/iroh/issues/4783)). A direct path that works in one
  direction only can stop the relay fallback
  ([4691](https://github.com/n0-computer/iroh/issues/4691)).
- **Calls are unproven.** `iroh-live` supports calls but describes itself as an early tech preview.
- **No third-party security audit was found.**

## Considered options

- **Move to iroh now.** Rejected for the reasons above. It would give TCP 443 fallback and hybrid
  key exchange sooner, and multipath QUIC, which Veil has not planned, but would put Local only and
  pinned identities at risk.
- **Keep quinn and never look again.** Rejected. iroh is ahead on TCP 443 fallback
  (NET-01) and hybrid key exchange (PQ-01), and has multipath QUIC.
- **Keep Veil's layer, test noq, and look at iroh again later** (chosen). noq started as a quinn
  fork and still accepts a custom UDP socket, so the Local only filter could probably stay.

## What this means for planned work

- **NET-01:** iroh's relay carries traffic over HTTPS on TCP 443, upgraded to a WebSocket. Compare
  that design in the transport ADR, and turn its relay advisories into test cases: ping floods,
  clients that never read, empty and oversized frames, a login challenge not bound to the relay,
  a batch frame whose segment size exceeds the receive buffer
  ([GHSA-7cq4-mhxw-xw78](https://github.com/n0-computer/iroh/security/advisories/GHSA-7cq4-mhxw-xw78)),
  and a relay that never finishes closing
  ([GHSA-9cgq-f6jg-g7w6](https://github.com/n0-computer/iroh/security/advisories/GHSA-9cgq-f6jg-g7w6)).
  Test the client against a hostile relay as well as the relay against a hostile client.
- **CC-01:** compare quinn's BBR with a custom media controller. Add noq's BBR3 if a noq test is
  approved (see below).
- **PQ-01:** noq offers X25519MLKEM768 on the ring backend, with ML-KEM in pure Rust. The
  `ml-kem` crate it uses says it has had no independent audit; weigh that in the PQ-01 ADR. This
  covers transport only; MLS still needs its own hybrid suite. Two checks for any hybrid change:
  - iroh accepts older classical-only peers by default. PQ-01 forbids a silent fallback, so do not
    copy that default.
  - The port knock refuses a repeated ClientHello. A HelloRetryRequest repeats it when the listener
    picks a group the dialler sent no key share for. Which share an older copy sends depends on
    its rustls version: every release up to v0.1.20 sends X25519 only, and `main` since 14/12/2026
    sends P-384 only. A listener that offers both picks P-384, whatever the order of its list. So
    keeping P-384 refuses the released versions, and dropping it refuses copies built from `main`.
    Settle the classical groups before the next release, so that only one kind of older copy
    exists. Then choose a list that sends that kind no retry, and test it with each released
    version, dialling both ways.

Testing noq is a candidate task, not approved work, so no planned work depends on it. It has not
been compiled against Veil, and its multipath support is described by its authors as young.

## When to look at iroh again

Reopen this decision when all of these are true:

1. iroh 2.0 is released, its identity format is final, and its compatibility policy is published.
2. Relay-only mode has shipped, and an application can withhold direct addresses until it has
   checked the peer.
3. The faults in issues 4783 and 4691 are fixed in a released version, not only closed.
4. A stable API lets Veil enforce Local only on actual sends and receives.

Then build a small prototype outside the app and measure it against the five conditions, including
phone network changes. Adoption still needs its own ADR.

## Sources

Read on 2026-12-27: the iroh 1.7.0 source, its
[security advisories](https://github.com/n0-computer/iroh/security/advisories),
[1.7.0 announcement](https://www.iroh.computer/blog/iroh-1-7-0),
[privacy page](https://docs.iroh.computer/concepts/security-privacy.md),
[FAQ](https://docs.iroh.computer/about/faq.md),
[noq announcement](https://www.iroh.computer/blog/noq-announcement) and
[iroh-live](https://github.com/n0-computer/iroh-live).

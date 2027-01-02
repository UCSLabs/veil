# Veil holds its keys in ASR's locked memory, once ASR has been independently reviewed

Status: proposed (2026-12-31). Step 1 is built and needs no ASR; nothing else is. Steps 2 to 4 need
[UCSLabs/asr](https://github.com/UCSLabs/asr) to publish its code, which it has not done yet.

Veil wipes its raw keys when they are dropped, but does not stop the system writing them to swap
or into a crash dump while they are in use. Before step 1 it also kept more copies than it needed:

- `KeyStore` (`crates/veil-app/src/keystore.rs`) held the device key in a plain array for as long
  as the app ran.
- Five places rebuilt a second `Identity` from the raw secret, because `Identity` could not be
  cloned: `veil-app/src/engine/session.rs`, `veil-call/src/node.rs`, `presence.rs` and
  `host/handle.rs`, and `veil-group/src/group.rs`.
- On Linux and macOS, `crates/veil-app/src/keyseal.rs` cached the key that seals `device.key` and
  never wiped it. A copy was also left behind if the keychain refused to store a new key.
- `veil-node` runs unattended with its key in memory and sets no process protection.

ASR (Application Security Runtime, MIT) is UCS Labs' shared library for this. Its `asr-memory`
crate has `SecretBuf`, a buffer that is locked in RAM and wiped on drop, and process hardening that
reads each setting back. Its README says that nobody independent has reviewed it, and asks people
not to rely on it yet.

## Decision

Veil takes `asr-memory` for its long-lived secrets and `asr-inspect` for its release builds. It
takes no other part of ASR, and changes no protocol or saved file.

1. **Fewer copies first. This needs no ASR.** `Identity` keeps its key behind an `Arc` and becomes
   `Clone`, so the five places share one key. Each key store owns its copy of the sealing key
   and wipes it when it closes, and `keyseal.rs` wipes every other copy it makes on every path.
   The keychain libraries keep copies of their own, which Veil cannot reach.
2. **Check release binaries with `asr-inspect`.** `release.yml` builds it from a pinned commit and
   checks each program before it is signed or packaged. A failed check stops the release. It is a
   build tool and is never linked into Veil, so it does not wait for the review.
   - Linux: `pie`, `nx`, `wx-segments-absent`, `full-relro`.
   - Windows: `pie`, `nx`, `high-entropy-aslr`, `wx-segments-absent`.
   - macOS: `pie`, `nx`, `wx-segments-absent`, on each architecture before `lipo` joins them,
     because the tool does not read universal binaries.
   - Android: not checked until we know what the tool reports for a shared library.
3. **Hold secrets in `SecretBuf`.** Only `veil-security` names `asr-memory`; other crates use its
   types. This covers the device and node keys, the sealing key, epoch secrets and short-invite
   secrets.
   - `Identity` keeps its 32-byte seed in a `SecretBuf` and builds the signing key for each
     signature.
   - Locking is best effort. A device with a low lock limit must still be able to call. Veil logs
     that locking failed, never what was in the buffer.
   - Buffers have a fixed total limit, so allocating one can fail. `Identity`'s constructors
     return an error instead of panicking.
4. **Harden the process, differently for each program.**

| Program | What it asks ASR for |
|---|---|
| `veil-node`, release builds | No core dumps, no debugger, no new privileges. Set in `main` before the Tokio runtime starts, because the last one applies to each thread. |
| `veil-app` on Linux and macOS | `limit_core_files_only`, and nothing else. |
| `veil-app` on Windows and Android | Nothing. A Rust program cannot get core-dump suppression from ASR on Windows, and Android has not been tested. |
| Engine crates, and any app that embeds them | Never. Hardening changes the whole process, which belongs to the host app ([ADR 0006](0006-shared-engine-provider-contract.md)). |

A protection that does not take is logged, and the program still starts.

### Why the desktop app is not fully hardened

On Linux, ASR's full core-dump suppression also makes the process non-dumpable. The desktop portal
then refuses it. Tested on 31 December 2026 with xdg-desktop-portal 1.22.2 on KDE: a test program
could create a screen cast session normally, and after clearing `PR_SET_DUMPABLE` got "Portal
operation not allowed: Unable to open /proc/…/root". That would break Wayland screen sharing
([ADR 0005](0005-wayland-share-kwin-on-kde-portal-elsewhere.md)) and the LUT file picker.

"No new privileges" is left out as well, because programs that Veil starts, such as the browser,
would inherit it.

## When it may ship

- **Step 1** can ship now.
- **Step 2** can go ahead once ASR's code is published.
- **Steps 3 and 4** are not merged until ASR has had an independent review and its README no longer
  tells people not to rely on it. Veil releases from `main`, so merging is shipping.

## Considered options

- **Leave it as it is.** Rejected: `zeroize` cannot keep a key out of swap.
- **Lock memory in Veil itself**, with `region` or `mlock`. Rejected: locks work on whole pages and
  do not nest, so it needs shared bookkeeping that ASR already has. Veil would own a second copy of
  security code.
- **Take steps 3 and 4 now, behind a Cargo feature.** Rejected: two ways to hold every key, with the
  one that ships being the one tested less.
- **Take `asr-crypto` for calls.** Rejected: it has no elliptic curves by design. Veil's protocol
  uses X25519, Ed25519 and ChaCha20-Poly1305. Its ML-KEM-1024 is not the X25519 and ML-KEM-768
  hybrid that PQ-01 plans for QUIC.
- **Replace the OS key stores with an ASR vault.** Rejected: a vault opens with a passphrase or a
  recovery secret. DPAPI, the Android Keystore and the keychain open for the signed-in person
  without one.
- **Start through ASR's signed policy.** Rejected: people who run their own node would need a
  policy signed by someone else.
- **`asr-memory` and `asr-inspect` only** (chosen).

## Consequences

- **This narrows exposure; it does not end it.** `ring`, `openmls` and `ed25519-dalek` keep their own
  copies of keys, which ASR cannot lock. Locking does not cover hibernation, which writes all of
  memory to disk. An administrator, or code running inside Veil, can still read keys.
- The Linux app's limit does not stop a dump that the system pipes to a program such as
  `systemd-coredump`.
- Signing costs more. On one Linux desktop, a 1,200-byte message took 21 µs instead of 12 µs. Share
  sound signs every packet, so measure it on a phone before merging step 3.
- `deny.toml` allows no git sources today. It gains one exception, for `UCSLabs/asr`, pinned by
  commit. Cargo ignores a dependency's own lock file, so Veil must choose its versions with care: a
  trial build picked a newer `region` than ASR tests with.
- The trial added three crates to Veil's lock file: `asr-core`, `asr-memory` and `region`, all MIT.
  `veil-node` passed `cargo check` with them on Linux. Nothing else has been built.
- ASR is not tested on macOS or Android. Veil's CI must build and test step 3 on both before it is
  merged.
- When steps 3 and 4 ship, `TRANSPARENCY.md` and `ASSURANCE.md` say what is locked on each system,
  and what is not.

## Done when

- Veil's own code holds one device key per run, and tests show that closing a key store wipes
  its sealing key. Copies inside the keychain libraries stay out of reach.
- A release build with a planted bad binary fails.
- `is_locked` is true for the device key on Linux, Windows and macOS in CI, and Veil still makes a
  call when locking is refused.
- On Linux, `veil-node` reports all three protections, and screen sharing still works on KDE and
  GNOME under Wayland.

## Left for later

Each of these needs its own decision:

- **Identity backup** (ID-01) could use Argon2id and AES-256-GCM-SIV from `asr-crypto`.
- **Release signatures** could gain ML-DSA-87 beside Ed25519, the later step that PQ-01 records.
- **Message history** (MSG-01) could use ASR's encrypted storage.

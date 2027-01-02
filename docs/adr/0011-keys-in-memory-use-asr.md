# Keys in memory are held by ASR, locked where the system allows it

Status: proposed (2027-01-01)

Veil kept its long-lived keys in ordinary memory. It wiped most of them, but the system could
write them to swap, and each part of a call had its own copy of the device key. The media
ciphers wiped their keys only because another crate (`hpke`) happened to turn that feature on.

Keys that are kept now live in `veil_security::memory::KeyBuf`, a 32-byte buffer from
`asr-memory` (`ucslabs-asr-memory` on crates.io), part of [ASR](https://github.com/UCSLabs/asr), UCS Labs' Application Security
Runtime. ASR locks the buffer's page in RAM and wipes it on drop. This covers:

- the device key, in memory once and shared by every part of a call that signs with it;
- each epoch's media secret and every sender's frame key;
- the key from the macOS keychain or Linux keyring that seals Veil's files.

Veil now asks for wiping itself, in the cipher and in the SHA-256 used to derive keys.

## Choices

- **Best-effort locking.** Android and some Linux set-ups give a process little locked memory.
  Refusing to start a call there would cost people more than it protects. If the app
  cannot lock its device key, `veil.log` says so. Nothing reports the other keys, or any key in
  `veil-node`.
- **Heap buffers, not guard pages or `memfd_secret`.** Those are Linux only, compile unsafe
  code, take three pages of the locked-memory limit for each key, and fail rather than fall back.
- **No count limit in ASR.** `frame.rs` already bounds keys. One shared limit would let a member
  who makes up senders use up the buffers other keys need.
- **Only `asr-memory`.** ASR's vault and ciphers are not used. Its ciphers are post-quantum and
  AES only, and would change Veil's protocol (PQ-01 decides that).

## Consequences

- The key that seals Veil's files is cached in a static, which Rust never drops. It stays in
  memory until the process ends, and ASR does not wipe it then.
- ASR is young and has had no independent review, so Veil asks for one exact version (0.5.0).
  Read the changes before raising it. ASR is tested with Rust 1.100.1 only; Veil's CI uses 1.98.1.
- Not covered: the MLS state in `openmls`, the TLS key inside `ring`, invite secrets (the link
  itself is on screen and in the clipboard), and the short-lived copies a cipher or signer makes.
- It does not stop an administrator, a debugger, code inside Veil, a core dump or a hibernation
  image from reading a live key.

//! Where secret keys live in memory: [`KeyBuf`], a 32-byte buffer from ASR, UCS Labs'
//! Application Security Runtime (`asr-memory`, ADR 0011).
//!
//! Invariants:
//! - A buffer is locked in RAM where the system allows it, so it is not written to swap, and is
//!   wiped on drop. It cannot be cloned or printed by accident: share one with an `Arc`.
//! - Locking is best effort. Phones and some Linux set-ups allow a process little or no locked
//!   memory, and a call must still work there. [`KeyBuf::is_locked`] says what happened.
//! - Running out of memory aborts, as it does for any Rust allocation. Nothing here panics.
//!
//! Not covered: the cipher and signer copy a key to the stack for each use, and wipe it
//! after. Key state inside `openmls`, `rustls` and `ring` is theirs. Nothing here stops code in
//! this process, an administrator or a hibernation image from reading a live key.

use std::alloc::{Layout, handle_alloc_error};
use std::sync::LazyLock;

use asr_memory::{BufferKind, LockRequirement, MemoryConfig, SecretBuf, SensitiveMemory};
use zeroize::Zeroizing;

pub const KEY_LEN: usize = 32;

/// No count limit here: `frame` already bounds keys by sender index and epoch, and one shared
/// limit would let a member who makes up senders use up the buffers everyone else's keys need.
static MEMORY: LazyLock<SensitiveMemory> = LazyLock::new(|| {
    SensitiveMemory::new(MemoryConfig {
        max_sensitive_bytes: usize::MAX,
        max_buffers: usize::MAX,
        lock: LockRequirement::BestEffort,
        buffers: BufferKind::Heap,
    })
});

/// A 32-byte secret key in ASR memory.
#[derive(Debug)]
pub struct KeyBuf(SecretBuf);

impl KeyBuf {
    /// A buffer of zeros, to write a key straight into.
    pub fn zeroed() -> Self {
        match MEMORY.alloc(KEY_LEN) {
            Ok(buf) => Self(buf),
            // With best-effort locking and no limits, only a failed allocation is left.
            Err(_) => handle_alloc_error(Layout::new::<[u8; KEY_LEN]>()),
        }
    }

    /// Copies `key` in. Wiping the original is the caller's job.
    pub fn copy_of(key: &[u8; KEY_LEN]) -> Self {
        let mut buf = Self::zeroed();
        buf.expose_mut().copy_from_slice(key);
        buf
    }

    /// The key, always [`KEY_LEN`] bytes. Keep the borrow short.
    pub fn expose(&self) -> &[u8] {
        self.0.expose()
    }

    pub fn expose_mut(&mut self) -> &mut [u8] {
        self.0.expose_mut()
    }

    /// A copy outside ASR memory, wiped on drop, for an API that needs an array.
    pub fn to_array(&self) -> Zeroizing<[u8; KEY_LEN]> {
        let mut key = Zeroizing::new([0u8; KEY_LEN]);
        key.copy_from_slice(self.expose());
        key
    }

    /// Whether the key is locked in RAM, and so kept out of swap.
    pub fn is_locked(&self) -> bool {
        self.0.is_locked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_kept_whole_and_not_printed() {
        let key = KeyBuf::copy_of(&[0xC7; KEY_LEN]);
        assert_eq!(key.expose(), [0xC7; KEY_LEN]);
        assert_eq!(*key.to_array(), [0xC7; KEY_LEN]);
        let text = format!("{key:?}");
        assert!(!text.contains("199") && !text.to_lowercase().contains("c7"), "{text}");
    }

    /// Asks the kernel, rather than ASR, whether the page holding a key is locked.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_locked_key_is_locked_by_the_kernel() {
        let key = KeyBuf::copy_of(&[1; KEY_LEN]);
        if !key.is_locked() {
            eprintln!("skipped: this system allows no locked memory");
            return;
        }
        let address = key.expose().as_ptr().addr();
        let smaps = match std::fs::read_to_string("/proc/self/smaps") {
            Ok(smaps) => smaps,
            Err(e) => {
                eprintln!("skipped: /proc/self/smaps cannot be read ({e})");
                return;
            }
        };
        let mut inside = false;
        let mut flags = None;
        for line in smaps.lines() {
            let range = line.split(' ').next().and_then(|r| r.split_once('-'));
            if let Some((Ok(start), Ok(end))) =
                range.map(|(a, b)| (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)))
            {
                inside = (start..end).contains(&address);
            } else if inside && let Some(found) = line.strip_prefix("VmFlags:") {
                flags = Some(found);
            }
        }
        assert!(
            flags.is_some_and(|f| f.split_whitespace().any(|flag| flag == "lo")),
            "{flags:?}"
        );
    }
}

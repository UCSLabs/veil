//! Sealing the device key and verified list, so a copied file gives nothing.
//!
//! Purpose: one [`Sealer`] for every platform, owned by the key store it seals for. Windows uses DPAPI and
//! Android the Keystore, both through `veil_media`. macOS and Linux have no per-user file
//! sealing, so a random 32-byte wrapping key is kept in the OS keychain (Keychain on macOS,
//! the Secret Service on Linux, which GNOME Keyring and KWallet provide) and each file is
//! sealed with ChaCha20-Poly1305 under it.
//!
//! Invariants:
//! - [`Unseal::Unavailable`] means the keychain could not be asked: no Secret Service, a
//!   refused unlock, a damaged entry. The file may still open later, so the caller must
//!   leave it in place. Only [`Unseal::WrongKey`] lets the caller move a file aside.
//! - A wrapping key is made only while sealing, and only when the keychain says it has
//!   none. An existing one is never replaced, so earlier files keep opening.
//! - The file's label is bound as associated data, so the key file and the verified list
//!   cannot be swapped for each other.
//! - A [`Sealer`] keeps the wrapping key in memory, so saving the verified list does not ask
//!   the keychain (or the person, through an unlock prompt) again. Its copy is wiped when it is
//!   dropped, and no other sealer is affected. The keychain libraries make copies of their own,
//!   which Veil cannot reach.

/// Why a sealed file did not open.
#[derive(Debug, PartialEq, Eq)]
pub enum Unseal {
    /// The file does not open for this user: another user's, another computer's, or damaged.
    WrongKey,
    /// The keychain could not be asked. The file may open on a later run.
    #[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
    Unavailable(String),
}

/// Whether this build can seal files at all.
pub const CAN_SEAL: bool = cfg!(any(
    windows,
    target_os = "android",
    target_os = "linux",
    target_os = "macos"
));

/// What the person sees when a file does not open.
pub const WRONG_KEY: &str = if cfg!(windows) {
    "does not open for this Windows user"
} else if cfg!(target_os = "macos") {
    "does not open with the key in this Mac's keychain"
} else if cfg!(target_os = "linux") {
    "does not open with the key in this user's keyring"
} else {
    "does not open on this device"
};

/// Seals and opens files for one key store. On macOS and Linux it holds the wrapping key once
/// the keychain has given it, and dropping the sealer wipes it.
#[derive(Default)]
pub struct Sealer {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub(crate) key: os::WrappingKey,
}

#[cfg(windows)]
impl Sealer {
    pub fn seal(&mut self, bytes: &[u8], label: &[u8]) -> Result<Vec<u8>, String> {
        veil_media::protect(bytes, label).map_err(|e| e.to_string())
    }

    pub fn unseal(&mut self, sealed: &[u8], label: &[u8]) -> Result<Vec<u8>, Unseal> {
        veil_media::unprotect(sealed, label).map_err(|_| Unseal::WrongKey)
    }
}

#[cfg(target_os = "android")]
impl Sealer {
    pub fn seal(&mut self, bytes: &[u8], label: &[u8]) -> Result<Vec<u8>, String> {
        veil_media::ffi::android::protect(bytes, label, true).map_err(|e| e.to_string())
    }

    pub fn unseal(&mut self, sealed: &[u8], label: &[u8]) -> Result<Vec<u8>, Unseal> {
        veil_media::ffi::android::protect(sealed, label, false).map_err(|_| Unseal::WrongKey)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl Sealer {
    pub fn seal(&mut self, bytes: &[u8], label: &[u8]) -> Result<Vec<u8>, String> {
        let key = self
            .key
            .get(true)?
            .ok_or_else(|| String::from("the keychain did not keep the new key"))?;
        wrap(key, label, bytes)
    }

    pub fn unseal(&mut self, sealed: &[u8], label: &[u8]) -> Result<Vec<u8>, Unseal> {
        match self.key.get(false) {
            Ok(Some(key)) => open(key, label, sealed).ok_or(Unseal::WrongKey),
            // A file sealed under a key this keychain no longer has never opens again.
            Ok(None) => Err(Unseal::WrongKey),
            Err(e) => Err(Unseal::Unavailable(e)),
        }
    }
}

// Never called: `CAN_SEAL` is false, so no key folder is given (keystore::key_dir).
#[cfg(not(any(windows, target_os = "android", target_os = "linux", target_os = "macos")))]
impl Sealer {
    pub fn seal(&mut self, _: &[u8], _: &[u8]) -> Result<Vec<u8>, String> {
        Err(String::from("saving keys is not built for this system"))
    }

    pub fn unseal(&mut self, _: &[u8], _: &[u8]) -> Result<Vec<u8>, Unseal> {
        Err(Unseal::WrongKey)
    }
}

/// The keychain entry that holds the wrapping key.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) mod os {
    use std::sync::Arc;

    use keyring_core::{CredentialStore, Entry, Error};
    use zeroize::Zeroizing;

    const SERVICE: &str = "Veil";
    const ACCOUNT: &str = "file-sealing-key-v1";

    /// The wrapping key, wiped when it is dropped. On the heap, so moving it leaves no copy behind.
    type Key = Arc<Zeroizing<[u8; 32]>>;

    /// The wrapping key of one sealer, asked for on first use.
    pub(crate) struct WrappingKey {
        entry: Box<dyn Fn() -> Result<Entry, Error> + Send>,
        /// What the keychain said: its key, or why it could not be used. A failure is kept as
        /// long as the sealer, so a refused unlock is asked once, not once per file. "No key"
        /// is not kept, because a later save may still make one.
        said: Option<Result<Key, String>>,
    }

    impl Default for WrappingKey {
        fn default() -> Self {
            Self {
                entry: Box::new(entry),
                said: None,
            }
        }
    }

    impl WrappingKey {
        /// The wrapping key, or `None` when the keychain has none. With `create`, a missing
        /// key is made and stored first. Any other keychain failure is an error, never a new
        /// key.
        pub(super) fn get(&mut self, create: bool) -> Result<Option<&[u8; 32]>, String> {
            if self.said.is_none() {
                self.said = (self.entry)()
                    .map_err(|e| unavailable(&e))
                    .and_then(|entry| ask(&entry, create))
                    .transpose();
            }
            match &self.said {
                Some(Ok(key)) => Ok(Some(key)),
                Some(Err(why)) => Err(why.clone()),
                None => Ok(None),
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn entry() -> Result<Entry, Error> {
        let store: Arc<CredentialStore> = zbus_secret_service_keyring_store::Store::new()?;
        let label = std::collections::HashMap::from([("label", "Veil: protects your device key")]);
        Entry::new_in_store_with_modifiers(&store, SERVICE, ACCOUNT, &label)
    }

    #[cfg(target_os = "macos")]
    fn entry() -> Result<Entry, Error> {
        let store: Arc<CredentialStore> = apple_native_keyring_store::keychain::Store::new()?;
        Entry::new_in_store(&store, SERVICE, ACCOUNT)
    }

    fn ask(entry: &Entry, create: bool) -> Result<Option<Key>, String> {
        match read(entry) {
            Err(Error::NoEntry) if create => {}
            Err(Error::NoEntry) => return Ok(None),
            other => return other.map(Some).map_err(|e| unavailable(&e)),
        }
        // Wiped on drop, so also when the keychain refuses it.
        let mut key = Zeroizing::new([0u8; 32]);
        getrandom::fill(key.as_mut()).map_err(|e| e.to_string())?;
        entry
            .set_secret(key.as_ref())
            .map_err(|e| unavailable(&e))?;
        drop(key);
        // Read back rather than trust our own copy: another Veil starting at the same moment
        // may have stored its key last, and both must seal with the one the keychain keeps.
        read(entry).map(Some).map_err(|e| unavailable(&e))
    }

    fn read(entry: &Entry) -> Result<Key, Error> {
        let bytes = Zeroizing::new(entry.get_secret()?);
        // Filled in place: moving a filled key into the `Arc` would leave a copy on the stack.
        let mut key: Key = Arc::new(Zeroizing::new([0u8; 32]));
        if bytes.len() != key.len() {
            return Err(Error::Invalid(
                String::from("secret"),
                String::from("the keychain entry for Veil has the wrong length"),
            ));
        }
        // Nothing else holds this `Arc` yet, so `make_mut` does not clone.
        Arc::make_mut(&mut key).copy_from_slice(&bytes);
        Ok(key)
    }

    fn unavailable(e: &Error) -> String {
        let store = if cfg!(target_os = "macos") {
            "the macOS keychain"
        } else {
            "the keyring (Secret Service)"
        };
        format!("{store} could not be used: {e}")
    }

    /// A keychain that lives as long as the test, for this module and the key store's tests.
    #[cfg(test)]
    #[allow(clippy::unwrap_used)]
    pub(crate) mod fake {
        use std::sync::Weak;
        use std::sync::atomic::{AtomicUsize, Ordering};

        use keyring_core::mock;

        use super::*;
        use crate::keyseal::Sealer;

        pub(crate) struct Keychain {
            store: Arc<CredentialStore>,
            asked: Arc<AtomicUsize>,
        }

        impl Keychain {
            pub(crate) fn new() -> Self {
                Self {
                    store: mock::Store::new().unwrap(),
                    asked: Arc::default(),
                }
            }

            pub(crate) fn entry(&self) -> Entry {
                Entry::new_in_store(&self.store, SERVICE, ACCOUNT).unwrap()
            }

            /// How often a sealer went to the keychain.
            pub(crate) fn asked(&self) -> usize {
                self.asked.load(Ordering::Relaxed)
            }

            pub(crate) fn sealer(&self) -> Sealer {
                let (store, asked) = (Arc::clone(&self.store), Arc::clone(&self.asked));
                Sealer {
                    key: WrappingKey {
                        entry: Box::new(move || {
                            asked.fetch_add(1, Ordering::Relaxed);
                            Entry::new_in_store(&store, SERVICE, ACCOUNT)
                        }),
                        said: None,
                    },
                }
            }
        }

        impl Sealer {
            /// Upgrades for as long as this sealer's wrapping key is in memory.
            pub(crate) fn watch_key(&self) -> Weak<Zeroizing<[u8; 32]>> {
                Arc::downgrade(self.key.said.as_ref().unwrap().as_ref().unwrap())
            }
        }
    }

    #[cfg(test)]
    #[allow(clippy::unwrap_used)]
    mod tests {
        use super::fake::Keychain;
        use super::*;
        use crate::keyseal::{Sealer, Unseal};

        #[test]
        fn dropping_a_sealer_drops_its_key_and_no_other() {
            let keychain = Keychain::new();
            let (mut a, mut b) = (keychain.sealer(), keychain.sealer());
            let sealed = a.seal(b"secret", b"device").unwrap();
            assert_eq!(b.unseal(&sealed, b"device").unwrap(), b"secret");
            assert_eq!(keychain.asked(), 2, "each asks once");

            let (of_a, of_b) = (a.watch_key(), b.watch_key());
            drop(a);
            assert!(of_a.upgrade().is_none(), "dropped, and so wiped");
            assert!(of_b.upgrade().is_some());
            assert_eq!(b.unseal(&sealed, b"device").unwrap(), b"secret");
            assert_eq!(keychain.asked(), 2, "still has its key");
        }

        #[test]
        fn a_failure_is_asked_about_once() {
            let keychain = Keychain::new();
            keychain.entry().set_secret(b"short").unwrap();
            let mut sealer: Sealer = keychain.sealer();
            let why = sealer.seal(b"secret", b"device").unwrap_err();
            assert_eq!(sealer.unseal(b"any", b"device"), Err(Unseal::Unavailable(why)));
            assert_eq!(keychain.asked(), 1);
        }

        #[test]
        fn a_missing_key_is_made_only_when_sealing_and_never_replaced() {
            let entry = Keychain::new().entry();
            assert!(ask(&entry, false).unwrap().is_none());
            let made = ask(&entry, true).unwrap().unwrap();
            assert_ne!(**made, [0; 32]);
            assert_eq!(ask(&entry, true).unwrap().unwrap(), made);
        }

        #[test]
        fn a_missing_key_is_not_remembered_as_missing() {
            let keychain = Keychain::new();
            let mut sealer = keychain.sealer();
            assert_eq!(sealer.unseal(b"any", b"device"), Err(Unseal::WrongKey));
            assert!(sealer.seal(b"secret", b"device").is_ok());
        }

        #[test]
        fn an_entry_of_the_wrong_length_is_an_error_not_a_new_key() {
            let entry = Keychain::new().entry();
            entry.set_secret(b"short").unwrap();
            assert!(ask(&entry, true).is_err());
            assert_eq!(entry.get_secret().unwrap(), b"short");
        }
    }
}

/// Sealed file layout: version, nonce, then ciphertext with its tag.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
const VERSION: u8 = 1;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
const NONCE_LEN: usize = 12;

/// Seals `bytes` under `key`, binding `label`.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn wrap(key: &[u8; 32], label: &[u8], bytes: &[u8]) -> Result<Vec<u8>, String> {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};

    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
    let sealed = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| String::from("bad sealing key"))?
        .encrypt(
            &Nonce::from(nonce),
            Payload {
                msg: bytes,
                aad: label,
            },
        )
        .map_err(|_| String::from("sealing failed"))?;
    let mut out = Vec::with_capacity(1 + NONCE_LEN + sealed.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens a file sealed by [`wrap`], or `None` if it does not open under `key` and `label`.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn open(key: &[u8; 32], label: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};

    let (&version, rest) = sealed.split_first()?;
    if version != VERSION {
        return None;
    }
    let (nonce, body) = rest.split_first_chunk::<NONCE_LEN>()?;
    ChaCha20Poly1305::new_from_slice(key)
        .ok()?
        .decrypt(
            &Nonce::from(*nonce),
            Payload {
                msg: body,
                aad: label,
            },
        )
        .ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7; 32];

    #[test]
    fn a_sealed_file_opens_with_its_key_and_label() {
        let sealed = wrap(&KEY, b"device", b"secret bytes").unwrap();
        assert_eq!(open(&KEY, b"device", &sealed).unwrap(), b"secret bytes");
        assert!(
            !sealed.windows(12).any(|w| w == b"secret bytes"),
            "not stored in the clear"
        );
    }

    #[test]
    fn it_does_not_open_with_another_key_label_or_change() {
        let sealed = wrap(&KEY, b"device", b"secret").unwrap();
        assert_eq!(open(&[8; 32], b"device", &sealed), None, "another key");
        assert_eq!(open(&KEY, b"verified", &sealed), None, "files cannot be swapped");
        for i in 0..sealed.len() {
            let mut bad = sealed.clone();
            bad[i] ^= 1;
            assert_eq!(open(&KEY, b"device", &bad), None, "byte {i} changed");
        }
    }

    #[test]
    fn short_or_foreign_files_do_not_open() {
        for bad in [&b""[..], &[VERSION][..], &[VERSION; 20][..], b"copied from elsewhere"] {
            assert_eq!(open(&KEY, b"device", bad), None);
        }
    }

    #[test]
    fn each_seal_uses_a_fresh_nonce() {
        assert_ne!(wrap(&KEY, b"d", b"x").unwrap(), wrap(&KEY, b"d", b"x").unwrap());
    }
}

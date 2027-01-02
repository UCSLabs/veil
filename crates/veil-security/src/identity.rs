//! Device identity: one Ed25519 key pair per device.
//!
//! The secret key never leaves the device. Other people see only [`PublicId`] and compare
//! safety numbers (see [`crate::safety`]) to confirm it.

use std::fmt;
use std::sync::Arc;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use getrandom::SysRng;
use rand_core::{CryptoRng, UnwrapErr};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::SecurityError;
use crate::memory::KeyBuf;

/// A device's signing key. Clones share one [`KeyBuf`], so the key is in memory once however
/// many parts of a call hold it, and is wiped when the last of them is dropped.
#[derive(Clone)]
pub struct Identity {
    secret: Arc<KeyBuf>,
    public: PublicId,
}

impl Identity {
    /// Generates a new identity from the operating system's random source.
    /// Panics only if the operating system has no randomness to give.
    pub fn generate() -> Self {
        Self::generate_with(&mut UnwrapErr(SysRng))
    }

    /// Generates a new identity from the given random source.
    /// The secret is 32 bytes straight from `rng`, as `SigningKey::generate` does.
    pub fn generate_with<R: CryptoRng + ?Sized>(rng: &mut R) -> Self {
        let mut secret = KeyBuf::zeroed();
        rng.fill_bytes(secret.expose_mut());
        Self::from_key(secret)
    }

    /// Restores an identity from its 32-byte secret.
    pub fn from_secret(secret: &[u8; 32]) -> Self {
        Self::from_key(KeyBuf::copy_of(secret))
    }

    fn from_key(secret: KeyBuf) -> Self {
        let public = PublicId(signing_key(&secret).verifying_key().to_bytes());
        Self {
            secret: Arc::new(secret),
            public,
        }
    }

    /// The 32-byte secret, in a buffer wiped on drop. For the transport layer, which must hand
    /// the key to TLS. Never log or store it.
    pub fn secret_bytes(&self) -> Zeroizing<[u8; 32]> {
        self.secret.to_array()
    }

    /// Whether the key is locked in RAM, and so kept out of swap.
    pub fn is_locked(&self) -> bool {
        self.secret.is_locked()
    }

    pub fn public(&self) -> PublicId {
        self.public
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        signing_key(&self.secret).sign(message).to_bytes()
    }
}

/// The signer for one use; ed25519-dalek wipes it on drop.
fn signing_key(secret: &KeyBuf) -> SigningKey {
    SigningKey::from_bytes(&secret.to_array())
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity")
            .field("public", &self.public())
            .finish_non_exhaustive()
    }
}

/// A device's public key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct PublicId(pub [u8; 32]);

impl PublicId {
    /// Verifies a signature with strict rules (rejects weak keys and malleable signatures).
    pub fn verify(&self, message: &[u8], signature: &[u8; 64]) -> Result<(), SecurityError> {
        let key = VerifyingKey::from_bytes(&self.0).map_err(|_| SecurityError::BadKey)?;
        key.verify_strict(message, &Signature::from_bytes(signature))
            .map_err(|_| SecurityError::BadSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_round_trip() {
        let id = Identity::generate();
        let sig = id.sign(b"hello");
        assert_eq!(id.public().verify(b"hello", &sig), Ok(()));
    }

    #[test]
    fn wrong_message_fails() {
        let id = Identity::generate();
        let sig = id.sign(b"hello");
        assert_eq!(
            id.public().verify(b"hellO", &sig),
            Err(SecurityError::BadSignature)
        );
    }

    #[test]
    fn other_key_fails() {
        let a = Identity::generate();
        let b = Identity::generate();
        let sig = a.sign(b"hello");
        assert_eq!(
            b.public().verify(b"hello", &sig),
            Err(SecurityError::BadSignature)
        );
    }

    #[test]
    fn restore_from_secret_keeps_public_key() {
        let secret = [7u8; 32];
        assert_eq!(
            Identity::from_secret(&secret).public(),
            Identity::from_secret(&secret).public()
        );
    }

    #[test]
    fn a_clone_shares_the_key_and_outlives_the_original() {
        let first = Identity::generate();
        let second = first.clone();
        assert!(Arc::ptr_eq(&first.secret, &second.secret), "one copy in memory");
        let public = first.public();
        drop(first);
        assert_eq!(public.verify(b"hello", &second.sign(b"hello")), Ok(()));
    }

    #[test]
    fn debug_does_not_print_secret() {
        let id = Identity::from_secret(&[9u8; 32]);
        let text = format!("{id:?}");
        assert!(!text.contains("9, 9, 9"));
    }
}

use ed25519_dalek::{Signature as DalekSignature, Signer, SigningKey, VerifyingKey};

use crate::error::{Error, Result};

/// An Ed25519 public key trusted by the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey(VerifyingKey);

/// An Ed25519 secret key used to sign packages.
///
/// The key is zeroed on drop by the underlying implementation; it is never
/// printed or serialised by this crate.
pub struct SecretKey(SigningKey);

/// A detached Ed25519 signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature(DalekSignature);

impl SecretKey {
    /// Builds a signing key from 32 bytes of key material.
    ///
    /// Callers are responsible for sourcing these bytes from a CSPRNG or a
    /// sealed store; this constructor exists so tests are deterministic.
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        SecretKey(SigningKey::from_bytes(bytes))
    }

    pub fn public_key(&self) -> PublicKey {
        PublicKey(self.0.verifying_key())
    }

    pub fn sign(&self, message: &[u8]) -> Signature {
        Signature(self.0.sign(message))
    }
}

impl PublicKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self> {
        VerifyingKey::from_bytes(bytes)
            .map(PublicKey)
            .map_err(|_| Error::InvalidKey)
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    pub fn verify(&self, message: &[u8], signature: &Signature) -> Result<()> {
        self.0
            .verify_strict(message, &signature.0)
            .map_err(|_| Error::BadSignature)
    }
}

impl Signature {
    pub fn to_bytes(&self) -> [u8; 64] {
        self.0.to_bytes()
    }

    pub fn from_bytes(bytes: &[u8; 64]) -> Self {
        Signature(DalekSignature::from_bytes(bytes))
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        DalekSignature::from_slice(bytes)
            .map(Signature)
            .map_err(|_| Error::InvalidSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> SecretKey {
        SecretKey::from_bytes(&[42u8; 32])
    }

    #[test]
    fn sign_and_verify_round_trip() {
        let sk = key();
        let pk = sk.public_key();
        let sig = sk.sign(b"os.rigel.files");
        assert!(pk.verify(b"os.rigel.files", &sig).is_ok());
    }

    #[test]
    fn rejects_tampered_message() {
        let sk = key();
        let pk = sk.public_key();
        let sig = sk.sign(b"os.rigel.files");
        assert!(matches!(
            pk.verify(b"os.rigel.evil", &sig),
            Err(Error::BadSignature)
        ));
    }

    #[test]
    fn rejects_wrong_key() {
        let sig = key().sign(b"payload");
        let other = SecretKey::from_bytes(&[7u8; 32]).public_key();
        assert!(other.verify(b"payload", &sig).is_err());
    }

    #[test]
    fn signature_survives_encoding() {
        let sk = key();
        let sig = sk.sign(b"payload");
        let bytes = sig.to_bytes();
        let decoded = Signature::from_bytes(&bytes);
        assert_eq!(sig, decoded);
        assert!(sk.public_key().verify(b"payload", &decoded).is_ok());
    }

    #[test]
    fn rejects_short_signature_slice() {
        assert!(matches!(
            Signature::from_slice(&[0u8; 10]),
            Err(Error::InvalidSignature)
        ));
    }

    #[test]
    fn public_key_encoding_round_trip() {
        let pk = key().public_key();
        assert_eq!(PublicKey::from_bytes(&pk.to_bytes()).unwrap(), pk);
    }
}

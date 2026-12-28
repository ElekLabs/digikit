//! The bytes of a .syx with their SHA-256, hashed once: every `status` poll reports the digest.

use std::ops::Deref;

use crate::firmware;

/// The bytes of a .syx with their SHA-256. Immutable, so the digest always belongs to the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct HashedImage {
    bytes: Vec<u8>,
    sha256: String,
}

impl HashedImage {
    pub fn new(bytes: Vec<u8>) -> Self {
        let sha256 = firmware::sha256_hex(&bytes);
        Self { bytes, sha256 }
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

impl Deref for HashedImage {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

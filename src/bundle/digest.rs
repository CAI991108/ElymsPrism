//! Canonical SHA-256 digests from CONTRACT.md §5.
//!
//! The serialized form is byte-for-byte specified:
//!
//! ```text
//! {name} {sha256hex}\n   for each name in byte order
//! ```
//!
//! The same helper serves unit and bundle digests; only the pair values differ.

use sha2::{Digest, Sha256};

/// SHA-256 of `bytes`, lowercase hexadecimal.
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// SHA-256 of the canonical `"name value\n"` sequence, with pairs sorted by
/// the UTF-8 bytes of `name`.
pub(super) fn pairs_digest(mut pairs: Vec<(String, String)>) -> String {
    pairs.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));

    let mut hasher = Sha256::new();
    for (name, value) in &pairs {
        hasher.update(name.as_bytes());
        hasher.update(b" ");
        hasher.update(value.as_bytes());
        hasher.update(b"\n");
    }
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

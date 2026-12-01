//! The 32-bit name hash of a service, a pool or an export.

/// The 32-bit name hash of a service or an export (FNV-1a), the identity in `NEEDS` and `EXPORTS`.
pub const fn name_hash(s: &str) -> u32 {
    name_hash_bytes(s.as_bytes())
}

/// [`name_hash`] of the bytes of a name.
pub const fn name_hash_bytes(s: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut i = 0;
    while i < s.len() {
        h ^= s[i] as u32;
        h = h.wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}

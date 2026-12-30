//! The rules of an id and of a text, and the hash two ids must not share.

use crate::Rule;
use dkrt_sdk::declaration as layout;

pub(super) fn id(id: &[u8]) -> Result<(), Rule> {
    let fits = !id.is_empty() && id.len() < layout::DECLARED_ID_BYTES as usize;
    let plain = id
        .iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-' || *c == b'_');
    (fits && plain).then_some(()).ok_or(Rule::BadId)
}

/// A label of a field of `bytes` bytes with its NUL.
pub(super) fn text(text: &[u8], bytes: u32) -> Result<(), Rule> {
    let fits = !text.is_empty() && text.len() < bytes as usize;
    let printable = text.iter().all(|c| (0x20..=0x7e).contains(c));
    (fits && printable).then_some(()).ok_or(Rule::BadText)
}

/// The same id, or two ids with one FNV-1a hash: the runtime names an entry by the hash.
pub(super) fn same(a: &[u8], b: &[u8]) -> bool {
    let hash = |id: &[u8]| {
        id.iter().fold(0x811c_9dc5u32, |h, &c| {
            (h ^ u32::from(c)).wrapping_mul(0x0100_0193)
        })
    };
    a == b || hash(a) == hash(b)
}

//! The rule for the `local_count_item` records of one module: a body of one key word, not 0, and no key twice. The free [`validate`] is what `patchkit-tools records --problems` calls and what the
//! `Records` part of the owner runs.
use dkrt_abi::service::Problem;
use dkrt_sdk::records::{KIND_LOCAL_COUNT_ITEM, LEN_LOCAL_COUNT_ITEM};
use dkrt_sdk::{E_FORMAT, E_TYPE_USED};

/// Bytes of a record's body: the key as one big-endian word (the record is [`LEN_LOCAL_COUNT_ITEM`] bytes with its 8-byte header).
pub const BODY_LEN: usize = LEN_LOCAL_COUNT_ITEM as usize - 8;

/// The `what` of each problem.
pub mod what {
    pub const SIZE: &str = "the body is not 4 bytes";
    pub const KEY: &str = "key 0";
    pub const KEY_TWICE: &str = "same key as an earlier item";
}

/// The key of a record body: `None` when the body has not [`BODY_LEN`] bytes.
pub fn key_of(body: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(body.try_into().ok()?))
}

/// The rule for the items of one module; a kind other than `local_count_item` is accepted.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    if kind != KIND_LOCAL_COUNT_ITEM {
        return;
    }
    for (i, body) in bodies.iter().enumerate() {
        let Some(key) = key_of(body) else {
            report(Problem::record(kind, i, E_FORMAT, what::SIZE));
            continue;
        };
        if key == 0 {
            report(Problem::record(kind, i, E_FORMAT, what::KEY));
        } else if let Some(of) = bodies[..i].iter().position(|b| key_of(b) == Some(key)) {
            report(Problem::clash(kind, i, of, E_TYPE_USED, what::KEY_TWICE));
        }
    }
}

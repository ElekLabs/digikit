//! The rule for the `__NAME___item` records of one module: a body of one key word, not 0, and no key twice. The free [`validate`] is what `patchkit-tools records --problems` calls and what
//! the `Records` part of the owner runs, so the load and `module:check` cannot differ on these rules.
use dkrt_abi::service::Problem;
use dkrt_sdk::records::KIND___UPPER___ITEM;
use dkrt_sdk::{E_FORMAT, E_TYPE_USED};

/// The `what` of each problem.
pub mod what {
    pub const SIZE: &str = "the body is not 4 bytes";
    pub const KEY: &str = "key 0";
    pub const KEY_TWICE: &str = "same key as an earlier item";
}

/// The key of a record body: `None` when the body is not one word.
pub fn key_of(body: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(body.try_into().ok()?))
}

/// The rule for the items of one module; a kind other than `__NAME___item` is accepted.
pub fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
    if kind != KIND___UPPER___ITEM {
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

#[cfg(test)]
mod tests;

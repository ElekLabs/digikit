//! The checked view of a header table: [`PackageHeader`] reads the table of a `.dks` or `.dkm` that the packer wrote. Each item kind has its readers in its own file (`needs.rs`,
//! `uses.rs`, `keys.rs`, ...); this file frames the table and checks it.

use crate::{
    firmware::bind_entry_ok,
    identity::item_ok as item_ok_identity,
    keys::groups_ok,
    labels::label_ok,
    needs::flags_ok,
    resources::resource_ok,
    shortcuts_table::shortcut_item_ok,
    table::{item_bytes, tag, valid_tag, ENTRY_HEAD, HEAD, MAGIC, VERSION},
    HeaderError, Resource, TailRecipe, TAIL_BYTES,
};

pub(crate) fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A checked view of a header table. Every entry was checked on `parse`: its tag is known and in order, its payload is inside the table and
/// has the size its count gives, a key group is inside its entry.
#[derive(Clone, Copy, Debug)]
pub struct PackageHeader<'a> {
    bytes: &'a [u8],
}

impl<'a> PackageHeader<'a> {
    /// The payload of the entry `t` of a checked table: (items, payload bytes); `None` when the table has no such entry.
    pub(crate) fn entry(&self, t: u16) -> Option<(usize, &'a [u8])> {
        let bytes = self.bytes;
        let n = u16_at(bytes, 6) as usize;
        let mut at = HEAD;
        for _ in 0..n {
            let tg = u16_at(bytes, at);
            let count = u16_at(bytes, at + 2) as usize;
            let len = u32_at(bytes, at + 4) as usize;
            if tg == t {
                return Some((count, &bytes[at + ENTRY_HEAD..at + ENTRY_HEAD + len]));
            }
            at += ENTRY_HEAD + len;
        }
        None
    }

    /// The items of the entry `t` as the table holds them: (item count, payload bytes); `None` when the table has no such entry. The bytes are the format's, read by whoever
    /// owns the tag (`item_bytes` gives the size of a fixed item): the runtime's `CoreApi::header_items` copies them and parses nothing.
    pub fn items(&self, t: u16) -> Option<(usize, &'a [u8])> {
        self.entry(t)
    }

    /// The bytes of the whole table.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// `bytes` is exactly the table (`H_KEYS_SIZE` bytes from `H_KEYS_OFF`). Size 0, another magic or a version other than `VERSION` is
    /// `Format`: the file is from an older or a newer packer. An unknown or repeated tag is `Tag`; a field a version 4 item may not have is `Count`.
    pub fn parse(bytes: &'a [u8]) -> Result<PackageHeader<'a>, HeaderError> {
        if bytes.len() < HEAD
            || !bytes.len().is_multiple_of(4)
            || u32_at(bytes, 0) != MAGIC
            || u16_at(bytes, 4) != VERSION
        {
            return Err(HeaderError::Format);
        }
        let n = u16_at(bytes, 6) as usize;
        let mut at = HEAD;
        let mut last = 0u16;
        for _ in 0..n {
            if bytes.len() - at < ENTRY_HEAD {
                return Err(HeaderError::Size);
            }
            let tg = u16_at(bytes, at);
            let count = u16_at(bytes, at + 2) as usize;
            let len = u32_at(bytes, at + 4) as usize;
            if !valid_tag(tg, count) || tg <= last {
                return Err(HeaderError::Tag);
            }
            last = tg;
            if !len.is_multiple_of(4) || len > bytes.len() - at - ENTRY_HEAD {
                return Err(HeaderError::Size);
            }
            let body = &bytes[at + ENTRY_HEAD..at + ENTRY_HEAD + len];
            match item_bytes(tg) {
                Some(w) => {
                    if count.checked_mul(w) != Some(len) {
                        return Err(HeaderError::Size);
                    }
                    let mut g = 0;
                    while g < len {
                        if !item_ok(tg, body, g) {
                            return Err(HeaderError::Count);
                        }
                        g += w;
                    }
                }
                None if tg == tag::BIND => bind_entry_ok(body, count)?,
                None => groups_ok(body, count)?,
            }
            at += ENTRY_HEAD + len;
        }
        if at != bytes.len() {
            return Err(HeaderError::Size);
        }
        Ok(PackageHeader { bytes })
    }

    /// How many entries the table has.
    pub fn n_entries(&self) -> usize {
        u16_at(self.bytes, 6) as usize
    }

    /// The version of the table (always `VERSION`: `parse` refuses every other).
    pub fn version(&self) -> u16 {
        u16_at(self.bytes, 4)
    }

    // The readers below are plain index loops, not iterator chains: the runtime and the boot planner call them, and each distinct iterator type is code of
    // its own on the ColdFire. The iterator forms for host tools follow them.

    /// Items of entry `t` (key groups for `KEYS`); 0 when the table has none.
    pub fn count(&self, t: u16) -> usize {
        match self.entry(t) {
            Some((n, _)) => n,
            None => 0,
        }
    }

    /// Item `i` of the fixed-size entry `t` as `(first, second, third)` words (0 for a missing third word; of a longer item, the first three);
    /// `None` outside the entry.
    pub fn words(&self, t: u16, i: usize) -> Option<(u32, u32, u32)> {
        let w = item_bytes(t)?;
        let (n, body) = self.entry(t)?;
        if i >= n {
            return None;
        }
        let at = w * i;
        Some((
            u32_at(body, at),
            u32_at(body, at + 4),
            if w >= 12 { u32_at(body, at + 8) } else { 0 },
        ))
    }
}

/// Whether item `g` (a byte offset in `body`) of the fixed-size entry `tg` holds values the format defines: a payload item's reserved half word is 0, a need has no flag beyond
/// the two defined, a resource has the values the format defines, a label is printable ASCII.
fn item_ok(tg: u16, body: &[u8], g: usize) -> bool {
    if tg == tag::PAYLOADS {
        u16_at(body, g + 6) == 0
    } else if tg == tag::NEEDS {
        flags_ok(u32_at(body, g + 8))
    } else if tg == tag::RESOURCES {
        resource_ok(&Resource {
            limit_src: body[g + 8],
            aggregate: body[g + 9],
            scale_src: body[g + 10],
            limit_kind: body[g + 11],
            ..Resource::default()
        })
    } else if tg == tag::TAILS {
        TailRecipe::read(&body[g + 4..g + TAIL_BYTES]).is_some()
    } else if tg == tag::ACTIONS || tg == tag::KEY_BINDINGS {
        shortcut_item_ok(tg, body, g)
    } else if tg == tag::IDENTITY {
        item_ok_identity(body, g)
    } else if tg == tag::LABELS {
        label_ok(&[body[g + 4], body[g + 5], body[g + 6], body[g + 7]])
    } else {
        true
    }
}

#[cfg(test)]
mod tests;

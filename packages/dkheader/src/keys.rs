//! The `KEYS` entry: the identities a module provides for a record kind of a service (machine keys, effect ids, shape ids), one owner per (service, kind, key).

use crate::{
    package_header::{u32_at, PackageHeader},
    table::tag,
    HeaderError,
};

/// Bytes of the head of a `KEYS` group (service hash, local kind, count).
pub const GROUP_HEAD: usize = 12;

/// One group of `KEYS`: the keys the module provides for the local record kind `kind` of `service` (`name_hash`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group<'a> {
    pub service: u32,
    pub kind: u32,
    pub keys: &'a [u32],
}
impl<'a> Group<'a> {
    /// The group of `keys` for the local record kind `kind` of `service` (`name_hash`).
    pub fn of_kind(service: u32, kind: u32, keys: &'a [u32]) -> Group<'a> {
        Group {
            service,
            kind,
            keys,
        }
    }
}

/// A key of a service's record kind: the identity that one module owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyId {
    pub service: u32,
    pub kind: u32,
    pub key: u32,
}

/// Whether the `count` key groups of the entry `body` (each service, kind, n, keys) fill it exactly. A group has as many keys as fit the entry: the rows of the device
/// bound how many a module may use, not the format.
pub(crate) fn groups_ok(body: &[u8], count: usize) -> Result<(), HeaderError> {
    let len = body.len();
    let mut g = 0;
    for _ in 0..count {
        if len - g < GROUP_HEAD {
            return Err(HeaderError::Size);
        }
        let nk = u32_at(body, g + 8) as usize;
        // the keys' bytes against what is left of the entry (no multiplication that a 32-bit `n` could overflow)
        if nk > (len - g - GROUP_HEAD) / 4 {
            return Err(HeaderError::Size);
        }
        g += GROUP_HEAD + 4 * nk;
    }
    if g != len {
        return Err(HeaderError::Size);
    }
    Ok(())
}

/// Key group `g` of the `KEYS` payload `body` of `count` groups (the items `PackageHeader::items(tag::KEYS)` gives, or a copy of them): its service, local kind and keys.
/// `body` is a checked payload (`groups_ok`).
pub fn group_in(body: &[u8], count: usize, g: usize) -> Option<GroupRef<'_>> {
    if g >= count {
        return None;
    }
    let mut at = 0usize;
    let mut k = 0;
    while k < g {
        at += GROUP_HEAD + 4 * u32_at(body, at + 8) as usize;
        k += 1;
    }
    let nk = u32_at(body, at + 8) as usize;
    Some(GroupRef {
        service: u32_at(body, at),
        kind: u32_at(body, at + 4),
        keys: KeyList {
            bytes: &body[at + GROUP_HEAD..at + GROUP_HEAD + 4 * nk],
        },
    })
}

impl<'a> PackageHeader<'a> {
    /// Key group `g`: its service, local kind and keys.
    pub fn group_ref(&self, g: usize) -> Option<GroupRef<'a>> {
        let (n, body) = self.entry(tag::KEYS)?;
        group_in(body, n, g)
    }

    /// Whether the module provides `key` for the local kind `kind` of `service`.
    pub fn provides_key(&self, service: u32, kind: u32, key: u32) -> bool {
        let mut g = 0;
        while let Some(r) = self.group_ref(g) {
            if r.service == service && r.kind == kind {
                let mut j = 0;
                while j < r.keys.len() {
                    if r.keys.get(j) == key {
                        return true;
                    }
                    j += 1;
                }
            }
            g += 1;
        }
        false
    }

    /// The first key that this table and `other` both provide, in the order of this table; `None` when they share none. Plain index loops (the
    /// runtime's planner calls it).
    pub fn first_shared(&self, other: &PackageHeader) -> Option<KeyId> {
        let mut g = 0;
        while let Some(r) = self.group_ref(g) {
            let mut j = 0;
            while j < r.keys.len() {
                if other.provides_key(r.service, r.kind, r.keys.get(j)) {
                    return Some(KeyId {
                        service: r.service,
                        kind: r.kind,
                        key: r.keys.get(j),
                    });
                }
                j += 1;
            }
            g += 1;
        }
        None
    }

    /// The first key that this table provides and `new` does not, in the order of this table; `None` when `new` keeps every key. A reload
    /// refuses a new file that lacks a key of the old one: kits and projects name the numbers of those keys. Plain index loops.
    pub fn first_missing(&self, new: &PackageHeader) -> Option<KeyId> {
        let mut g = 0;
        while let Some(r) = self.group_ref(g) {
            let mut j = 0;
            while j < r.keys.len() {
                if !new.provides_key(r.service, r.kind, r.keys.get(j)) {
                    return Some(KeyId {
                        service: r.service,
                        kind: r.kind,
                        key: r.keys.get(j),
                    });
                }
                j += 1;
            }
            g += 1;
        }
        None
    }

    /// The first key that this table provides twice, in a group or across two groups of one (service, kind); `None` when every key is unique per (service, kind).
    pub fn first_repeat_key(&self) -> Option<KeyId> {
        let mut g = 0;
        while let Some(r) = self.group_ref(g) {
            let mut j = 0;
            while j < r.keys.len() {
                let key = r.keys.get(j);
                let id = KeyId {
                    service: r.service,
                    kind: r.kind,
                    key,
                };
                // an earlier position of the same (service, kind): the same group before `j`, or any earlier group
                let mut k = 0;
                while k < j {
                    if r.keys.get(k) == key {
                        return Some(id);
                    }
                    k += 1;
                }
                let mut h = 0;
                while h < g {
                    if let Some(o) = self.group_ref(h) {
                        if o.service == r.service && o.kind == r.kind {
                            let mut m = 0;
                            while m < o.keys.len() {
                                if o.keys.get(m) == key {
                                    return Some(id);
                                }
                                m += 1;
                            }
                        }
                    }
                    h += 1;
                }
                j += 1;
            }
            g += 1;
        }
        None
    }

    /// The keys the module provides for the local kind `kind` of `service`.
    pub fn keys_of_service(&self, service: u32, kind: u32) -> impl Iterator<Item = u32> + 'a {
        let me = *self;
        (0..self.count(tag::KEYS))
            .filter_map(move |g| me.group_ref(g))
            .filter(move |r| r.service == service && r.kind == kind)
            .flat_map(|r| r.keys.iter())
    }

    pub fn n_machines(&self) -> usize {
        self.machine_keys().count()
    }

    pub fn n_fx(&self) -> usize {
        self.fx_keys().count()
    }

    /// The machine keys: the keys of the machine kind of the service that owns it.
    pub fn machine_keys(&self) -> impl Iterator<Item = u32> + 'a {
        self.keys_of_service(crate::SERVICE_MACHINE, crate::KIND_MACHINE)
    }

    /// The effect ids: the keys of the effect kind of the service that owns it.
    pub fn fx_keys(&self) -> impl Iterator<Item = u32> + 'a {
        self.keys_of_service(crate::SERVICE_EFFECT, crate::KIND_EFFECT)
    }
}

/// One group of `KEYS` as read from a checked table.
#[derive(Clone, Copy, Debug)]
pub struct GroupRef<'a> {
    pub service: u32,
    pub kind: u32,
    pub keys: KeyList<'a>,
}

/// The keys of one group, as the bytes of the table.
#[derive(Clone, Copy, Debug)]
pub struct KeyList<'a> {
    bytes: &'a [u8],
}

impl<'a> KeyList<'a> {
    pub fn len(&self) -> usize {
        self.bytes.len() / 4
    }
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
    pub fn get(&self, i: usize) -> u32 {
        u32_at(self.bytes, 4 * i)
    }
    pub fn iter(&self) -> impl Iterator<Item = u32> + 'a {
        let me = *self;
        (0..me.len()).map(move |i| me.get(i))
    }
}

#[cfg(test)]
mod tests;

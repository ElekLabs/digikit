//! The `RESOURCES` entry: the pools a service module adds, each with its limit, how claims combine, its scale and the pool it draws from.

use crate::{table::tag, PackageHeader};

/// `limit_src` of a `RESOURCES` item: what its limit value means.
pub mod limit_src {
    /// The value is the limit.
    pub const NUMBER: u8 = 0;
    /// The value is `name_hash` of a profile key (`devices/*.toml [limits]`: `fx_slots`, `dsp_voices`, ...); the runtime resolves it from a generated table.
    pub const PROFILE: u8 = 1;
    /// The service reports the limit from `Provider::declare`; the value is 0.
    pub const INIT: u8 = 2;
    /// The value is `name_hash` of a platform table name; the limit is the table's capacity in the flashed image.
    pub const TABLE: u8 = 3;
}
/// `aggregate` of a `RESOURCES` item: how the claims of several modules combine.
pub mod aggregate {
    pub const SUM: u8 = 0;
    /// The largest claim, times the item's scale (the DSP cost of one voice times the voices).
    pub const MAX: u8 = 1;
}
/// `scale_src` of a `RESOURCES` item: what its scale value means.
pub mod scale_src {
    pub const NUMBER: u8 = 0;
    /// `name_hash` of a profile key.
    pub const PROFILE: u8 = 1;
    /// No scale (the value is 0).
    pub const NONE: u8 = 2;
}
/// `limit_kind` of a `RESOURCES` item: why the limit is what it is (docs/plans/extensibility.md 6.3).
pub mod limit_kind {
    /// A number saved in projects, kits or records.
    pub const FORMAT: u8 = 0;
    /// DSP voices and time.
    pub const PHYSICAL: u8 = 1;
    /// Device memory: a table we reserve, an arena, a service's array.
    pub const BUDGET: u8 = 2;
    /// A firmware slot count that a shared table or a service hook replaces.
    pub const SLOTS: u8 = 3;
    /// A table size of the runtime itself that memory reaches first (the module records, the selection paths): reported so a host shows it, never the reason a module is refused
    /// while the arena has room. A file's `RESOURCES` item cannot declare it.
    pub const INTERNAL: u8 = 4;
}

/// Bytes of one `RESOURCES` item.
pub const RESOURCE_BYTES: usize = 24;

/// One `RESOURCES` item: a pool of the file's service.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resource {
    pub name: u32,
    /// By `limit_src`: the number, the hash of a profile key, 0 (`init`), or the hash of a table name.
    pub limit: u32,
    pub limit_src: u8,
    pub aggregate: u8,
    pub scale_src: u8,
    pub limit_kind: u8,
    /// By `scale_src`: the number, the hash of a profile key, or 0.
    pub scale: u32,
    /// The pool this one draws from (owner hash, name hash), or 0 and 0.
    pub draws_owner: u32,
    pub draws_name: u32,
}

/// Whether the fields of a `RESOURCES` item are values the format defines.
pub(crate) fn resource_ok(r: &Resource) -> bool {
    r.limit_src <= limit_src::TABLE
        && r.aggregate <= aggregate::MAX
        && r.scale_src <= scale_src::NONE
        && r.limit_kind <= limit_kind::SLOTS
}

impl<'a> PackageHeader<'a> {
    /// `RESOURCES` item `i`; `None` outside the entry. (Plain index reads: the runtime calls it.)
    pub fn resource(&self, i: usize) -> Option<Resource> {
        let (n, b) = self.entry(tag::RESOURCES)?;
        if i >= n {
            return None;
        }
        let c: &[u8; RESOURCE_BYTES] = b
            .get(RESOURCE_BYTES * i..RESOURCE_BYTES * (i + 1))?
            .try_into()
            .ok()?;
        Some(Resource {
            name: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
            limit: u32::from_be_bytes([c[4], c[5], c[6], c[7]]),
            limit_src: c[8],
            aggregate: c[9],
            scale_src: c[10],
            limit_kind: c[11],
            scale: u32::from_be_bytes([c[12], c[13], c[14], c[15]]),
            draws_owner: u32::from_be_bytes([c[16], c[17], c[18], c[19]]),
            draws_name: u32::from_be_bytes([c[20], c[21], c[22], c[23]]),
        })
    }

    /// The pools the service adds, in table order.
    pub fn resources(&self) -> impl Iterator<Item = Resource> + 'a {
        let me = *self;
        (0..self.count(tag::RESOURCES)).filter_map(move |i| me.resource(i))
    }
}

#[cfg(test)]
mod tests;

//! The `NEEDS` entry: the services and platform capabilities a module needs, with the version and whether the need is hard.

use crate::{table::tag, PackageHeader};

/// Flags of a `NEEDS` item: bit 0 hard, bit 1 a platform capability.
pub const NEED_HARD: u32 = 1;
pub const NEED_PLATFORM: u32 = 2;

/// One `NEEDS` item: the service (`name_hash`) or, for a platform need, the platform module id; the version it needs at least; hard (the module cannot load without it) or optional.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Need {
    pub service: u32,
    pub min_version: u32,
    pub hard: bool,
}

/// Whether the flags word of a `NEEDS` item has no bit beyond the two the format defines.
pub(crate) fn flags_ok(flags: u32) -> bool {
    flags & !(NEED_HARD | NEED_PLATFORM) == 0
}

impl<'a> PackageHeader<'a> {
    fn need_items(&self, platform: bool) -> impl Iterator<Item = Need> + 'a {
        let me = *self;
        (0..self.count(tag::NEEDS)).filter_map(move |i| {
            me.words(tag::NEEDS, i)
                .filter(|w| (w.2 & NEED_PLATFORM != 0) == platform)
                .map(|w| Need {
                    service: w.0,
                    min_version: w.1,
                    hard: w.2 & NEED_HARD != 0,
                })
        })
    }

    /// The service needs (`NEEDS` items with [`NEED_PLATFORM`] clear).
    pub fn needs(&self) -> impl Iterator<Item = Need> + 'a {
        self.need_items(false)
    }

    /// The platform capability needs (`NEEDS` items with [`NEED_PLATFORM`] set): `service` is the name hash of the platform module id.
    pub fn platform_needs(&self) -> impl Iterator<Item = Need> + 'a {
        self.need_items(true)
    }
}

#[cfg(test)]
mod tests;

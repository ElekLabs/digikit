//! The sort keys and their order.

use crate::ModuleEntry;
use core::cmp::Ordering;

/// How the visible list is ordered; every key ends in the name, and ties keep the input order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    /// Category, then name.
    Kind,
    /// Loaded first, then name.
    Loaded,
}

fn by_name(a: &ModuleEntry, b: &ModuleEntry) -> Ordering {
    fn upper(s: &str) -> impl Iterator<Item = u8> + '_ {
        s.bytes().map(|c| c.to_ascii_uppercase())
    }
    upper(a.name).cmp(upper(b.name))
}

impl SortKey {
    pub(crate) fn compare(self, a: &ModuleEntry, b: &ModuleEntry) -> Ordering {
        match self {
            SortKey::Name => by_name(a, b),
            SortKey::Kind => a
                .category
                .index()
                .cmp(&b.category.index())
                .then_with(|| by_name(a, b)),
            SortKey::Loaded => b.loaded.cmp(&a.loaded).then_with(|| by_name(a, b)),
        }
    }
}

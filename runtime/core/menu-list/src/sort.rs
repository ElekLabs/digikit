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
    by_name_text(a.name, b.name)
}

/// The order of two names, the case of letters aside.
pub(crate) fn by_name_text(a: &str, b: &str) -> Ordering {
    fn upper(s: &str) -> impl Iterator<Item = u8> + '_ {
        s.bytes().map(|c| c.to_ascii_uppercase())
    }
    upper(a).cmp(upper(b))
}

impl SortKey {
    /// Every key, in the order the panel lists them.
    pub const ALL: [SortKey; 3] = [SortKey::Name, SortKey::Kind, SortKey::Loaded];

    /// The word the panel and its SORT row show.
    pub fn word(self) -> &'static str {
        if self == SortKey::Kind {
            "KIND"
        } else if self == SortKey::Loaded {
            "LOADED"
        } else {
            "NAME"
        }
    }

    pub(crate) fn compare(self, a: &ModuleEntry, b: &ModuleEntry) -> Ordering {
        match self {
            SortKey::Name => by_name(a, b),
            SortKey::Kind => a
                .category
                .rank()
                .cmp(&b.category.rank())
                .then_with(|| by_name(a, b)),
            SortKey::Loaded => b.loaded.cmp(&a.loaded).then_with(|| by_name(a, b)),
        }
    }
}

//! The ranges each machine's voice reads its words in, kept from the commit for the install of its voice on the peer CPU: the voice host clamps by word with the ranges of its install
//! request, and the install happens after the commit that knew them.
use crate::registry::MAX_MACH;

/// One machine's ranges, by its machine key.
#[derive(Clone, Copy)]
struct Entry {
    key: u32,
    ranges: [(i32, i32); 8],
}

/// The ranges of the machines of the loaded modules, by machine key (a later commit of the same key replaces its entry; `MAX_MACH` machines at most).
pub struct VoiceRanges {
    entries: [Option<Entry>; MAX_MACH],
}

impl VoiceRanges {
    pub const fn new() -> Self {
        VoiceRanges {
            entries: [None; MAX_MACH],
        }
    }

    /// Keeps `ranges` for machine `key`; a full table drops the oldest entry.
    pub fn set(&mut self, key: u32, ranges: [(i32, i32); 8]) {
        let at = self
            .entries
            .iter()
            .position(|e| e.is_some_and(|e| e.key == key))
            .or_else(|| self.entries.iter().position(|e| e.is_none()))
            .unwrap_or(0);
        self.entries[at] = Some(Entry { key, ranges });
    }

    /// The ranges of machine `key`, if a commit declared it.
    pub fn ranges(&self, key: u32) -> Option<[(i32, i32); 8]> {
        self.entries
            .iter()
            .flatten()
            .find(|e| e.key == key)
            .map(|e| e.ranges)
    }
}

impl Default for VoiceRanges {
    fn default() -> Self {
        VoiceRanges::new()
    }
}

#[cfg(test)]
mod tests;

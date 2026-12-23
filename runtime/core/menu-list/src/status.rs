//! The status words of a module: what the tall block shows at its top left and the INFO page shows on its STATUS row. One table, one decision ([`ModuleEntry::status`]).

use crate::{ModuleEntry, Pending};

/// What the user must see first about a module, in this order of priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    TooBig,
    WillLoad,
    WillUnload,
    Loaded,
}

/// The words, in the order of the variants, each ended by a NUL so that C reads the same text without a copy ([`Status::word`] leaves the NUL off).
const WORDS: [&str; 4] = ["TOO BIG\0", "WILL LOAD\0", "WILL UNLOAD\0", "LOADED\0"];

impl Status {
    /// The word as a Rust string.
    pub fn word(self) -> &'static str {
        let w = WORDS[self as usize];
        &w[..w.len() - 1]
    }

    /// The word as a NUL ended C string.
    pub fn c_word(self) -> *const u8 {
        WORDS[self as usize].as_ptr()
    }
}

impl ModuleEntry<'_> {
    /// The status of the module, or none for one that is not loaded and has nothing pending (as an unticked row has no mark).
    pub fn status(&self) -> Option<Status> {
        if self.too_big {
            Some(Status::TooBig)
        } else if self.pending == Pending::Load {
            Some(Status::WillLoad)
        } else if self.pending == Pending::Unload {
            Some(Status::WillUnload)
        } else if self.loaded {
            Some(Status::Loaded)
        } else {
            None
        }
    }

    /// Whether the module's check is on: loaded and not unticked, or ticked for a load.
    pub fn ticked(&self) -> bool {
        self.pending == Pending::Load || (self.loaded && self.pending != Pending::Unload)
    }
}

#[cfg(test)]
mod tests;

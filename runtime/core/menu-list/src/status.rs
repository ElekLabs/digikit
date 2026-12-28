//! The status words of a module: what the tall block shows at its top left and the INFO page shows on its STATUS row. One table, one decision ([`ModuleEntry::status`]).

use crate::{Busy, Mismatch, ModuleEntry, Pending};

/// What the user must see first about a module, in this order of priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Waiting,
    Loading,
    Unloading,
    /// A package that could not be released is held until the device restarts: said before what the selection says of it.
    RestartNeeded,
    /// This runtime or device does not load the file: said before what the selection and the fit say of it.
    NotCompatible,
    NotLoaded,
    UnloadsAtRestart,
    TooBig,
    WillLoad,
    WillUnload,
    Loaded,
}

/// The words, in the order of the variants, each ended by a NUL so that C reads the same text without a copy ([`Status::word`] leaves the NUL off).
const WORDS: [&str; 11] = [
    "WAITING\0",
    "LOADING\0",
    "UNLOADING\0",
    "RESTART NEEDED\0",
    "NOT COMPATIBLE\0",
    "NOT LOADED\0",
    "UNLOADS AT RESTART\0",
    "TOO BIG\0",
    "WILL LOAD\0",
    "WILL UNLOAD\0",
    "LOADED\0",
];

impl Status {
    /// Every status, in the order of the variants (the stories draw each).
    pub const ALL: [Status; 11] = [
        Status::Waiting,
        Status::Loading,
        Status::Unloading,
        Status::RestartNeeded,
        Status::NotCompatible,
        Status::NotLoaded,
        Status::UnloadsAtRestart,
        Status::TooBig,
        Status::WillLoad,
        Status::WillUnload,
        Status::Loaded,
    ];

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
        // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
        if self.busy == Some(Busy::Waiting) {
            Some(Status::Waiting)
        } else if self.busy == Some(Busy::Loading) {
            Some(Status::Loading)
        } else if self.busy == Some(Busy::Unloading) {
            Some(Status::Unloading)
        } else if self.restart {
            Some(Status::RestartNeeded)
        } else if self.incompatible {
            Some(Status::NotCompatible)
        } else if self.mismatch == Mismatch::NotLoaded {
            Some(Status::NotLoaded)
        } else if self.mismatch == Mismatch::UnloadsAtRestart {
            Some(Status::UnloadsAtRestart)
        } else if self.too_big {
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

    /// Whether the module is ticked, so YES or the panel's action unticks it: ticked for a load, loaded and not unticked, or saved and not loaded.
    pub fn ticked(&self) -> bool {
        self.pending == Pending::Load
            || self.mismatch == Mismatch::NotLoaded
            || (self.loaded
                && self.pending != Pending::Unload
                && self.mismatch != Mismatch::UnloadsAtRestart)
    }
}

#[cfg(test)]
mod tests;

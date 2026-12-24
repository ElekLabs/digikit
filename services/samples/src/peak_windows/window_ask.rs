//! `WindowAsk`: what a call of `dk_sample_pool_peaks_window` asks for, apart from where the answer goes: an entry and the frames to fold into columns.

use crate::pool::entry::Entry;

/// The frames `[first, first + frames)` of `entry`, folded into `columns` columns.
#[derive(Clone, Copy)]
pub struct WindowAsk {
    entry: Entry,
    first: u32,
    frames: u32,
    columns: u32,
}

impl WindowAsk {
    pub const fn new(entry: Entry, first: u32, frames: u32, columns: u32) -> Self {
        WindowAsk {
            entry,
            first,
            frames,
            columns,
        }
    }

    pub(crate) const fn entry(&self) -> Entry {
        self.entry
    }

    pub(crate) const fn first(&self) -> u32 {
        self.first
    }

    pub(crate) const fn frames(&self) -> u32 {
        self.frames
    }

    pub(crate) const fn columns(&self) -> u32 {
        self.columns
    }
}

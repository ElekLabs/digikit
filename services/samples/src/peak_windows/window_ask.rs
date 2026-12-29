//! `WindowAsk`: what a call of `dk_sample_pool_peaks_window` asks for, apart from where the answer goes: an entry and the frames to fold into columns.

use crate::pool::entry::Entry;
use dkrt_sdk::{E_CONTRACT, E_RANGE};

/// Most columns of one window.
pub const WINDOW_MAX: usize = 128;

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

    /// Bytes of the answer: one pair of 16-bit values a column. Only for a question that `check` took.
    pub(crate) const fn bytes(&self) -> usize {
        self.columns as usize * 4
    }

    /// What needs no entry: 1 to `WINDOW_MAX` columns of at least one frame.
    pub(crate) fn check(&self) -> Result<(), i32> {
        if self.columns < 1 || self.columns as usize > WINDOW_MAX || self.frames < 1 {
            return Err(E_CONTRACT);
        }
        Ok(())
    }

    /// Do the frames lie within an entry of `total` frames?
    pub(crate) fn within(&self, total: u32) -> Result<(), i32> {
        if self.first as u64 + self.frames as u64 > total as u64 {
            return Err(E_RANGE);
        }
        Ok(())
    }
}

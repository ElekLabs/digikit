//! `LoadedFiles`: what each entry's region were read from, for the peak windows. The UI task writes a record when a load ends; the worker
//! task reads it while it folds a window. A record read while it changes makes the window answer "changed", never a wrong read.
//!
//! It knows content only. Which handle of an entry is current is the catalogue's answer: a cached sample that is
//! selected again gets a new token and keeps its region, and so its record.
use super::catalogue::ENTRIES;
use core::cell::UnsafeCell;
use core::ptr::{read_volatile, write_volatile};

#[derive(Clone, Copy)]
pub struct Loaded {
    pub frames: u32,
    pub channels: u32,
    /// Bytes of the file and the store's hash of them: what the pages hold, wherever the file lies.
    pub size: u32,
    pub hash: u32,
}

/// All-zero bytes hold no record (`.bss`).
pub struct LoadedFiles {
    records: UnsafeCell<[Option<Loaded>; ENTRIES]>,
}

// Written by the UI task, read by the worker task; see the module doc.
unsafe impl Sync for LoadedFiles {}

impl Default for LoadedFiles {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadedFiles {
    pub const fn new() -> Self {
        LoadedFiles {
            records: UnsafeCell::new([None; ENTRIES]),
        }
    }

    pub fn record(&self, entry: usize, loaded: Loaded) {
        // SAFETY: an element of the array; one writer
        unsafe { write_volatile(self.at(entry), Some(loaded)) }
    }

    /// The record of `entry`, once a load into it has ended well.
    pub fn get(&self, entry: u32) -> Option<Loaded> {
        if entry as usize >= ENTRIES {
            return None;
        }
        // SAFETY: an element of the array
        unsafe { read_volatile(self.at(entry as usize)) }
    }

    fn at(&self, entry: usize) -> *mut Option<Loaded> {
        assert!(entry < ENTRIES);
        // SAFETY: in range
        unsafe { self.records.get().cast::<Option<Loaded>>().add(entry) }
    }
}

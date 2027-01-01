//! `LoadedFiles`: what each block's pages were read from, for the peak windows. The UI task writes a record when a load ends; the worker
//! task reads it while it folds a window. A record read while it changes makes the window answer "changed", never a wrong read.
//!
//! It knows content only. Which handle of a block is current is the allocator's answer (`Allocator::current`): a cached sample that is
//! selected again gets a new token and keeps its pages, and so its record.
use super::allocator::BLOCKS;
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
    records: UnsafeCell<[Option<Loaded>; BLOCKS]>,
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
            records: UnsafeCell::new([None; BLOCKS]),
        }
    }

    pub fn record(&self, block: usize, loaded: Loaded) {
        // SAFETY: an element of the array; one writer
        unsafe { write_volatile(self.at(block), Some(loaded)) }
    }

    /// The record of `block`, once a load into it has ended well.
    pub fn get(&self, block: u32) -> Option<Loaded> {
        if block as usize >= BLOCKS {
            return None;
        }
        // SAFETY: an element of the array
        unsafe { read_volatile(self.at(block as usize)) }
    }

    fn at(&self, block: usize) -> *mut Option<Loaded> {
        assert!(block < BLOCKS);
        // SAFETY: in range
        unsafe { self.records.get().cast::<Option<Loaded>>().add(block) }
    }
}

//! `LoadedFiles`: the file each ready block was loaded from, for the peak windows. The UI task writes a record when a load ends; the worker
//! task reads it while it folds a window. A record read while it changes makes the window answer "changed", never a wrong read.
use super::allocator::BLOCKS;
use core::cell::UnsafeCell;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::store_reader::FileRef;

#[derive(Clone, Copy)]
pub struct Loaded {
    pub token: u32,
    pub frames: u32,
    pub channels: u32,
    pub file: FileRef,
}

/// All-zero bytes hold no record (`.bss`; token 0 is never issued).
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

    /// The record of `block` while it is the load `token`.
    pub fn get(&self, block: u32, token: u32) -> Option<Loaded> {
        if block as usize >= BLOCKS {
            return None;
        }
        // SAFETY: an element of the array
        unsafe { read_volatile(self.at(block as usize)) }.filter(|l| l.token == token)
    }

    fn at(&self, block: usize) -> *mut Option<Loaded> {
        assert!(block < BLOCKS);
        // SAFETY: in range
        unsafe { self.records.get().cast::<Option<Loaded>>().add(block) }
    }
}

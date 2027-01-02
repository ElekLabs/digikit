//! `Overview`: the peaks of a whole loaded sample, at most `BINS` columns of equal width, folded while its bytes are read, never by a draw.
//! `EntryOverviews` keeps one for each entry of the catalogue.
use super::catalogue::ENTRIES;
use crate::extrema::Fold;
use core::cell::UnsafeCell;

pub const BINS: usize = 512;

/// All-zero bytes are the empty overview (`.bss`).
pub struct Overview {
    pairs: [[i16; 2]; BINS],
    frames: u32,
}

impl Default for Overview {
    fn default() -> Self {
        Self::new()
    }
}

impl Overview {
    pub const fn new() -> Self {
        Overview {
            pairs: [[0; 2]; BINS],
            frames: 0,
        }
    }

    /// Forget the last sample; the next one has `frames` frames.
    pub fn start(&mut self, frames: u32) {
        self.pairs = [[0; 2]; BINS];
        self.frames = frames;
    }

    /// Fold the big-endian PCM16 frames that start at frame `at`.
    pub fn feed(&mut self, at: u32, pcm: &[u8], channels: u32) {
        let width = self.frames.div_ceil(BINS as u32);
        if let Some(mut fold) = Fold::by_width(0, self.frames, width, at) {
            fold.feed(&mut self.pairs, pcm, channels as usize);
        }
    }

    /// The columns of a sample of `frames` frames.
    pub fn columns(&self, frames: u32) -> &[[i16; 2]] {
        let width = frames.div_ceil(BINS as u32);
        match width {
            0 => &[],
            _ => &self.pairs[..(frames.div_ceil(width) as usize).min(BINS)],
        }
    }
}

/// The overview of an entry is written by the worker task while the entry loads, and read by the UI task only once it is ready.
pub struct EntryOverviews {
    cells: UnsafeCell<[Overview; ENTRIES]>,
}

// see the type's doc
unsafe impl Sync for EntryOverviews {}

impl Default for EntryOverviews {
    fn default() -> Self {
        Self::new()
    }
}

impl EntryOverviews {
    pub const fn new() -> Self {
        EntryOverviews {
            cells: UnsafeCell::new([const { Overview::new() }; ENTRIES]),
        }
    }

    /// The overview of entry `i`, for the source that writes it.
    pub(crate) fn at(&self, i: usize) -> *mut Overview {
        assert!(i < ENTRIES);
        // SAFETY: in range
        unsafe { self.cells.get().cast::<Overview>().add(i) }
    }

    /// The overview of a ready entry.
    ///
    /// # Safety
    /// Entry `i` is ready: no fill writes its overview.
    pub(crate) unsafe fn ready(&self, i: usize) -> &Overview {
        &*self.at(i)
    }
}

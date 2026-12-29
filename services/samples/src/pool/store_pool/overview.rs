//! The bounded min/max overview of the frames of the one SampleStore entry on screen: one overview for all clients, named by (client, entry, token) like a peak window (`peak_windows/`: only
//! one page is on screen, so one request, one job and one result). `dk_sample_pool_peaks` for another entry finds the overview of a different one, notes the entry as the one asked for
//! and answers "not ready" (`E_CHANGED`); the same call starts the job that counts it from the card file (`peak_windows/`) and the view asks again. A load feeds the overview on the way
//! only when its entry is the one last asked for, or none was: loading other entries in the background never throws away the overview being shown. Both channels of a stereo frame count,
//! as on the SHARC backing; the extrema include zero.
//!
//! Memory: `BINS` pairs of 16 bit (2 kB), in the owner like the track core; all-zero bytes are the empty set (`init`).

use crate::extrema::widen;
use core::cell::Cell;
use core::mem::MaybeUninit;

pub(crate) const BINS: usize = 512;

pub(crate) struct Overview {
    /// The entry the bins describe.
    client: u32,
    index: u32,
    token: u32,
    frames: u32,
    width: u32,
    /// Every frame of the entry has been counted: only then does the overview answer.
    complete: bool,
    bins: [[i16; 2]; BINS],
}

impl Overview {
    pub(super) const fn new() -> Self {
        Self {
            client: 0,
            index: 0,
            token: 0,
            frames: 0,
            width: 1,
            complete: false,
            bins: [[0; 2]; BINS],
        }
    }

    /// Start counting the `frames` of entry `index` with `token`: the old overview is gone.
    pub(crate) fn begin(&mut self, client: u32, index: u32, token: u32, frames: u32) {
        self.client = client;
        self.index = index;
        self.token = token;
        self.frames = frames;
        self.width = frames.div_ceil(BINS as u32).max(1);
        self.complete = false;
        self.bins.fill([0; 2]);
    }

    /// The overview of entry `index` with `token` as a job counted it: `pairs` are its columns of `width` frames.
    pub(crate) fn fill(
        &mut self,
        client: u32,
        index: u32,
        token: u32,
        frames: u32,
        width: u32,
        pairs: &[[i16; 2]],
    ) {
        self.begin(client, index, token, frames);
        self.width = width;
        self.bins[..pairs.len()].copy_from_slice(pairs);
        self.complete = true;
    }

    /// All frames are counted.
    pub(crate) fn finish(&mut self) {
        self.complete = true;
    }

    /// `pcm` is the interleaved PCM16 of `channels` channels from frame `first`.
    pub(crate) fn feed(&mut self, first: u32, pcm: &[i16], channels: usize) {
        let mut col = first / self.width;
        let mut left = self.width - first % self.width;
        for frame in pcm.chunks_exact(channels) {
            let pair = &mut self.bins[col as usize];
            for &value in frame {
                widen(pair, value);
            }
            left -= 1;
            if left == 0 {
                col += 1;
                left = self.width;
            }
        }
    }

    /// Does the overview describe this load (complete or not)?
    fn is(&self, client: u32, index: u32, token: u32) -> bool {
        token != 0 && client == self.client && index == self.index && token == self.token
    }

    pub(crate) fn bins(&self, client: u32, index: u32, token: u32) -> Option<&[[i16; 2]]> {
        if !self.is(client, index, token) || !self.complete || self.frames == 0 {
            return None;
        }
        Some(&self.bins[..self.frames.div_ceil(self.width) as usize])
    }
}

/// The columns of an overview a job counted, for the client's overview.
pub(crate) struct Counted<'a> {
    pub(crate) client: usize,
    pub(crate) index: u32,
    pub(crate) token: u32,
    pub(crate) frames: u32,
    pub(crate) width: u32,
    pub(crate) pairs: &'a [[i16; 2]],
}

/// The overview of the entry on screen, and which entry that is.
pub(crate) struct Overviews {
    shown: Overview,
    /// The entry the last `dk_sample_pool_peaks` asked for: `(client, entry)` plus one in the entry byte (0: none asked yet).
    asked_client: Cell<u8>,
    asked_entry: Cell<u8>,
}

impl Overviews {
    /// The empty set, by value (host tests; the service uses `init`).
    pub(crate) const fn new() -> Self {
        Self {
            shown: Overview::new(),
            asked_client: Cell::new(0),
            asked_entry: Cell::new(0),
        }
    }

    /// Empty the set in place (`slot` is not written through the stack).
    pub(crate) fn init(slot: &mut MaybeUninit<Self>) {
        // SAFETY: all-zero bytes are the empty set: integers and cells of integers only, and an overview that is not complete answers nothing
        unsafe { slot.as_mut_ptr().write_bytes(0, 1) };
    }

    /// The overview of entry `index` of client `c` for `token`, if that is the one shown and complete. The entry becomes the one asked for.
    pub(crate) fn bins(&self, c: usize, index: usize, token: u32) -> Option<&[[i16; 2]]> {
        self.asked_client.set(c as u8);
        self.asked_entry.set(index as u8 + 1);
        self.shown.bins(c as u32, index as u32, token)
    }

    /// May a load of this entry feed the overview? Only the entry last asked for, or any while none was asked.
    fn feeds(&self, c: usize, index: u32) -> bool {
        self.asked_entry.get() == 0
            || (usize::from(self.asked_client.get()) == c
                && u32::from(self.asked_entry.get()) == index + 1)
    }

    /// The load of entry `index` of client `c` got its `token`: it is the overview when it may feed it.
    pub(crate) fn begin(&mut self, c: usize, index: u32, token: u32, frames: u32) {
        if self.feeds(c, index) {
            self.shown.begin(c as u32, index, token, frames);
        }
    }

    /// `pcm` of the load `(c, index, token)` from frame `first`; ignored unless that load is the one being fed.
    pub(crate) fn feed(
        &mut self,
        c: usize,
        index: u32,
        token: u32,
        first: u32,
        pcm: &[i16],
        channels: usize,
    ) {
        if self.shown.is(c as u32, index, token) {
            self.shown.feed(first, pcm, channels);
        }
    }

    /// The load `(c, index, token)` is published.
    pub(crate) fn finish(&mut self, c: usize, index: u32, token: u32) {
        if self.shown.is(c as u32, index, token) {
            self.shown.finish();
        }
    }

    /// An overview counted by a job for entry `index` of client `c`.
    pub(crate) fn fill(
        &mut self,
        c: usize,
        index: u32,
        token: u32,
        frames: u32,
        width: u32,
        pairs: &[[i16; 2]],
    ) {
        self.shown
            .fill(c as u32, index, token, frames, width, pairs);
    }
}

#[cfg(test)]
mod tests;

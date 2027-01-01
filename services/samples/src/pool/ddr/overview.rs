//! `Overview`: the peaks of a whole loaded sample, at most `BINS` columns of equal width, folded by the load job, never by a draw.
use crate::extrema::Fold;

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

//! `Planes`: how a sample lies in its region. Each channel is one plane of whole pages, the right one right after the left one, and the
//! voice reads each as 16-bit frames from its first byte.
use dkrt_sound_memory::PAGE_BYTES;

/// Frames of one plane in one page.
pub const PAGE_FRAMES: u32 = PAGE_BYTES as u32 / 2;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Planes {
    pub frames: u32,
    pub channels: u32,
}

impl Planes {
    /// Pages of one plane.
    pub fn pages(&self) -> u32 {
        self.frames.div_ceil(PAGE_FRAMES)
    }

    /// Bytes of the region of all planes.
    pub fn bytes(&self) -> u32 {
        self.channels
            .saturating_mul(self.pages().saturating_mul(PAGE_BYTES as u32))
    }

    /// Where the right plane starts in the region; 0 for mono, which has the left one only.
    pub fn right(&self) -> u32 {
        (self.channels - 1) * self.pages() * PAGE_BYTES as u32
    }
}

#[cfg(test)]
mod tests;

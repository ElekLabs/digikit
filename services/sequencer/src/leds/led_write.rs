//! `LedWrite`: one call of the grid's step loop that sets the LED of a trig key, as the relay frame holds it (finding 205 section 1).
//!
//! The site is the 6-byte write shared by the three step loops, `move.l d0,-(sp); move.l d2,-(sp); jsr (setter)`: the loop has already pushed the value and then the layer (the setter's arguments `(LedManager, led, layer, value)` go right to left), so the layer is on top: at the site the words of the stack are the layer (word 0) and the value (word 1); D3 is the track and D5 the step (page * 16 + key) on all three devices.
use dkrt_abi::site_frame::{DReg, SiteFrame, SITE_STACK};

const WORD_LAYER: usize = 0;
const WORD_VALUE: usize = 1;

/// One LED write of the step loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LedWrite {
    track: u32,
    step: u32,
    layer: u32,
    value: u32,
}

impl LedWrite {
    /// The write the frame holds: the site must be the step loop's shared write.
    pub fn from_frame(frame: &SiteFrame) -> LedWrite {
        LedWrite {
            track: frame.d(DReg::D3),
            step: frame.d(DReg::D5),
            layer: frame.stack_word(WORD_LAYER),
            value: frame.stack_word(WORD_VALUE),
        }
    }

    /// The same write with another value (the word of the stack that `put` writes back).
    #[cfg(test)]
    pub(crate) fn of(track: u32, step: u32, layer: u32, value: u32) -> LedWrite {
        LedWrite {
            track,
            step,
            layer,
            value,
        }
    }

    pub fn track(&self) -> u32 {
        self.track
    }

    pub fn step(&self) -> u32 {
        self.step
    }

    pub fn layer(&self) -> u32 {
        self.layer
    }

    pub fn value(&self) -> u32 {
        self.value
    }

    /// Give the setter `value` instead of the one the loop chose: the value word of the site's stack, which is the real stack above the relay's frame (`SITE_STACK` bytes in), so the pushes
    /// of the displaced instructions read it. `SiteFrame` has no write of its own: the layout of the abi stays as it is, which every service object's hash reads.
    ///
    /// # Safety
    /// `frame` is the frame of a live relay call at the step loop's write, whose stack holds the layer and value words.
    pub unsafe fn put(frame: *mut u32, value: u32) {
        // SAFETY: by the contract above, the word exists on the site's stack
        unsafe { frame.add(SITE_STACK / 4 + WORD_VALUE).write(value) }
    }
}

#[cfg(test)]
mod tests;

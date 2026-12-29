//! What a pass is made from.

use crate::isa::{MASK_BYTES, MAX_LIST, MAX_PARAMS};

/// Step `s` is bit `s % 8` of byte `s / 8`.
pub type Mask = [u8; MASK_BYTES];

#[derive(Clone, Copy)]
pub struct Inputs {
    pass: u32,
    length: usize,
    track: u32,
    params: [Option<i32>; MAX_PARAMS],
    trigs: Mask,
    previous: Mask,
}

impl Inputs {
    /// Pass `pass` of a track of `length` steps (capped at `MAX_LIST`), on track 0, with every param at its default, no trigs and an
    /// empty previous pass.
    pub fn new(pass: u32, length: usize) -> Inputs {
        Inputs {
            pass,
            length: length.min(MAX_LIST),
            track: 0,
            params: [None; MAX_PARAMS],
            trigs: [0; MASK_BYTES],
            previous: [0; MASK_BYTES],
        }
    }

    pub fn track(mut self, track: u32) -> Inputs {
        self.track = track;
        self
    }

    /// The values of the params in the order the script declares them; a value is held to the param's range. Values past `MAX_PARAMS`
    /// are ignored.
    pub fn params(mut self, values: &[i32]) -> Inputs {
        for (slot, value) in self.params.iter_mut().zip(values) {
            *slot = Some(*value);
        }
        self
    }

    /// The trigs programmed on the track.
    pub fn trigs(mut self, trigs: &Mask) -> Inputs {
        self.trigs = *trigs;
        self
    }

    /// What the last pass returned.
    pub fn previous(mut self, previous: &Mask) -> Inputs {
        self.previous = *previous;
        self
    }

    /// Never negative, as the compiler bounds loops by it: it starts again at 0 after 2^31 passes.
    pub(crate) fn number(&self) -> i32 {
        (self.pass & i32::MAX as u32) as i32
    }

    pub(crate) fn length(&self) -> usize {
        self.length
    }

    pub(crate) fn track_number(&self) -> i32 {
        (self.track & i32::MAX as u32) as i32
    }

    pub(crate) fn param(&self, i: usize) -> Option<i32> {
        self.params[i]
    }

    pub(crate) fn trig_mask(&self) -> &Mask {
        &self.trigs
    }

    pub(crate) fn previous_mask(&self) -> &Mask {
        &self.previous
    }
}

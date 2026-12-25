//! One heartbeat value of the DSP: the word its link hook counts up once a block while it runs.

/// The heartbeat of one reply. The counter wraps, so two beats compare by their signed difference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Beat(u32);

impl Beat {
    pub(crate) const fn new(value: u32) -> Self {
        Beat(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }

    /// How far this beat is ahead of `earlier`, in blocks: negative when it is behind (the other of the two reply records of a stopped DSP, or a DSP that
    /// started again from 0).
    pub(crate) const fn advance_since(self, earlier: Beat) -> i32 {
        self.0.wrapping_sub(earlier.0) as i32
    }
}

#[cfg(test)]
mod tests;

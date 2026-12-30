//! A point on the block clock (1500 blocks a second, wrapping): the one way the runtime asks "is it time yet".

/// A point on the wrapping block clock. Owners keep one for "do this again at", and ask `is_due` with the clock's reading.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Deadline(u32);

impl Deadline {
    /// The point at block `at`.
    pub(crate) const fn at(at: u32) -> Self {
        Deadline(at)
    }

    /// The point `blocks` after `now`.
    pub(crate) const fn after(now: u32, blocks: u32) -> Self {
        Deadline(now.wrapping_add(blocks))
    }

    /// Has the clock reached the point? Right across the wrap of the counter (a point less than half the range ahead is not due).
    pub(crate) const fn is_due(self, now: u32) -> bool {
        (now.wrapping_sub(self.0) as i32) >= 0
    }
}

#[cfg(test)]
mod tests;

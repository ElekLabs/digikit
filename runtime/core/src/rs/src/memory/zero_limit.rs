//! `ZeroLimit`: which blocks of the firmware's operator new the runtime zeroes (finding 218).
//!
//! The buddy allocator rounds a request up to a power of two of 16-byte blocks. A request of more than a quarter of the heap rounds up to at least half of it. On the Digitakt II and
//! Digitone II only the upper half can hold it (stock's boot objects stay in the lower half), so no claim of the runtime moves such a block, and stock itself reuses that place dirty several times in
//! one project load. The Syntakt's stock asks for no such block. Zeroing it would cost the main loop
//! hundreds of milliseconds (about 1.25 instructions per byte) for nothing, so the limit is a quarter of the heap. The heap size comes from the device (the allocator
//! descriptor's block count, `platform::fw_heap_bytes`), never from a constant; until it is known every block is zeroed (the boot's own requests are small).

/// The largest request to zero, in bytes, as one word: 0 is off (stock memory).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ZeroLimit(pub(super) u32);

impl ZeroLimit {
    pub(super) const OFF: ZeroLimit = ZeroLimit(0);

    /// Every request: the limit while the heap's size is not known.
    pub(super) const ALL: ZeroLimit = ZeroLimit(u32::MAX);

    /// The limit for a heap of `heap_bytes` (0: unknown, every request).
    pub(super) fn for_heap(heap_bytes: u32) -> ZeroLimit {
        match heap_bytes / 4 {
            0 => ZeroLimit::ALL,
            quarter => ZeroLimit(quarter),
        }
    }

    /// Does the hook zero the `size` bytes of `block` (0: the heap had none)?
    pub(super) fn zeroes(self, block: u32, size: u32) -> bool {
        self.0 != 0 && block != 0 && size <= self.0
    }
}

#[cfg(test)]
mod tests;

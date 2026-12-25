//! `Answer`: the buffer of a caller for the pairs a call copies, and its size.

use dkrt_sdk::E_CONTRACT;

/// `out`, writable for `capacity` bytes, or null.
#[derive(Clone, Copy)]
pub struct Answer {
    out: *mut u8,
    capacity: u32,
}

impl Answer {
    /// # Safety
    /// `out` is null or writable for `capacity` bytes, for as long as the call it is given to.
    pub const unsafe fn new(out: *mut u8, capacity: u32) -> Self {
        Answer { out, capacity }
    }

    /// Is there a buffer, and does it hold `bytes` (`E_CONTRACT` if not)?
    pub(crate) fn holds(&self, bytes: usize) -> Result<(), i32> {
        if self.out.is_null() || (self.capacity as usize) < bytes {
            return Err(E_CONTRACT);
        }
        Ok(())
    }

    /// As `holds`, for a caller that reads the answer as 16-bit values: the address is even.
    pub(crate) fn holds_samples(&self, bytes: usize) -> Result<(), i32> {
        if (self.out as usize & 1) != 0 {
            return Err(E_CONTRACT);
        }
        self.holds(bytes)
    }

    /// The buffer and its size, for the adapter that fills it itself.
    pub(crate) fn parts(&self) -> (*mut u8, u32) {
        (self.out, self.capacity)
    }

    /// Copy `bytes` bytes from `src` into the buffer.
    ///
    /// # Safety
    /// `src` is readable for `bytes`, and `holds(bytes)` answered `Ok`.
    pub(crate) unsafe fn take(&self, src: *const u8, bytes: usize) {
        core::ptr::copy_nonoverlapping(src, self.out, bytes);
    }
}

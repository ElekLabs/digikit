//! `Carver`: typed arrays laid one after another over a load scratch block (`Records::begin`), and the same laying counted without a block (`Records::scratch_bytes`).
//!
//! A service sizes and lays its collection with one function over a `Carver`: the sizing run (`Carver::sizing`) adds up the bytes, the laying run (`Carver::over`) hands out the
//! slices, so the two cannot disagree. An array that does not fit the block is empty, which a service's call past its capacity turns into a refusal at the commit.
use core::marker::PhantomData;
use core::mem::{align_of, size_of};

/// Lays arrays over a block (or counts the bytes they need).
pub struct Carver<'a> {
    base: *mut u8,
    len: usize,
    at: usize,
    sizing: bool,
    _block: PhantomData<&'a mut [u8]>,
}

impl<'a> Carver<'a> {
    /// A carver that counts: it hands out empty slices and `used` is the block a laying run needs. The block of a laying run starts 16-byte aligned (the arena's blocks), so offsets
    /// computed here are the offsets there.
    pub const fn sizing() -> Carver<'a> {
        Carver {
            base: core::ptr::null_mut(),
            len: 0,
            at: 0,
            sizing: true,
            _block: PhantomData,
        }
    }

    /// A carver over `block`, which it zeroes: the arena hands blocks out with whatever they held, and an all-zero array is a valid one of every plain type of a collection.
    pub fn over(block: &'a mut [u8]) -> Carver<'a> {
        block.fill(0);
        Carver {
            base: block.as_mut_ptr(),
            len: block.len(),
            at: 0,
            sizing: false,
            _block: PhantomData,
        }
    }

    /// A carver over `len` bytes at `base`, for a collection that outlives the borrow of the block: the owner keeps the slices until its `end`, which the loader's last phase
    /// (or the detach of the module) reaches before the block is freed.
    ///
    /// The block is zeroed, as in `over`.
    ///
    /// # Safety
    /// `base` is valid for reads and writes of `len` bytes, aligned for what is taken from it, until every slice taken from the carver is dropped.
    pub unsafe fn over_raw(base: *mut u8, len: usize) -> Carver<'static> {
        core::ptr::write_bytes(base, 0, len);
        Carver {
            base,
            len,
            at: 0,
            sizing: false,
            _block: PhantomData,
        }
    }

    /// The next `n` elements of `T`, all zero bytes. Empty when `n` is 0, when the carver counts, or when the block has no room left for them.
    ///
    /// # Safety
    /// All-zero bytes are a valid `T`.
    pub unsafe fn take<T>(&mut self, n: usize) -> &'a mut [T] {
        match self.take_bytes(align_of::<T>(), size_of::<T>(), n) {
            Some(at) => core::slice::from_raw_parts_mut(at as *mut T, n),
            None => &mut [],
        }
    }

    /// `take` for any element type: the place of `n` elements of `size` bytes aligned to `align`, `None` when `take` gives the empty slice. One copy of the arithmetic for all element
    /// types.
    #[inline(never)]
    fn take_bytes(&mut self, align: usize, size: usize, n: usize) -> Option<*mut u8> {
        // aligned in the address a laying run uses (a block that starts 16-aligned, as the arena's do, gives the offsets the sizing run counted)
        let origin = self.base as usize;
        let start = ((origin + self.at + align - 1) & !(align - 1)) - origin;
        let end = match n.checked_mul(size).and_then(|b| start.checked_add(b)) {
            Some(end) => end,
            None => usize::MAX,
        };
        self.at = if end == usize::MAX { self.at } else { end };
        if self.sizing || n == 0 || end > self.len {
            return None;
        }
        // SAFETY: `start + n * size <= len`, inside the block
        Some(unsafe { self.base.add(start) })
    }

    /// The bytes taken so far, alignment padding included: for a sizing carver, the block the laying run needs.
    pub fn used(&self) -> usize {
        self.at
    }
}

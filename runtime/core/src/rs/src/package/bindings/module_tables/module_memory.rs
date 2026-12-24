//! `ModuleMemory`: the reads of one module's loaded image, the only place that reads module bytes. A module's tables hold addresses the module itself wrote (a table's
//! first entry, an entry's strings and callbacks), so every read first checks that all the bytes it reads lie inside the image and bss, which the loader placed at `base`. A read that would
//! leave it, or wrap the address space, is `None`: the module is damaged.
//!
//! The bytes are the module's own image in the arena block the loader placed it in (big-endian, as the ColdFire holds them), read in place through the loader's pointer to the block: on the
//! device that pointer is the address `base`, on the host it is the buffer behind the block, so the same code reads both. The block holds the image from the placement until the loader
//! frees it.

use core::ptr::NonNull;

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const EXPORT_BYTES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package::bindings) struct ModuleMemory {
    image: NonNull<u8>,
    base: u32,
    len: u32,
}

impl ModuleMemory {
    /// The `len` bytes at `image` (code, data and bss) of a module placed at the device address `base`.
    ///
    /// # Safety
    /// They are readable for as long as the value, or a copy of it, is read.
    pub(in crate::package::bindings) unsafe fn of(
        image: NonNull<u8>,
        base: u32,
        len: u32,
    ) -> ModuleMemory {
        ModuleMemory { image, base, len }
    }

    /// The image, borrowed for one read.
    fn bytes(&self) -> &[u8] {
        // SAFETY: `of` was given `len` bytes that are readable while this value is read.
        unsafe { core::slice::from_raw_parts(self.image.as_ptr(), self.len as usize) }
    }

    /// The `len` bytes at the device address `at` (at least 1) all lie inside the image: their offset in it. No sum can wrap, so none passes the check by wrapping.
    fn offset(&self, at: u32, len: u32) -> Option<usize> {
        let end = at.checked_add(len)?;
        let first = at.checked_sub(self.base)?;
        (len != 0 && end - self.base <= self.len).then_some(first as usize)
    }

    /// Do the `len` bytes at `at` lie inside the image?
    pub(in crate::package::bindings) fn inside(&self, at: u32, len: u32) -> Option<()> {
        self.offset(at, len).map(|_| ())
    }

    /// The word at the even address `at`.
    pub(in crate::package::bindings) fn word(&self, at: u32) -> Option<u32> {
        if at & 1 != 0 {
            return None;
        }
        let o = self.offset(at, 4)?;
        Some(u32::from_be_bytes(self.bytes()[o..o + 4].try_into().ok()?))
    }

    /// The address held at the even address `at`: not yet checked, so a read through it checks it.
    pub(in crate::package::bindings) fn pointer(&self, at: u32) -> Option<u32> {
        self.word(at)
    }

    /// The halfword at the even address `at`.
    pub(in crate::package::bindings) fn half(&self, at: u32) -> Option<u16> {
        if at & 1 != 0 {
            return None;
        }
        let o = self.offset(at, 2)?;
        Some(u16::from_be_bytes(self.bytes()[o..o + 2].try_into().ok()?))
    }

    /// The byte at `at`.
    fn byte(&self, at: u32) -> Option<u8> {
        self.offset(at, 1).map(|o| self.bytes()[o])
    }

    /// The NUL terminated text at `at`, at most `out.len()` characters, copied to `out`: its length. Every byte read, the terminator included, lies inside the image; a text with no end
    /// within `out.len()` characters, or that reaches the end of the image without one, is `None`.
    pub(in crate::package::bindings) fn text(&self, at: u32, out: &mut [u8]) -> Option<usize> {
        let mut n = 0;
        loop {
            let b = self.byte(at.checked_add(n as u32)?)?;
            if b == 0 {
                return Some(n);
            }
            if n == out.len() {
                return None;
            }
            out[n] = b;
            n += 1;
        }
    }

    /// The address in the loaded image of the export named by `name` (its hash) among the `EXPORTS` items of the header table: an offset from the image, no flag bits.
    pub(in crate::package::bindings) fn export(&self, exports: &[u8], name: u32) -> Option<u32> {
        exports.chunks_exact(EXPORT_BYTES).find_map(|item| {
            let word = |at: usize| {
                u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
            };
            (word(0) == name).then(|| self.base.wrapping_add(word(4)))
        })
    }
}

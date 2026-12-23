//! `ModuleMemory`: the reads of one module's loaded image, the only place of the bindings code that reads module bytes. A module's tables hold addresses the module itself wrote (a table's
//! first entry, an entry's strings and callbacks), so every read first checks that all the bytes it reads lie inside the image and bss, which the loader placed at `base`. A read that would
//! leave it, or wrap the address space, is `None`: the module is damaged. The bytes are the loader's own copy of the image (big-endian, as the ColdFire holds them), so the same code
//! reads a device block and a host test's block, and no firmware read is made.

pub(super) struct ModuleMemory<'a> {
    bytes: &'a [u8],
    base: u32,
}

impl<'a> ModuleMemory<'a> {
    /// The image `bytes` (code, data and bss) of a module placed at the device address `base`.
    pub(super) fn of(bytes: &'a [u8], base: u32) -> ModuleMemory<'a> {
        ModuleMemory { bytes, base }
    }

    /// The `len` bytes at the device address `at` (at least 1) all lie inside the image: their offset in `bytes`. No sum can wrap, so none passes the check by wrapping.
    fn offset(&self, at: u32, len: u32) -> Option<usize> {
        let end = at.checked_add(len)?;
        let first = at.checked_sub(self.base)?;
        (len != 0 && end - self.base <= self.bytes.len() as u32).then_some(first as usize)
    }

    /// Do the `len` bytes at `at` lie inside the image?
    pub(super) fn inside(&self, at: u32, len: u32) -> Option<()> {
        self.offset(at, len).map(|_| ())
    }

    /// The word at the even address `at`.
    pub(super) fn word(&self, at: u32) -> Option<u32> {
        if at & 1 != 0 {
            return None;
        }
        let o = self.offset(at, 4)?;
        Some(u32::from_be_bytes(self.bytes[o..o + 4].try_into().ok()?))
    }

    /// The halfword at the even address `at`.
    pub(super) fn half(&self, at: u32) -> Option<u16> {
        if at & 1 != 0 {
            return None;
        }
        let o = self.offset(at, 2)?;
        Some(u16::from_be_bytes(self.bytes[o..o + 2].try_into().ok()?))
    }

    /// The byte at `at`.
    fn byte(&self, at: u32) -> Option<u8> {
        self.offset(at, 1).map(|o| self.bytes[o])
    }

    /// The NUL terminated text at `at`, at most `out.len()` characters, copied to `out`: its length. Every byte read, the terminator included, lies inside the image; a text with no end
    /// within `out.len()` characters, or that reaches the end of the image without one, is `None`.
    pub(super) fn text(&self, at: u32, out: &mut [u8]) -> Option<usize> {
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
}

//! `ModuleMemory`: the reads of the image of the module that is attaching, and the only place of `tables` that reads firmware memory. The module's tables hold addresses the module
//! itself wrote (an entry's strings and callbacks, a table's first entry), so every read first checks that all the bytes it will read lie inside the range the core gave the
//! consumer (`Consumer::image`: the module's image and its bss). A read that would leave it, or that would wrap the address space, is `E_FORMAT`: the module is damaged.
use core::ops::Range;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_FORMAT;

/// The core and the range of addresses of one module's loaded image.
pub(super) struct ModuleMemory<'a, C: CoreApi> {
    core: &'a C,
    range: Range<u32>,
}

impl<'a, C: CoreApi> ModuleMemory<'a, C> {
    pub(super) fn of(core: &'a C, range: Range<u32>) -> ModuleMemory<'a, C> {
        ModuleMemory { core, range }
    }

    /// The `len` bytes at `at` (at least 1) all lie inside the module's range; no sum can wrap, so none can pass the check by wrapping.
    pub(super) fn inside(&self, at: u32, len: u32) -> Result<(), Status> {
        let end = at.checked_add(len).ok_or(E_FORMAT)?;
        if len == 0 || at < self.range.start || end > self.range.end {
            return Err(E_FORMAT);
        }
        Ok(())
    }

    /// The word at the even address `at`.
    pub(super) fn word(&self, at: u32) -> Result<u32, Status> {
        if at & 1 != 0 {
            return Err(E_FORMAT);
        }
        self.inside(at, 4)?;
        // SAFETY: the four bytes lie inside the module's loaded image (`inside`), which stays loaded while the module attaches; the address is even, which the target allows for a word.
        Ok(unsafe { self.core.rd(at) })
    }

    /// The halfword at the even address `at`.
    pub(super) fn half(&self, at: u32) -> Result<u16, Status> {
        if at & 1 != 0 {
            return Err(E_FORMAT);
        }
        self.inside(at, 2)?;
        // SAFETY: the two bytes lie inside the module's loaded image (`inside`), which stays loaded while the module attaches.
        Ok(unsafe { self.core.rd16(at) } as u16)
    }

    /// The NUL terminated text at `at`, at most `out.len()` characters, copied to `out`: its length. Every byte read, the terminator included, lies inside the range; a text that has no
    /// end within `out.len()` characters, or that reaches the end of the range without one, is `E_FORMAT`.
    pub(super) fn text(&self, at: u32, out: &mut [u8]) -> Result<usize, Status> {
        let mut n = 0;
        loop {
            let from = at.checked_add(n as u32).ok_or(E_FORMAT)?;
            self.inside(from, 1)?;
            // SAFETY: the byte lies inside the module's loaded image (`inside`), which stays loaded while the module attaches; at most `out.len()` + 1 bytes are read.
            let b = unsafe { self.core.rd8(from) } as u8;
            if b == 0 {
                return Ok(n);
            }
            if n == out.len() {
                return Err(E_FORMAT);
            }
            out[n] = b;
            n += 1;
        }
    }
}

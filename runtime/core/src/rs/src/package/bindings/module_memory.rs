//! `ModuleMemory`: the reads of one module's loaded image, the only place of the bindings code that reads firmware memory. A module's tables hold addresses the module itself wrote (a
//! table's first entry, an entry's strings and callbacks), so every read first checks that all the bytes it reads lie inside the range of that module's image and bss. A read that would
//! leave it, or wrap the address space, is `None`: the module is damaged.

use core::ops::Range;
use dkrt_abi::core_api::CoreApi;

pub(super) struct ModuleMemory<'a, C: CoreApi> {
    core: &'a C,
    range: Range<u32>,
}

impl<'a, C: CoreApi> ModuleMemory<'a, C> {
    pub(super) fn of(core: &'a C, range: Range<u32>) -> ModuleMemory<'a, C> {
        ModuleMemory { core, range }
    }

    /// The `len` bytes at `at` (at least 1) all lie inside the range; no sum can wrap, so none passes the check by wrapping.
    pub(super) fn inside(&self, at: u32, len: u32) -> Option<()> {
        let end = at.checked_add(len)?;
        (len != 0 && at >= self.range.start && end <= self.range.end).then_some(())
    }

    /// The word at the even address `at`.
    pub(super) fn word(&self, at: u32) -> Option<u32> {
        if at & 1 != 0 {
            return None;
        }
        self.inside(at, 4)?;
        // SAFETY: the four bytes lie inside the module's loaded image (`inside`); the address is even, which the target allows for a word.
        Some(unsafe { self.core.rd(at) })
    }

    /// The halfword at the even address `at`.
    pub(super) fn half(&self, at: u32) -> Option<u16> {
        if at & 1 != 0 {
            return None;
        }
        self.inside(at, 2)?;
        // SAFETY: the two bytes lie inside the module's loaded image (`inside`).
        Some(unsafe { self.core.rd16(at) } as u16)
    }

    /// The NUL terminated text at `at`, at most `out.len()` characters, copied to `out`: its length. Every byte read, the terminator included, lies inside the range; a text with no end
    /// within `out.len()` characters, or that reaches the end of the range without one, is `None`.
    pub(super) fn text(&self, at: u32, out: &mut [u8]) -> Option<usize> {
        let mut n = 0;
        loop {
            let from = at.checked_add(n as u32)?;
            self.inside(from, 1)?;
            // SAFETY: the byte lies inside the module's loaded image (`inside`); at most `out.len()` + 1 bytes are read.
            let b = unsafe { self.core.rd8(from) } as u8;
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

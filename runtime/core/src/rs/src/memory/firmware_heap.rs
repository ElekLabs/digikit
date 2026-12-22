//! `FirmwareHeap`: a `MemorySource` over the firmware's heap (operator new, the buddy allocator; finding 162 section 1). One call per block, never freed; it gives each block the same, whichever it is.
//!
//! The allocator executes an illegal instruction on a request for 0 bytes and on a free of a pointer it did not give, so this source never asks for 0 and never frees. It returns
//! NULL when it has no block. The request is `bytes` rounded up to 16, no more: the allocator's blocks are `base + 16 * index` from a 16-byte aligned base (finding 218, DT2, DN2 and Syntakt: its free
//! refuses a pointer that is not 16-aligned), so the block is aligned as it comes, and a block that is not is refused by `RuntimeMemory` (`UnfitBlock`), never used. No slack is asked for,
//! so a claim of exactly a power of two takes a block of that size (the arena: 512 KiB). The block is `bytes` rounded up to 16 long and reads zero (the hook at operator new's exit zeroes it, `new_exit`) (the rest of the allocator's block is slack the runtime does not use).

use super::source::{Block, MemorySource, Span};
use dkrt_abi::dev_addr::DevAddr;

/// The firmware's operator new as a function of device addresses: a block of `size` bytes, 0 for NULL.
pub(crate) type AllocFn = unsafe fn(u32) -> u32;

pub(crate) struct FirmwareHeap {
    alloc: AllocFn,
}

impl FirmwareHeap {
    /// A heap over the allocator `alloc`.
    pub(crate) const fn new(alloc: AllocFn) -> FirmwareHeap {
        FirmwareHeap { alloc }
    }

    /// The firmware's own allocator (`dk_fw_alloc`).
    pub(crate) const fn firmware() -> FirmwareHeap {
        FirmwareHeap::new(firmware_new)
    }
}

unsafe fn firmware_new(size: u32) -> u32 {
    DevAddr::of_ptr(crate::platform::fw_alloc(size)).get()
}

impl MemorySource for FirmwareHeap {
    unsafe fn claim(&mut self, _block: Block, bytes: u32) -> Option<Span> {
        if bytes == 0 {
            return None;
        }
        let want = bytes.checked_add(15)? & !15;
        let at = (self.alloc)(want);
        if at == 0 {
            return None;
        }
        // the block reads zero: the firmware's operator new zeroes every block it gives once `RuntimeMemory` has switched that on, before its first claim (`new_exit`)
        Some(Span {
            base: DevAddr::new(at),
            len: want,
        })
    }

    /// The heap's size from its allocator descriptor (`platform::fw_heap_bytes`), `None` when the anchor does not point at one.
    fn heap_bytes(&self) -> Option<u32> {
        crate::platform::fw_heap_bytes()
    }
}

#[cfg(test)]
mod tests;

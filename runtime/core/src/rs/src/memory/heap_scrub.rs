//! `HeapScrub`: zeroes the free blocks of the firmware's heap once, at the end of the runtime's boot, so that what the firmware allocates next reads as the zeroed bss of a stock
//! boot.
//!
//! The stock boot builds its singletons (the `Project` among them) right after the runtime's boot hook, on memory nothing has used yet, so it reads as zero, and some of their
//! fields are never written before they are read. The DT2 1.17 recorder state (the `Project` sub-object at +0x30, field +0xa4: 0 to 4) is one: SAMPLING draws nothing for any
//! other value. The runtime's boot (its claims, the card reads, the module loads) moves those objects onto memory that held data, and the recorder page stayed black.
//!
//! The walk follows the allocator's free lists (finding 162: descriptor `{init, base, bitmap, heads, max order, blocks, live}`, 16-byte units, a free block of order `o` is
//! `16 << o` bytes and links through its first 16 bytes, `+8` the next index, -1 the end). Each free block is zeroed behind those 16 bytes. The walk takes the heap's mutex,
//! visits at most `MAX_NODES` blocks and stops at the first index out of range.

use dkrt_abi::dev_addr::DevAddr;

/// The first bytes of a free block that hold the allocator's list links: kept.
const LINK_BYTES: u32 = 16;
/// The most free blocks one walk visits (a booted DT2 heap has a few dozen).
const MAX_NODES: u32 = 65_536;

/// What one scrub did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scrubbed {
    pub(crate) blocks: u32,
    pub(crate) bytes: u32,
    /// The walk stopped at an index out of range or at `MAX_NODES`.
    pub(crate) cut: bool,
}

/// The heap descriptor's words the walk reads.
pub(crate) struct HeapScrub {
    base: u32,
    heads: u32,
    max_order: u32,
    blocks: u32,
}

impl HeapScrub {
    /// The walk over the descriptor at `desc`: `None` when the heap is not initialised (word 0 is 0) or the maximum order is not a shift.
    ///
    /// # Safety
    /// `desc` is readable for 6 words.
    pub(crate) unsafe fn of(desc: DevAddr) -> Option<HeapScrub> {
        let w = |i: u32| core::ptr::read_volatile(desc.add(4 * i).ptr::<u32>());
        if w(0) == 0 || w(4) > 31 {
            return None;
        }
        Some(HeapScrub { base: w(1), heads: w(3), max_order: w(4), blocks: w(5) })
    }

    /// Zero every free block behind its links.
    ///
    /// # Safety
    /// The heap is the allocator's and no one allocates or frees during the call (the caller holds the heap's mutex).
    pub(crate) unsafe fn run(&self) -> Scrubbed {
        let mut done = Scrubbed { blocks: 0, bytes: 0, cut: false };
        let mut order = self.max_order + 1;
        while order > 0 {
            order -= 1;
            let size = 16u32 << order;
            let mut idx = core::ptr::read_volatile(DevAddr::new(self.heads + 4 * order).ptr::<i32>());
            while idx >= 0 {
                if idx as u32 >= self.blocks || done.blocks >= MAX_NODES {
                    done.cut = true;
                    return done;
                }
                let at = DevAddr::new(self.base + 16 * idx as u32);
                if size > LINK_BYTES {
                    core::ptr::write_bytes(at.add(LINK_BYTES).ptr::<u8>(), 0, (size - LINK_BYTES) as usize);
                    done.bytes += size - LINK_BYTES;
                }
                done.blocks += 1;
                idx = core::ptr::read_volatile(at.add(8).ptr::<i32>());
            }
        }
        done
    }
}

/// The scrub of the device's heap under its mutex (`platform::with_heap_locked`). Task context, before the firmware builds its singletons.
#[cfg(not(test))]
pub(crate) unsafe fn scrub_firmware_heap() -> Option<Scrubbed> {
    crate::platform::with_heap_locked(|desc| HeapScrub::of(desc).map(|h| h.run())).flatten()
}

#[cfg(test)]
mod tests;

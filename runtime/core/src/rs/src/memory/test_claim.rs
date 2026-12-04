//! What a host test may do with the runtime's memory that the boot alone does in the runtime: choose its source, claim the arena and give it all back.

use super::firmware_heap::FirmwareHeap;
use super::runtime_memory::boot_memory;
use super::MemoryRefusal;

/// Back to unclaimed, over the firmware's heap.
pub(crate) fn release() {
    unsafe { boot_memory().release(FirmwareHeap::firmware()) }
}

/// The boot's claim over the heap `source`, after a release: it is the memory's source and the arena is claimed from it.
pub(crate) fn claim_arena_over(source: FirmwareHeap) -> Result<(), MemoryRefusal> {
    release();
    unsafe {
        let memory = boot_memory();
        memory.choose_source(source);
        memory.claim_arena()
    }
}

/// The boot's claim, after a release: the arena from the fake allocator answering `arena_at` (`fake_source::fake_heap` sets the answer of the claims after it).
pub(crate) fn claim_heap(arena_at: u32) -> Result<(), MemoryRefusal> {
    claim_arena_over(super::fake_source::fake_heap(arena_at))
}

/// The guard check over both blocks.
pub(crate) fn check_guards() -> Result<(), MemoryRefusal> {
    unsafe { boot_memory().check_guards() }
}

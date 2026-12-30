use super::*;
use crate::memory::fake_source::{fake_heap, Ram};
use crate::memory::GuardedBlock;
use crate::test_lock::LOCK;

/// The host RAM that stands for the heap, and the 16-byte aligned block of it behind the arena block where the package goes (plus the 4 that make its guarded block aligned).
const HEAP_AT: u32 = 0x5000_0000;
const ARENA_SPAN: u32 = GuardedBlock::span(dkrt_sdk::ARENA_BYTES as u32);
const PACKAGE_AT: u32 = HEAP_AT + ARENA_SPAN + 4;

#[test]
fn the_package_claim_sets_the_length_the_capacity_report_reads_and_a_refusing_heap_sets_nothing() {
    let published = || unsafe { crate::boot::info().package_block_bytes };
    // the need rounded up to 16; nothing when the heap refuses
    let _lock = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let heap = Ram::at(HEAP_AT, ARENA_SPAN + (1 << 19));
    heap.with(|| unsafe {
        crate::memory::test_claim::claim_heap(HEAP_AT + 4).unwrap();
        fake_heap(0);
        assert!(boot_memory().claim_package(1000).is_err());
        assert_eq!(published(), 0);
        fake_heap(PACKAGE_AT);
        assert_eq!(boot_memory().claim_package(1000).map(|b| b.len()), Ok(1008));
        assert_eq!(published(), 1008);
        crate::memory::test_claim::release();
    });
}

/// A heap that refuses the arena at boot leaves the memory empty: `claim_for_device` reports the refusal (the boot then runs core-only, `boot::run`), and nothing is published.
#[test]
fn a_refused_arena_claim_at_boot_leaves_the_memory_empty() {
    let _lock = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let heap = Ram::at(HEAP_AT, ARENA_SPAN + (1 << 19));
    heap.with(|| unsafe {
        crate::memory::test_claim::release();
        boot_memory().choose_source(fake_heap(0));
        assert_eq!(claim_for_device(), Err(MemoryRefusal::NoBlock));
        assert_eq!(
            boot_memory().arena(),
            (dkrt_abi::dev_addr::DevAddr::NULL, 0)
        );
        assert_eq!(
            boot_memory().claim_package(1000).map(|b| b.len()),
            Err(MemoryRefusal::NoArena)
        );
        assert_eq!(crate::boot::info().memory_on_heap, 0);
        crate::memory::test_claim::release();
    });
}

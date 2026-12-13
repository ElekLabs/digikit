use super::*;
use crate::fake_platform::test_arena::TestArena;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// A hardware exception frame: the format/vector/status word, then the PC.
fn frame(vec: u32, pc: u32) -> [u32; 2] {
    [(vec << 18) | 0x2000, pc]
}

fn routed() -> ! {
    panic!("routed to the panic entry")
}

fn routed_to_panic(vec: u32, pc: u32) -> bool {
    let f = frame(vec, pc);
    catch_unwind(AssertUnwindSafe(|| unsafe { exc(f.as_ptr(), core::ptr::null(), routed) })).is_err()
}

#[test]
fn the_abort_trap_of_service_code_is_a_panic_not_a_cpu_fault() {
    let _arena = TestArena::lock();
    let (lo, hi) = crate::arena::bounds();
    assert!(hi > lo + 64, "the test arena is claimed");
    // the PC of a trap is the next instruction: the first and the last trap of the arena
    assert!(routed_to_panic(VEC_ABORT, lo + TRAP_BYTES));
    assert!(routed_to_panic(VEC_ABORT, hi));
    assert!(routed_to_panic(VEC_ABORT, lo + 0x100));
}

#[test]
fn a_trap_elsewhere_or_another_fault_in_service_code_stays_a_cpu_fault() {
    let _arena = TestArena::lock();
    let (lo, hi) = crate::arena::bounds();
    assert!(!is_service_abort(VEC_ABORT, lo), "the trap would sit below the arena");
    assert!(!is_service_abort(VEC_ABORT, hi + TRAP_BYTES), "past the arena");
    assert!(!is_service_abort(VEC_ABORT, 0x0040_0000), "in the firmware");
    assert!(!is_service_abort(VEC_ABORT - 1, lo + 0x100), "trap #6");
    assert!(!is_service_abort(2, lo + 0x100), "an access error in service code");
}

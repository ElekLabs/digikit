use super::*;
use crate::fake_platform::test_arena::TestArena;
use crate::module_entries::tests::host_module;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// A hardware exception frame: the format/vector/status word, then the PC.
fn frame(vec: u32, pc: u32) -> [u32; 2] {
    [(vec << 18) | 0x2000, pc]
}

fn routed(vec: u32, pc: u32) -> ! {
    panic!("routed to the panic entry {vec} {pc:#x}")
}

/// Where in `stack` the exception frame goes, with the four register words below it. The fault path takes the address after the frame as the interrupted stack pointer, cut
/// to 32 bits, and reads from there when that is in DDR. On a 64-bit host the cut address is not the pointer, so the frame goes where the cut address is outside DDR (and
/// not at the top of the 32 bits, where the range check wraps). `stack` is longer than DDR, so there is such a place; the record's stack words are then 0.
fn frame_index(stack: &[u32]) -> usize {
    let ddr = PLATFORM.profile();
    // the stack pointer of a frame at index 4
    let a7 = stack.as_ptr().wrapping_add(6) as u32;
    let skip = if ddr.ddr_contains(a7) {
        ddr.ddr_base + ddr.ddr_bytes - a7
    } else if a7 > u32::MAX - 256 {
        a7.wrapping_neg()
    } else {
        0
    };
    4 + skip as usize / 4
}

/// What `exc` does with the exception: the panic entry is taken (the unwind carries the vector and the PC) or the CPU fault path runs. `exc` gets a complete saved frame: the
/// four words below the exception frame (d0, d1, a0, a1) and the saved registers, as the platform hook builds them, so the fault path reads valid memory and stops at the
/// first thing it needs from a device (the unwind of the fake platform), not in a segfault.
fn run_exc(vec: u32, pc: u32) -> Result<(), String> {
    run_exc_at_level(vec, pc, 0)
}

/// `run_exc` with the interrupt level of the faulting code in the frame's status register.
fn run_exc_at_level(vec: u32, pc: u32, level: u32) -> Result<(), String> {
    let ddr = PLATFORM.profile();
    // zeroed pages, of which the frame touches one
    let mut stack = std::vec![0u32; (ddr.ddr_bytes as usize + 512) / 4];
    let at = frame_index(&stack);
    stack[at..at + 2].copy_from_slice(&frame(vec, pc));
    stack[at] |= level << 8;
    let saved = [0u32; 11];
    let r = catch_unwind(AssertUnwindSafe(|| unsafe {
        exc(stack.as_ptr().add(at), saved.as_ptr(), routed)
    }));
    match r {
        Ok(()) => unreachable!("exc never returns"),
        Err(e) => Err(e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|m| m.to_string()))
            .unwrap_or_default()),
    }
}

fn routed_to_panic(vec: u32, pc: u32) -> bool {
    run_exc(vec, pc).is_err_and(|m| m.starts_with("routed to the panic entry"))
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
    assert!(
        !is_service_abort(VEC_ABORT, lo),
        "the trap would sit below the arena"
    );
    assert!(
        !is_service_abort(VEC_ABORT, hi + TRAP_BYTES),
        "past the arena"
    );
    assert!(!is_service_abort(VEC_ABORT, 0x0040_0000), "in the firmware");
    assert!(!is_service_abort(VEC_ABORT - 1, lo + 0x100), "trap #6");
    assert!(
        !is_service_abort(2, lo + 0x100),
        "an access error in service code"
    );
}

#[test]
fn a_trap_outside_the_arena_takes_the_cpu_fault_path() {
    let _arena = TestArena::lock();
    let (_, hi) = crate::arena::bounds();
    let err = run_exc(VEC_ABORT, hi + 0x1000).unwrap_err();
    unsafe { write_volatile(addr_of_mut!(IN_EXC), 0) };
    assert!(
        !err.starts_with("routed to the panic entry"),
        "not the panic entry: {err}"
    );
    assert_eq!(
        err, "soft reset",
        "the CPU fault record is written and the device resets"
    );
    // a CPU fault record: the PC of the frame, no panic kind
    let r = rec();
    unsafe {
        assert_eq!(read_volatile(r.add(W_MAGIC)), MAGIC);
        assert_eq!(read_volatile(r.add(W_PC)), hi + 0x1000);
        assert_eq!(
            read_volatile(r.add(W_HKIND)),
            1,
            "a CPU crash record, not a panic record"
        );
    }
}

/// A CPU fault at `pc` as the exception hook takes it, for a test whose module code faults: the record's module index, phase and module name. The reset the handler ends in is
/// caught here, so it can be taken inside a callback that returns.
pub(crate) fn fault_record_at(pc: u32) -> (u32, u32, [u8; 16]) {
    assert_eq!(run_exc(2, pc), Err("soft reset".into()));
    let r = rec();
    unsafe {
        write_volatile(addr_of_mut!(IN_EXC), 0);
        let mut name = [0u8; 4 * NAME_WORDS];
        for (k, word) in name.chunks_exact_mut(4).enumerate() {
            word.copy_from_slice(&read_volatile(r.add(W_NAME + k)).to_be_bytes());
        }
        (
            read_volatile(r.add(W_MODULE)),
            read_volatile(r.add(W_PHASE)),
            name,
        )
    }
}

/// The record of a fault at `pc` while the source is `source` (record number + 1; 0: none): module number, site, first word of the name.
fn named_at(pc: u32, source: u8) -> (u32, u32, [u8; 4]) {
    let prev = crate::dlog::enter_module(0, crate::dlog::PHASE_CALLBACK);
    crate::dlog::set_source_for_test(source);
    let (module, _, name) = fault_record_at(pc);
    crate::dlog::leave_module(prev);
    let site = unsafe { read_volatile(rec().add(W_HSITE)) };
    (module, site, name[..4].try_into().unwrap())
}

#[test]
fn a_fault_outside_every_module_names_the_running_one_and_says_so() {
    let _arena = TestArena::lock();
    const BASE: u32 = 0x0100_0000;
    let running = dkrt_sdk::fault::SITE_RUNNING;
    for (rec, base, name) in [(1, BASE, b"hold"), (2, BASE + 0x100, b"runs")] {
        let m = host_module(rec);
        (m.used, m.base, m.size) = (1, base, 0x100);
        m.name[..5].copy_from_slice(&[name[0], name[1], name[2], name[3], 0]);
    }
    // the PC holder wins over the running module
    assert_eq!(named_at(BASE + 2, 3), (1, 0, *b"hold"));
    assert_eq!(named_at(0x40, 3), (2, running, *b"runs"));
    let none = (u32::MAX, 0, [0; 4]);
    assert_eq!(named_at(0x40, 0), none, "nobody was running");
    assert_eq!(named_at(0x40, u8::MAX), none, "a damaged source");
    unsafe { ModuleEntries::get(2).unwrap().clear_magic() };
    assert_eq!(named_at(0x40, 3), none, "a module that is gone");
    host_module(1).used = 0;
}

/// Module 2 is loaded and its call is in progress in `phase` while `code` runs.
fn in_call_of_module_2(phase: u8, code: impl FnOnce()) {
    let m = host_module(2);
    (m.used, m.base, m.size) = (1, 0x0100_0000, 0x100);
    m.name[..5].copy_from_slice(b"runs\0");
    let prev = crate::dlog::enter_module(2, phase);
    code();
    crate::dlog::leave_module(prev);
}

/// The module and the site of the record the last exception wrote.
fn recorded_module_and_site() -> (u32, u32) {
    unsafe {
        write_volatile(addr_of_mut!(IN_EXC), 0);
        (
            read_volatile(rec().add(W_MODULE)),
            read_volatile(rec().add(W_HSITE)),
        )
    }
}

#[test]
fn a_fault_in_an_interrupt_or_with_no_call_in_progress_names_no_module() {
    let _arena = TestArena::lock();
    in_call_of_module_2(crate::dlog::PHASE_CALLBACK, || {
        for level in [1, 7] {
            assert_eq!(run_exc_at_level(2, 0x40, level), Err("soft reset".into()));
            assert_eq!(recorded_module_and_site(), (u32::MAX, 0), "level {level}");
        }
    });
    in_call_of_module_2(crate::dlog::PHASE_NONE, || {
        assert_eq!(run_exc(2, 0x40), Err("soft reset".into()));
        assert_eq!(recorded_module_and_site(), (u32::MAX, 0), "phase none");
    });
}

#[test]
fn the_next_boot_reports_and_saves_that_the_named_module_was_running() {
    // the boot saves the fault in the settings record, so the test has a card of its own; its lock is the one of the arena too
    let _card = crate::store_tests::Fixture::new();
    let _arena = crate::fake_platform::test_arena::ArenaMap::install();
    in_call_of_module_2(crate::dlog::PHASE_CALLBACK, || {
        assert_eq!(run_exc(2, 0x40), Err("soft reset".into()));
    });
    unsafe {
        write_volatile(addr_of_mut!(IN_EXC), 0);
        *addr_of_mut!(crate::settings::DKRT_SET) = crate::settings::State::INITIAL;
        assert!(at_boot(), "the record is found");
        assert_eq!(
            read_volatile(addr_of!(DKRT_CRASH.saved)),
            1,
            "the settings hold the fault"
        );
    }
    let (oldest, newest) = crate::dlog::range();
    let site = (oldest..=newest).rev().find_map(|seq| {
        let mut b = [0u8; 32];
        unsafe {
            let event = b.as_mut_ptr();
            let at = |i| dkrt_abi::mem::rd32(event.cast_const().add(i));
            (crate::dlog::copy_event(seq, event)
                && u32::from(u16::from_be_bytes([b[8], b[9]])) == u32::from(logk::CRASH_MOD)
                && at(12) == 0x100)
                .then(|| at(28))
        }
    });
    assert_eq!(site, Some(dkrt_sdk::fault::SITE_RUNNING));
}

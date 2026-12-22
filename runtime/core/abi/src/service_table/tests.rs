extern crate std;

use super::*;
use crate::provider::{LifecycleV1, PartRef, ProviderRow, RecordsV2, PART_LIFECYCLE, PART_RECORDS};
use crate::service::SettleCtx;
use core::sync::atomic::{AtomicU32, Ordering};
use dkrt_sdk::E_MISSING;
use std::boxed::Box;
use std::vec::Vec;

static ATTACHED: AtomicU32 = AtomicU32::new(0);
static DETACHED: AtomicU32 = AtomicU32::new(0);

/// Instance byte 1: refuses its attach.
unsafe extern "C" fn attach(i: *mut c_void, _: *const c_void, _: *const ApplyCtx) -> i32 {
    ATTACHED.fetch_add(1, Ordering::SeqCst);
    if *(i as *mut u8) == 1 {
        E_MISSING
    } else {
        OK
    }
}
unsafe extern "C" fn detach(_: *mut c_void, _: *const c_void, _: u8) {
    DETACHED.fetch_add(1, Ordering::SeqCst);
}
unsafe extern "C" fn can_stop(_: *mut c_void, _: *const c_void) -> i32 {
    OK
}
unsafe extern "C" fn settle(_: *mut c_void, _: *const c_void, _: *const SettleCtx) {}
unsafe extern "C" fn reload_done(_: *mut c_void, _: *const c_void) {}

static LIFECYCLE: LifecycleV1 = LifecycleV1 {
    attach,
    detach,
    can_stop,
    settle,
    reload_done,
};

fn provider(refuses: bool) -> ProviderHandle {
    let parts: &'static [PartRef] = Box::leak(Box::new([PartRef::new(
        PART_LIFECYCLE,
        1,
        &LIFECYCLE as *const LifecycleV1 as *const (),
    )]));
    let row: &'static ProviderRow = Box::leak(Box::new(ProviderRow::new(7, parts)));
    let inst = Box::leak(Box::new([refuses as u8; 4])).as_mut_ptr() as *mut c_void;
    // SAFETY: the row and its tables are leaked; the extent is the whole address space.
    unsafe { ProviderHandle::resolve(row, 0..usize::MAX, inst) }.unwrap()
}

#[test]
fn a_refused_attach_detaches_only_the_providers_that_attached() {
    let rows: &'static [ProviderHandle] = Box::leak(
        Vec::from([
            provider(false),
            provider(false),
            provider(true),
            provider(false),
        ])
        .into_boxed_slice(),
    );
    let table = ServiceTable {
        rows,
        core: core::ptr::null(),
    };
    let c = ApplyCtx {
        owner: 1,
        reg: core::ptr::null(),
        base: 0,
        size: 0,
    };
    ATTACHED.store(0, Ordering::SeqCst);
    DETACHED.store(0, Ordering::SeqCst);
    assert_eq!(unsafe { table.attach_providers(&c) }, E_MISSING);
    // three attach calls (the third refused, the fourth never ran); the two that attached are detached, and no more
    assert_eq!(ATTACHED.load(Ordering::SeqCst), 3);
    assert_eq!(DETACHED.load(Ordering::SeqCst), 2);
}

/// A records part whose `scratch_bytes` is the instance's first byte times 10, and whose `begin` logs (instance byte, the share's length and address).
static SHARES: std::sync::Mutex<Vec<(u8, usize, usize)>> = std::sync::Mutex::new(Vec::new());
/// The two tests that read `SHARES` run one at a time.
static SHARES_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
unsafe extern "C" fn scratch_of(i: *mut c_void, _: *const c_void, _: *const KeysCopy) -> usize {
    *(i as *mut u8) as usize * 10
}
unsafe extern "C" fn begin_logged(
    i: *mut c_void,
    _: *const c_void,
    _: usize,
    _: *const KeysCopy,
    scratch: *mut u8,
    len: usize,
) {
    SHARES
        .lock()
        .unwrap()
        .push((*(i as *mut u8), len, scratch as usize));
}
unsafe extern "C" fn commit_ok(
    _: *mut c_void,
    _: *const c_void,
    _: usize,
    _: *const ModuleCommitCtx,
) -> i32 {
    OK
}
unsafe extern "C" fn check_ok(_: *mut c_void, _: *const c_void, _: u32, _: *const CheckCtx) -> i32 {
    OK
}
unsafe extern "C" fn apply_ok(
    _: *mut c_void,
    _: *const c_void,
    _: u32,
    _: *const u8,
    _: u32,
    _: *const ApplyCtx,
) -> i32 {
    OK
}

fn scratch_provider(asks: u8) -> ProviderHandle {
    let records: &'static RecordsV2 = Box::leak(Box::new(RecordsV2 {
        kinds: core::ptr::null(),
        nkinds: 0,
        begin: begin_logged,
        commit: commit_ok,
        check: check_ok,
        apply: apply_ok,
        scratch_bytes: scratch_of,
    }));
    let parts: &'static [PartRef] = Box::leak(Box::new([
        PartRef::new(
            PART_LIFECYCLE,
            1,
            &LIFECYCLE as *const LifecycleV1 as *const (),
        ),
        PartRef::new(PART_RECORDS, 2, records as *const RecordsV2 as *const ()),
    ]));
    let row: &'static ProviderRow = Box::leak(Box::new(ProviderRow::new(8, parts)));
    let inst = Box::leak(Box::new([asks; 4])).as_mut_ptr() as *mut c_void;
    // SAFETY: the row and its tables are leaked; the extent is the whole address space.
    unsafe { ProviderHandle::resolve(row, 0..usize::MAX, inst) }.unwrap()
}

#[test]
fn the_services_share_one_scratch_block_each_share_aligned_and_in_table_order() {
    let _g = SHARES_TEST.lock().unwrap_or_else(|e| e.into_inner());
    // rows: asks 3 (30 bytes), no records part (0), asks 5 (50 bytes), asks 0
    let rows: &'static [ProviderHandle] = Box::leak(
        Vec::from([
            scratch_provider(3),
            provider(false),
            scratch_provider(5),
            scratch_provider(0),
        ])
        .into_boxed_slice(),
    );
    let table = ServiceTable {
        rows,
        core: core::ptr::null(),
    };
    let keys = KeysCopy::empty();
    // 30 and 50 round to 32 and 64
    assert_eq!(unsafe { table.module_scratch_bytes(&keys) }, 32 + 64);
    let mut block = std::vec![0u128; 6];
    let bytes = unsafe { core::slice::from_raw_parts_mut(block.as_mut_ptr() as *mut u8, 96) };
    let base = bytes.as_ptr() as usize;
    SHARES.lock().unwrap().clear();
    unsafe { table.module_begin(0, &keys, bytes) };
    let shares = SHARES.lock().unwrap().clone();
    assert_eq!(
        shares,
        std::vec![(3, 30, base), (5, 50, base + 32), (0, 0, base + 96)],
        "each service gets exactly what it asked for, at an aligned offset, in table order"
    );
}

#[test]
fn a_block_shorter_than_the_shares_gives_the_last_services_what_is_left() {
    let _g = SHARES_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let rows: &'static [ProviderHandle] =
        Box::leak(Vec::from([scratch_provider(3), scratch_provider(5)]).into_boxed_slice());
    let table = ServiceTable {
        rows,
        core: core::ptr::null(),
    };
    let mut block = std::vec![0u128; 3];
    let bytes = unsafe { core::slice::from_raw_parts_mut(block.as_mut_ptr() as *mut u8, 48) };
    SHARES.lock().unwrap().clear();
    unsafe { table.module_begin(0, &KeysCopy::empty(), bytes) };
    let lens: Vec<usize> = SHARES.lock().unwrap().iter().map(|s| s.1).collect();
    assert_eq!(lens, std::vec![30, 16]);
}

/// The provider named 7 (`provider`) has no command part, so a command to it is refused loudly, as is one to a name no row has.
#[test]
fn a_command_to_a_service_without_the_part_or_to_no_service_is_refused() {
    let rows: &'static [ProviderHandle] =
        Box::leak(Vec::from([provider(false)]).into_boxed_slice());
    let table = ServiceTable {
        rows,
        core: core::ptr::null(),
    };
    let mut reply = [0u8; 4];
    // SAFETY: neither row has a command part, so nothing is called.
    unsafe {
        assert_eq!(table.command(7, 0x100, &[], &mut reply), E_MISSING);
        assert_eq!(table.command(8, 0x100, &[], &mut reply), E_MISSING);
    }
}

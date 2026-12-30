use super::*;
use dkrt_fit::ledger::{Aggregate, Owner, OwnerId, PoolKey, ResourceDecl, ResourceLedger};

const FX: u32 = dkheader::name_hash("fx");

fn figures() -> [Figures; CORE_POOLS.len()] {
    let mut f = [(0, 0, 0); CORE_POOLS.len()];
    for (i, row) in f.iter_mut().enumerate() {
        *row = (100 + i as u32, 10 + i as u32, 1 + i as u32);
    }
    f
}

/// A ledger with the two core pools the runtime also reports, a platform pool, and `fx.slots` of a package that provides `fx`.
fn ledger() -> ResourceLedger {
    let mut l = ResourceLedger::new();
    let decls = [
        (
            Owner::Core,
            ResourceDecl::new(POOL_ARENA, 7, Aggregate::Sum),
        ),
        (
            Owner::Core,
            ResourceDecl::new(POOL_DSP_COST, 9, Aggregate::Sum),
        ),
        (
            Owner::Core,
            ResourceDecl::new(0xabcd, 1, Aggregate::Sum)
                .with_limit_kind(dkheader::limit_kind::SLOTS),
        ),
        (
            Owner::Package(OwnerId(2)),
            ResourceDecl::new(dkheader::name_hash("slots"), 4, Aggregate::Sum)
                .with_limit_kind(dkheader::limit_kind::FORMAT)
                .with_label(*b"FX  "),
        ),
    ];
    for (owner, d) in &decls {
        l.declare(*owner, d).unwrap();
    }
    l
}

/// The `pool_row_at` of a runtime that holds `l`, with package 2 providing `fx`.
fn rows(l: &ResourceLedger) -> impl Fn(usize) -> Option<(u32, PoolReport)> + '_ {
    move |slot| {
        let row = l.row_at(slot)?;
        let owner = match row.pool().owner() {
            Owner::Absent(_) => unreachable!("no pool of an absent service is declared"),
            Owner::Core => CORE,
            Owner::Package(_) => FX,
        };
        Some((owner, row))
    }
}

fn all(l: &ResourceLedger) -> (usize, Vec<DkrtPool>) {
    let mut out = vec![EMPTY_POOL; 64];
    let (total, n) = page(&figures(), rows(l), 0, &mut out);
    out.truncate(n);
    (total, out)
}

/// The core pools come first in the order of `[[core_pool]]` with the runtime's figures, limit kind and menu label; the ledger's `core.arena` and `core.dsp_cost` are not
/// listed twice, and the platform pool and the service pool follow with the kind and the label the ledger holds.
#[test]
fn the_reply_lists_the_core_pools_then_the_other_pools_of_the_ledger() {
    let (total, got) = all(&ledger());
    assert_eq!(total, CORE_POOLS.len() + 2);
    assert_eq!(got.len(), total);
    for (i, c) in CORE_POOLS.iter().enumerate() {
        let e = &got[i];
        assert_eq!((e.owner, e.name), (CORE, c.0), "core pool {i}");
        assert_eq!((e.limit, e.used, e.largest), figures()[i]);
        assert_eq!((e.limit_kind, e.label), (c.1 as u32, c.2));
    }
    let site = &got[CORE_POOLS.len()];
    assert_eq!((site.owner, site.name, site.limit), (CORE, 0xabcd, 1));
    assert_eq!(site.limit_kind, dkheader::limit_kind::SLOTS as u32);
    let slots = &got[CORE_POOLS.len() + 1];
    assert_eq!(
        (slots.owner, slots.name, slots.limit),
        (FX, dkheader::name_hash("slots"), 4)
    );
    assert_eq!(
        (slots.limit_kind, slots.label),
        (dkheader::limit_kind::FORMAT as u32, *b"FX  ")
    );
}

/// A host pages by start index: any window of the list is the same entries, `total` does not change and a window past the end is empty.
#[test]
fn a_page_is_a_window_of_the_list_by_start_index() {
    let l = ledger();
    let (total, everything) = all(&l);
    for start in 0..=total + 1 {
        let mut out = [EMPTY_POOL; 3];
        let (t, n) = page(&figures(), rows(&l), start, &mut out);
        assert_eq!(t, total);
        let want: Vec<_> = everything.iter().skip(start).take(3).copied().collect();
        assert_eq!(out[..n].to_vec(), want, "start {start}");
    }
}

/// A page that starts after the core pools writes none of their figures, so `core_figures_from` may leave them out (it reads the store, settings and heap for the first page only).
#[test]
fn a_page_after_the_core_pools_does_not_read_their_figures() {
    let l = ledger();
    let zero = [(0, 0, 0); CORE_POOLS.len()];
    let start = CORE_POOLS.len();
    let (mut a, mut b) = ([EMPTY_POOL; 4], [EMPTY_POOL; 4]);
    let (ta, na) = page(&figures(), rows(&l), start, &mut a);
    let (tb, nb) = page(&zero, rows(&l), start, &mut b);
    assert_eq!((ta, na), (tb, nb));
    assert_eq!(a[..na].to_vec(), b[..nb].to_vec());
    // SAFETY: a start past the core pools reads no state
    assert_eq!(unsafe { core_figures_from(start) }, zero);
}

/// The encoded body is `total`, `start`, `n` and entries of `POOL_ENTRY_BYTES`, big-endian, the limit kind in byte 20 and zero bytes after it, but for the voice offset on the DSP load.
#[test]
fn the_body_is_total_start_count_and_fixed_size_entries() {
    let e = DkrtPool {
        owner: 0x0102_0304,
        name: 0x0506_0708,
        limit: 9,
        used: 8,
        largest: 7,
        limit_kind: 2,
        label: *b"FX  ",
    };
    let mut buf = [0xeeu8; 6 + POOL_ENTRY_BYTES * 2];
    let n = unsafe { encode(buf.as_mut_ptr(), 40, 5, &[e, e], -7184) };
    assert_eq!(n, 6 + 2 * POOL_ENTRY_BYTES);
    assert_eq!(&buf[..6], [0, 40, 0, 5, 0, 2]);
    assert_eq!(
        &buf[6..6 + POOL_ENTRY_BYTES],
        [1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 9, 0, 0, 0, 8, 0, 0, 0, 7, 2, 0, 0, 0]
    );
    let load = DkrtPool {
        owner: CORE,
        name: POOL_DSP_COST,
        ..e
    };
    unsafe { encode(buf.as_mut_ptr(), 1, 0, &[load], -7184) };
    assert_eq!(&buf[6 + 20..6 + 24], [2, 0xff, 0xe3, 0xf0]);
    assert!(POOL_PAGE_MAX * POOL_ENTRY_BYTES + 6 <= dkrt_abi::command::REPLY_BODY_MAX);
}

/// The HEAP row is the last walk's sample from the boot record (taken = total - free, largest free block), and hidden (limit 0) before the first walk or on a static device.
#[test]
fn the_heap_row_is_the_last_samples_figures_and_hidden_on_a_static_device() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        let b = crate::boot::info();
        b.memory_on_heap = 1;
        (b.heap_total, b.heap_free, b.heap_largest) = (0, 0, 0);
        assert_eq!(heap_row(), (0, 0, 0), "before the first walk");
        (b.heap_total, b.heap_free, b.heap_largest) = (1000, 300, 200);
        assert_eq!(heap_row(), (1000, 700, 200));
        b.memory_on_heap = 0;
        assert_eq!(heap_row(), (0, 0, 0), "a static source has no HEAP row");
        (b.memory_on_heap, b.heap_total, b.heap_free, b.heap_largest) = (0, 0, 0, 0);
    }
}

/// A pool key the tests build by hand names its owner and name as the ledger holds them.
#[test]
fn the_keys_of_the_fixture_are_the_ones_the_reply_reads() {
    let l = ledger();
    let r = l.row_at(3).unwrap();
    assert_eq!(
        r.pool(),
        PoolKey::new(Owner::Package(OwnerId(2)), dkheader::name_hash("slots"))
    );
}

fn scan_claiming(names: &[u32]) -> dkrt_sdk::DkrtScan {
    // SAFETY: a plain C struct of integers and byte arrays: all-zero is a valid empty entry
    let mut e: dkrt_sdk::DkrtScan = unsafe { core::mem::zeroed() };
    for (i, n) in names.iter().enumerate() {
        e.claims[i].owner = 2;
        e.claims[i].name = *n;
    }
    e.claims_n = names.len() as _;
    e.flags = dkrt_sdk::SCAN_COMPAT;
    e
}

#[test]
fn a_fit_working_set_that_is_too_small_is_an_error_and_never_a_silent_cut() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    // `out` holds fewer than the six core pools
    let mut small = [nil_pool(); 3];
    assert_eq!(
        unsafe { fit_pools_of(&figures(), |_| false, &mut small, &[]) },
        Err(dkrt_sdk::E_PLAN_FIT)
    );
    let mut ok = [nil_pool(); 8];
    assert_eq!(
        unsafe { fit_pools_of(&figures(), |_| false, &mut ok, &[]) },
        Ok(6)
    );
}

#[test]
fn more_distinct_claimed_pools_than_the_ledger_can_hold_is_an_error() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let names: Vec<u32> = (1..=WANT_MAX as u32 + 1).collect();
    let entries: Vec<_> = names
        .chunks(dkrt_sdk::SCAN_CLAIMS)
        .map(scan_claiming)
        .collect();
    let mut out = [nil_pool(); 8];
    assert_eq!(
        unsafe { fit_pools_of(&figures(), |_| false, &mut out, &entries) },
        Err(dkrt_sdk::E_PLAN_FIT)
    );
}

/// The loader refuses a claim on a resource that no service offers, so the fit says no for one of a loaded service; a service that is not up may come with the module.
#[test]
fn a_claim_on_a_pool_that_a_loaded_service_does_not_have_does_not_fit() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let entries = [scan_claiming(&[7])];
    let mut claim = dkrt_fit::Needs::default();
    claim.claim(2, 7, 1).unwrap();
    for (up, short) in [(true, Some((1, 0))), (false, None)] {
        let mut out = [nil_pool(); 8];
        let n = unsafe { fit_pools_of(&figures(), |s| up && s == 2, &mut out, &entries) }.unwrap();
        let got = dkrt_fit::fits_now(&claim, &out[..n]).map(|s| (s.need, s.free));
        assert_eq!(got, short, "service up: {up}");
    }
}

fn nil_pool() -> dkrt_fit::Pool {
    // SAFETY: integers and byte arrays only: all-zero is a valid empty pool
    unsafe { core::mem::zeroed() }
}

/// Memory is the only module limit: the module and selection pools report the runtime's ceilings (`REC_CEIL`, `SEL_CEIL`, not the head record's eight) as `internal` limits, and
/// the arena is the pool that is a budget. A host that shows "why this limit" reads the first two as a table of the runtime and the arena as what a user meets.
#[test]
fn the_module_and_selection_pools_are_internal_ceilings_and_the_arena_is_the_bound() {
    let kind = |i: usize| CORE_POOLS[i].1;
    assert_eq!(kind(CORE_POOL_MODULES), dkheader::limit_kind::INTERNAL);
    assert_eq!(kind(CORE_POOL_SELECTION), dkheader::limit_kind::INTERNAL);
    assert_eq!(kind(CORE_POOL_ARENA), dkheader::limit_kind::BUDGET);
    let (modules, selection) = ceilings();
    assert_eq!(
        (modules, selection),
        (REC_CEIL as u32, dkrt_sdk::SEL_CEIL as u32)
    );
    assert!(
        modules > dkrt_sdk::SEL_V1_PATHS as u32,
        "the ceiling is past the old eight"
    );
}

//! The relay pool on the fake platform: the claims, the rows of a site and their order, the policies' owner rule, the capacity of both pools and giving back.
use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use crate::package::provider_rows::sort_key;
use dkheader::{TailRecipe, TailStep, CTX_IRQ, CTX_TASK, CTX_UI};
use dkrt_abi::profiles;
use dkrt_sdk::E_FORMAT;

const POOL: u32 = 0x2000_0000;
const SHARED: u32 = 0x3000_0000;
const ENTRY: u32 = RelayEntry::BYTES;
const SITE: u32 = 0x1000_0000;
const LEN: u32 = 8;
const ROW: u32 = 0x4100_0040;

fn fake() -> FakePlatform {
    let f = FakePlatform::new(profiles::DN2);
    for site in [SITE, SITE + 0x100, SITE + 0x200] {
        f.put_code(site, &[0x70, 0x06, 0xb2, 0x80, 0x67, 0x00, 0x00, 0x20]);
    }
    f
}

fn pool(entries: u32) -> RelayPool {
    RelayPool::test_at(POOL, entries, SHARED).unwrap()
}

fn word(f: &FakePlatform, addr: u32) -> u32 {
    let mut b = [0u8; 4];
    unsafe { f.read_code(addr, &mut b) };
    u32::from_be_bytes(b)
}

fn tail() -> TailBuild {
    TailBuild::new(TailRecipe::new(&[TailStep::Copy { offset: 0, len: 8 }], 8).unwrap())
}

fn claim_in(
    pool: &mut RelayPool,
    f: &FakePlatform,
    site: u32,
    ctx: u8,
    policy: RelayPolicy,
) -> Result<EntryId, i32> {
    unsafe { pool.claim(f, site, LEN, ctx, policy, tail()) }
}

fn claim(pool: &mut RelayPool, f: &FakePlatform, site: u32) -> Result<EntryId, i32> {
    claim_in(pool, f, site, CTX_IRQ, RelayPolicy::Single)
}

/// A row of `owner` that sorts by `order` (the owner's name hash is its number).
unsafe fn occupy(
    pool: &mut RelayPool,
    f: &FakePlatform,
    id: EntryId,
    owner: u8,
    order: Option<u32>,
) -> Result<(), i32> {
    pool.occupy(
        f,
        id,
        owner,
        sort_key(order, owner as u32),
        ROW + owner as u32,
    )
}

fn writes_at(f: &FakePlatform, addr: u32) -> usize {
    f.calls
        .borrow()
        .iter()
        .filter(|c| matches!(c, PlatformCall::Write { addr: a, .. } if *a == addr))
        .count()
}

#[test]
fn the_empty_pool_is_all_zero_not_located_and_every_slot_is_free() {
    // SAFETY: every field of `RelayPool` (and of `Slot` and `RowPool`) is a plain integer or an array of them, so all-zero bytes are a valid value. That keeps the loader's static in `.bss`.
    let zero: RelayPool = unsafe { core::mem::zeroed() };
    let empty = RelayPool::EMPTY;
    let f = fake();
    for p in [&zero, &empty] {
        assert!(!p.is_located());
        assert!(p
            .slots
            .iter()
            .all(|s| s.addr == 0 && s.len == 0 && s.ctx == 0 && s.policy == 0));
        assert!((0..ENTRIES_MAX).all(|i| p.claim_at(i).is_none()));
        assert_eq!(p.find(SITE, LEN), None);
        assert!(!p.overlaps(SITE, LEN));
        assert!(!unsafe { p.owned_by(&f, 0, None) });
        assert_eq!(unsafe { p.join(&f, SITE, LEN, None) }, None);
        assert_eq!(p.free_rows(), 0);
    }
    assert_eq!(
        (zero.base, zero.entries, zero.shared),
        (empty.base, empty.entries, empty.shared)
    );
}

#[test]
fn a_pool_that_is_absent_or_not_16_aligned_is_an_error_not_an_empty_pool() {
    let rows = dkheader::RELAY_ROWS * dkheader::RELAY_ROW_BYTES;
    assert_eq!(
        RelayPool::at(0, 2 * ENTRY + rows, SHARED).err(),
        Some(E_MISSING)
    );
    assert_eq!(RelayPool::at(POOL, 0, SHARED).err(), Some(E_MISSING));
    assert_eq!(
        RelayPool::at(POOL, ENTRY - 1 + rows, SHARED).err(),
        Some(E_MISSING),
        "no whole entry before the cells"
    );
    assert_eq!(
        RelayPool::at(POOL + 4, 2 * ENTRY + rows, SHARED).err(),
        Some(E_RANGE)
    );
    assert_eq!(
        RelayPool::at(POOL, 2 * ENTRY + rows, SHARED)
            .unwrap()
            .entries,
        2
    );
    let mut full = RelayPool::at(POOL, BLOCK_BYTES, SHARED).unwrap();
    assert_eq!(
        (full.entries, full.rows.free()),
        (
            dkheader::RELAY_SITES as usize,
            dkheader::RELAY_ROWS as usize
        ),
        "the claimed block holds every entry and every cell"
    );
    let first = full.rows.take(sort_key(None, 0)).unwrap();
    assert_eq!(
        full.rows.addr(first),
        POOL + dkheader::RELAY_SITES * ENTRY,
        "the cells follow the entries"
    );
}

#[test]
fn a_claim_writes_the_entry_takes_the_lowest_free_one_and_has_no_rows() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let b = claim(&mut pool, &f, SITE + 0x100).unwrap();
    assert_eq!((pool.thunk(a), pool.thunk(b)), (POOL, POOL + ENTRY));
    assert_eq!(writes_at(&f, POOL), 1);
    assert_eq!(writes_at(&f, POOL + ENTRY), 1);
    assert!(!unsafe { pool.owned_by(&f, 1, None) });
    assert_eq!(
        word(&f, POOL + RelayEntry::DESC),
        0,
        "no owner: the head is 0"
    );
    assert_eq!(pool.find(SITE, LEN), Some(a));
    assert_eq!(pool.find(SITE + 0x100, LEN), Some(b));
    assert_eq!(pool.find(SITE + 0x200, LEN), None);
    assert_eq!(
        pool.find(SITE, LEN + 2),
        None,
        "the length is part of the site"
    );
}

#[test]
fn a_full_pool_refuses_a_claim_and_a_tail_that_cannot_be_built_claims_nothing() {
    let f = fake();
    let mut pool = pool(1);
    claim(&mut pool, &f, SITE).unwrap();
    f.calls.borrow_mut().clear();
    assert_eq!(claim(&mut pool, &f, SITE + 0x100), Err(E_PLAN_FIT));
    assert!(f.calls.borrow().is_empty());
    let mut roomy = self::pool(1);
    // a recipe that copies 8 bytes of a site of 4 reads past it
    assert_eq!(
        unsafe { roomy.claim(&f, SITE, 4, CTX_IRQ, RelayPolicy::Single, tail()) },
        Err(E_FORMAT)
    );
    assert_eq!(roomy.find(SITE, LEN), None);
    assert!(
        claim(&mut roomy, &f, SITE).is_ok(),
        "the entry is still free"
    );
}

#[test]
fn occupy_adds_a_row_and_vacate_takes_the_rows_of_its_owner_alone_and_keeps_the_claims() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let b = claim(&mut pool, &f, SITE + 0x100).unwrap();
    unsafe {
        occupy(&mut pool, &f, a, 1, None).unwrap();
        occupy(&mut pool, &f, b, 2, None).unwrap();
    }
    assert_ne!(word(&f, POOL + 32), 0);
    assert!(unsafe { pool.owned_by(&f, 1, None) && pool.owned_by(&f, 2, None) });
    unsafe { pool.vacate(&f, 1) };
    assert_eq!(
        word(&f, POOL + 32),
        0,
        "the list of the owner is empty again: the stub continues"
    );
    assert_ne!(
        word(&f, POOL + ENTRY + 32),
        0,
        "the other site keeps its row"
    );
    assert!(unsafe { !pool.owned_by(&f, 1, None) && pool.owned_by(&f, 2, None) });
    assert_eq!(pool.find(SITE, LEN), Some(a), "the claim stays");
    assert_eq!(
        pool.free_rows(),
        dkheader::RELAY_ROWS as usize - 1,
        "the cell of the owner is free"
    );
}

#[test]
fn a_single_site_is_joined_when_nobody_else_owns_it_or_its_owner_is_leaving() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let join = |pool: &RelayPool, leaving| unsafe { pool.joins(&f, SITE, LEN, leaving) };
    assert_eq!(join(&pool, None), Ok(Some(a)), "never owned");
    unsafe { occupy(&mut pool, &f, a, 1, None).unwrap() };
    assert_eq!(join(&pool, None), Err(E_PLAN_OWNER), "owned");
    assert_eq!(join(&pool, Some(2)), Err(E_PLAN_OWNER), "owned by another");
    assert_eq!(join(&pool, Some(1)), Ok(Some(a)), "its owner is leaving");
    assert_eq!(
        unsafe { pool.joins(&f, SITE, LEN + 2, Some(1)) },
        Ok(None),
        "another length is not this site"
    );
    assert_eq!(
        unsafe { pool.joins(&f, SITE + 2, LEN, Some(1)) },
        Ok(None),
        "another address"
    );
    unsafe { pool.vacate(&f, 1) };
    assert_eq!(join(&pool, None), Ok(Some(a)), "stopped");
}

#[test]
fn a_chain_or_all_site_takes_many_owners_in_callback_order_and_a_reload_puts_a_service_back_in_its_place(
) {
    for policy in [RelayPolicy::Chain, RelayPolicy::All] {
        let f = fake();
        let mut pool = pool(1);
        let a = claim_in(&mut pool, &f, SITE, CTX_UI, policy).unwrap();
        unsafe {
            // loaded in the order 3 (no order), 2 (order 20), 1 (order 10), 4 (order 10 too: the name breaks the tie)
            occupy(&mut pool, &f, a, 3, None).unwrap();
            occupy(&mut pool, &f, a, 2, Some(20)).unwrap();
            occupy(&mut pool, &f, a, 1, Some(10)).unwrap();
            occupy(&mut pool, &f, a, 4, Some(10)).unwrap();
        }
        assert_eq!(
            unsafe { pool.row_owners(&f, a) },
            [1, 4, 2, 3],
            "ascending order, ties by name, no order last"
        );
        assert_eq!(
            unsafe { pool.joins(&f, SITE, LEN, None) },
            Ok(Some(a)),
            "a second owner joins"
        );
        // a reload of 1: out, then in again by its key
        unsafe {
            pool.vacate(&f, 1);
            assert_eq!(pool.row_owners(&f, a), [4, 2, 3]);
            occupy(&mut pool, &f, a, 1, Some(10)).unwrap();
            assert_eq!(
                pool.row_owners(&f, a),
                [1, 4, 2, 3],
                "the reloaded service keeps its place"
            );
            // the order of services that stop and start in another order is the same
            pool.vacate(&f, 4);
            pool.vacate(&f, 3);
            occupy(&mut pool, &f, a, 3, None).unwrap();
            occupy(&mut pool, &f, a, 4, Some(10)).unwrap();
            assert_eq!(pool.row_owners(&f, a), [1, 4, 2, 3]);
        }
    }
}

#[test]
fn the_row_pool_and_the_entry_pool_are_full_at_plan_time_and_a_refusal_writes_nothing() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim_in(&mut pool, &f, SITE, CTX_TASK, RelayPolicy::Chain).unwrap();
    for owner in 0..dkheader::RELAY_ROWS as u8 {
        unsafe { occupy(&mut pool, &f, a, owner, None).unwrap() };
    }
    assert_eq!(pool.free_rows(), 0);
    f.calls.borrow_mut().clear();
    let site = |off: u32| (SITE + off, LEN);
    let take = |pool: &RelayPool, r: &[(u32, u32)], leaving| unsafe {
        pool.can_take(&f, r.iter().copied(), leaving)
    };
    assert_eq!(
        take(&pool, &[site(0)], None),
        Err(E_PLAN_FIT),
        "a join needs a cell and none is free"
    );
    assert_eq!(
        take(&pool, &[site(0)], Some(5)),
        Ok(()),
        "a reload gives the cells of the leaving record back first"
    );
    assert_eq!(
        unsafe { pool.occupy(&f, a, 99, sort_key(None, 99), ROW) },
        Err(E_PLAN_FIT)
    );
    assert!(
        f.calls.borrow().is_empty(),
        "nothing was written by the refusals"
    );
    assert_eq!(
        unsafe { pool.row_owners(&f, a).len() },
        dkheader::RELAY_ROWS as usize,
        "the list is as it was"
    );
}

#[test]
fn a_cell_given_back_by_a_stop_is_reused_by_the_next_start_in_every_context() {
    for ctx in [CTX_IRQ, CTX_UI, CTX_TASK] {
        let f = fake();
        let mut pool = pool(1);
        let a = claim_in(&mut pool, &f, SITE, ctx, RelayPolicy::Chain).unwrap();
        unsafe {
            for owner in 0..dkheader::RELAY_ROWS as u8 {
                occupy(&mut pool, &f, a, owner, Some(owner as u32)).unwrap();
            }
            assert_eq!(pool.free_rows(), 0);
            pool.vacate(&f, 7);
            assert_eq!(pool.free_rows(), 1, "the cell is free at once");
            occupy(&mut pool, &f, a, 40, Some(7)).unwrap();
            assert_eq!(pool.free_rows(), 0);
            assert_eq!(
                pool.row_owners(&f, a)[7],
                40,
                "the new row sits in the place of the one that left"
            );
        }
    }
}

#[test]
fn owned_by_tells_the_context_of_the_sites_an_owner_has_rows_at() {
    let f = fake();
    let mut pool = pool(2);
    let task = claim_in(&mut pool, &f, SITE, CTX_TASK, RelayPolicy::Single).unwrap();
    let ui = claim_in(&mut pool, &f, SITE + 0x100, CTX_UI, RelayPolicy::Single).unwrap();
    unsafe {
        occupy(&mut pool, &f, ui, 1, None).unwrap();
        assert!(pool.owned_by(&f, 1, None) && pool.owned_by(&f, 1, Some(CTX_UI)));
        assert!(
            !pool.owned_by(&f, 1, Some(CTX_TASK)),
            "no row at a task site: the stop needs no park gate"
        );
        occupy(&mut pool, &f, task, 1, None).unwrap();
        assert!(pool.owned_by(&f, 1, Some(CTX_TASK)));
    }
}

#[test]
fn a_reuse_adds_the_row_alone_and_writes_no_entry() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    unsafe {
        occupy(&mut pool, &f, a, 1, None).unwrap();
        pool.vacate(&f, 1);
    }
    f.calls.borrow_mut().clear();
    let again = unsafe { pool.join(&f, SITE, LEN, None) }.unwrap();
    unsafe { occupy(&mut pool, &f, again, 2, None).unwrap() };
    assert_eq!(writes_at(&f, POOL), 0);
    assert_ne!(word(&f, POOL + 32), 0);
    assert!(unsafe { pool.owned_by(&f, 2, None) });
}

#[test]
fn overlaps_sees_any_byte_of_a_claimed_site() {
    let f = fake();
    let mut pool = pool(1);
    claim(&mut pool, &f, SITE).unwrap();
    assert!(pool.overlaps(SITE, LEN));
    assert!(pool.overlaps(SITE + 6, 6));
    assert!(pool.overlaps(SITE - 4, 6));
    assert!(!pool.overlaps(SITE + LEN, 6));
    assert!(!pool.overlaps(SITE - 6, 6));
}

#[test]
fn can_take_counts_joins_as_free_entries_and_refuses_a_clash_or_too_many() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let site = |off: u32| (SITE + off, LEN);
    let check = |pool: &RelayPool, r: &[(u32, u32)], leaving| unsafe {
        pool.can_take(&f, r.iter().copied(), leaving)
    };
    assert_eq!(
        check(&pool, &[site(0), site(0x100)], None),
        Ok(()),
        "one join, one free entry"
    );
    assert_eq!(
        check(&pool, &[site(0x100), site(0x200)], None),
        Err(E_PLAN_FIT),
        "two for one free"
    );
    unsafe { occupy(&mut pool, &f, a, 1, None).unwrap() };
    assert_eq!(
        check(&pool, &[site(0)], None),
        Err(E_PLAN_OWNER),
        "a single site, owned"
    );
    assert_eq!(
        check(&pool, &[site(0)], Some(1)),
        Ok(()),
        "its owner is leaving"
    );
    assert_eq!(
        check(&pool, &[(SITE + 2, LEN)], Some(1)),
        Err(E_PLAN_OWNER),
        "overlap, not the same site"
    );
    assert_eq!(check(&pool, &[], None), Ok(()));
}

/// The two offsets of this file are the words `relay_base` and `relay_len` of the cell in runtime/core/memory.toml.
#[test]
fn the_cell_offsets_are_those_of_the_shared_memory_layout() {
    let layout: toml::Table = include_str!("../../../../../../../memory.toml")
        .parse()
        .expect("memory.toml parses");
    let cell = layout["cell"].as_table().expect("a [cell] table");
    assert_eq!(
        CELL_RELAY_BASE as i64,
        cell["relay_base"].as_integer().unwrap()
    );
    assert_eq!(
        CELL_RELAY_LEN as i64,
        cell["relay_len"].as_integer().unwrap()
    );
}

#[test]
fn occupy_of_an_entry_nobody_claimed_is_refused_and_writes_nothing() {
    let f = fake();
    let mut pool = pool(2);
    f.calls.borrow_mut().clear();
    assert_eq!(
        unsafe { occupy(&mut pool, &f, EntryId(1), 1, None) },
        Err(E_MISSING)
    );
    assert!(f.calls.borrow().is_empty());
    assert!(!unsafe { pool.owned_by(&f, 1, None) });
}

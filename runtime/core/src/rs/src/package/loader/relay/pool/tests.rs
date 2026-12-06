//! The relay pool on the fake platform: the claims, their owners, the takeover rule and the capacity.
use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use dkheader::{TailRecipe, TailStep};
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
    RelayPool::at(POOL, entries * ENTRY, SHARED).unwrap()
}

fn word(f: &FakePlatform, addr: u32) -> u32 {
    let mut b = [0u8; 4];
    unsafe { f.read_code(addr, &mut b) };
    u32::from_be_bytes(b)
}

fn tail() -> TailBuild {
    TailBuild::new(TailRecipe::new(&[TailStep::Copy { offset: 0, len: 8 }], 8).unwrap())
}

fn claim(pool: &mut RelayPool, f: &FakePlatform, site: u32) -> Result<EntryId, i32> {
    unsafe { pool.claim(f, site, LEN, tail()) }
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
    // SAFETY: every field of `RelayPool` (and of `Slot`) is a plain integer or an array of them, so all-zero bytes are a valid value. That keeps the loader's static in `.bss`.
    let zero: RelayPool = unsafe { core::mem::zeroed() };
    let empty = RelayPool::EMPTY;
    for p in [&zero, &empty] {
        assert!(!p.is_located());
        assert!(p
            .slots
            .iter()
            .all(|s| s.addr == 0 && s.len == 0 && s.owner == 0));
        assert!((0..ENTRIES_MAX).all(|i| p.claim_at(i).is_none()));
        assert_eq!(p.find(SITE, LEN), None);
        assert!(!p.overlaps(SITE, LEN) && !p.owned_by(0));
        assert_eq!(p.takes_over(SITE, LEN, None), None);
    }
    assert_eq!(
        (zero.base, zero.entries, zero.shared),
        (empty.base, empty.entries, empty.shared)
    );
}

#[test]
fn a_pool_that_is_absent_or_not_16_aligned_is_an_error_not_an_empty_pool() {
    assert_eq!(RelayPool::at(0, 2 * ENTRY, SHARED).err(), Some(E_MISSING));
    assert_eq!(RelayPool::at(POOL, 0, SHARED).err(), Some(E_MISSING));
    assert_eq!(
        RelayPool::at(POOL, ENTRY - 1, SHARED).err(),
        Some(E_MISSING)
    );
    assert_eq!(
        RelayPool::at(POOL + 4, 2 * ENTRY, SHARED).err(),
        Some(E_RANGE)
    );
    assert_eq!(RelayPool::at(POOL, 2 * ENTRY, SHARED).unwrap().entries, 2);
    assert_eq!(
        RelayPool::at(POOL, 100 * ENTRY, SHARED).unwrap().entries,
        dkheader::RELAY_SITES as usize,
        "at most RELAY_SITES"
    );
}

#[test]
fn a_claim_writes_the_entry_takes_the_lowest_free_one_and_has_no_owner() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let b = claim(&mut pool, &f, SITE + 0x100).unwrap();
    assert_eq!((pool.thunk(a), pool.thunk(b)), (POOL, POOL + ENTRY));
    assert_eq!(writes_at(&f, POOL), 1);
    assert_eq!(writes_at(&f, POOL + ENTRY), 1);
    assert!(!pool.owned_by(1));
    assert_eq!(
        word(&f, POOL + RelayEntry::DESC),
        0,
        "no owner: the row is 0"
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
    assert_eq!(unsafe { roomy.claim(&f, SITE, 4, tail()) }, Err(E_FORMAT));
    assert_eq!(roomy.find(SITE, LEN), None);
    assert!(
        claim(&mut roomy, &f, SITE).is_ok(),
        "the entry is still free"
    );
}

#[test]
fn occupy_fills_the_row_and_vacate_clears_the_rows_of_its_owner_alone_and_keeps_the_claims() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let b = claim(&mut pool, &f, SITE + 0x100).unwrap();
    unsafe {
        pool.occupy(&f, a, 1, ROW).unwrap();
        pool.occupy(&f, b, 2, ROW + 4).unwrap();
    }
    assert_eq!(
        (word(&f, POOL + 32), word(&f, POOL + ENTRY + 32)),
        (ROW, ROW + 4)
    );
    assert!(pool.owned_by(1) && pool.owned_by(2));
    unsafe { pool.vacate(&f, 1) };
    assert_eq!(
        (word(&f, POOL + 32), word(&f, POOL + ENTRY + 32)),
        (0, ROW + 4),
        "only the rows of the owner go"
    );
    assert!(!pool.owned_by(1) && pool.owned_by(2));
    assert_eq!(pool.find(SITE, LEN), Some(a), "the claim stays");
}

#[test]
fn a_claim_nobody_owns_or_the_leaving_owner_owns_is_taken_over_at_the_same_site_alone() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    assert_eq!(pool.takes_over(SITE, LEN, None), Some(a), "never owned");
    unsafe { pool.occupy(&f, a, 1, ROW).unwrap() };
    assert_eq!(pool.takes_over(SITE, LEN, None), None, "owned");
    assert_eq!(
        pool.takes_over(SITE, LEN, Some(2)),
        None,
        "owned by another"
    );
    assert_eq!(
        pool.takes_over(SITE, LEN, Some(1)),
        Some(a),
        "its owner is leaving"
    );
    assert_eq!(
        pool.takes_over(SITE, LEN + 2, Some(1)),
        None,
        "another length"
    );
    assert_eq!(
        pool.takes_over(SITE + 2, LEN, Some(1)),
        None,
        "another address"
    );
    unsafe { pool.vacate(&f, 1) };
    assert_eq!(pool.takes_over(SITE, LEN, None), Some(a), "stopped");
}

#[test]
fn a_reuse_sets_the_row_alone_and_writes_no_entry() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    unsafe {
        pool.occupy(&f, a, 1, ROW).unwrap();
        pool.vacate(&f, 1);
    }
    f.calls.borrow_mut().clear();
    let again = pool.takes_over(SITE, LEN, None).unwrap();
    unsafe { pool.occupy(&f, again, 2, ROW + 4).unwrap() };
    assert_eq!(writes_at(&f, POOL), 0);
    assert_eq!(word(&f, POOL + 32), ROW + 4);
    assert!(pool.owned_by(2));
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
fn can_take_counts_takeovers_as_free_and_refuses_a_clash_or_too_many() {
    let f = fake();
    let mut pool = pool(2);
    let a = claim(&mut pool, &f, SITE).unwrap();
    let site = |off: u32| (SITE + off, LEN);
    let check =
        |pool: &RelayPool, r: &[(u32, u32)], leaving| pool.can_take(r.iter().copied(), leaving);
    assert_eq!(
        check(&pool, &[site(0), site(0x100)], None),
        Ok(()),
        "one takeover, one free entry"
    );
    assert_eq!(
        check(&pool, &[site(0x100), site(0x200)], None),
        Err(E_PLAN_FIT),
        "two for one free"
    );
    unsafe { pool.occupy(&f, a, 1, ROW).unwrap() };
    assert_eq!(check(&pool, &[site(0)], None), Err(E_PLAN_OWNER), "owned");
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
        unsafe { pool.occupy(&f, EntryId(1), 1, ROW) },
        Err(E_MISSING)
    );
    assert!(f.calls.borrow().is_empty());
    assert!(!pool.owned_by(1));
}

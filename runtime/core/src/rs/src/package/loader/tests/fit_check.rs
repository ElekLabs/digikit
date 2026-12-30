//! The ledger's verdict before anything is taken down: a reload and a live check refuse a shortage and touch nothing (docs/plans/extensibility.md section 7).
use super::*;
use crate::package::refusal_detail::*;
use crate::package::reload::Change;
use dkrt_abi::package::PackageId;
use dkrt_abi::plan::{CORE, POOL_ARENA};
use dkrt_fit::ledger::{Owner, PoolKey};

const PATH_B_KEYS: [u32; 1] = [9];

/// The arena pool's limit, as the manager's ledger holds it.
pub(super) fn arena_limit(
    rt: &mut crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>,
) -> u32 {
    rt.manager()
        .unwrap()
        .ledger()
        .pool_report(PoolKey::new(Owner::Core, POOL_ARENA))
        .expect("the core declares the arena")
        .limit()
}

/// What the arena pool has in use now (the claim of a module and the bytes the loader keeps for its record).
pub(super) fn arena_used(
    rt: &mut crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>,
) -> u32 {
    rt.manager()
        .unwrap()
        .ledger()
        .pool_report(PoolKey::new(Owner::Core, POOL_ARENA))
        .unwrap()
        .used()
}

/// The arena the settle block takes, which every load's fit counts beside its claim and its record.
pub(super) fn settle() -> u32 {
    dkheader::arena_block(Loader::<FakePlatform, FakeImages, FakeRegistry>::settle_bytes())
        .expect("the settle block has a size")
}

fn put_b(l: &mut Fake, arena: u32) {
    l.m.files.insert(
        PATH_B[..PATH_B.len() - 1].to_vec(),
        claiming_file(b'b', &PATH_B_KEYS, arena),
    );
}

#[test]
fn a_reload_that_needs_more_than_is_free_and_its_own_claim_is_refused_before_the_take_down() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit / 2);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        let others = arena_used(&mut rt) - limit / 2;
        let (live, allocs, table) = (l.m.live.len(), l.m.held(), l.tables.table(1).to_vec());
        // one more than the pool has once the old claim is back
        put_b(&mut l, limit - others + 1);
        assert_eq!(rt.reload_check(1, PATH_B.as_ptr()), E_PLAN_FIT);
        assert!(rt.manager().unwrap().live().contains(PackageId(1)));
        assert_eq!(
            (
                l.m.live.len(),
                l.m.held(),
                crate::package::records::module(1).used
            ),
            (live, allocs, 1),
            "nothing was taken down"
        );
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Fini(..))));
        assert_eq!(l.tables.table(1).to_vec(), table, "the old table stays");
        assert_eq!(
            arena_limit(&mut rt),
            limit,
            "the verdict declared nothing in the ledger"
        );
    }
}

#[test]
fn a_reload_that_fits_only_with_its_own_claim_returned_is_accepted() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit * 3 / 4);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        row_loaded(1);
        let others = arena_used(&mut rt) - limit * 3 / 4;
        // the most the pool holds once the old claim is back: more than is free now
        assert!(limit - others > limit - arena_used(&mut rt));
        put_b(&mut l, limit - others - settle());
        assert_eq!(rt.reload_check(1, PATH_B.as_ptr()), OK);
        assert_eq!(rt.unload(1), Change::Over(OK));
        assert_eq!(rt.reload_load(1, PATH_B.as_ptr()), OK);
        assert!(rt.manager().unwrap().live().contains(PackageId(1)));
    }
}

#[test]
fn a_live_check_predicts_the_shortage_the_load_would_meet() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit / 2);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        // a third module wanting more than the half that is left
        let c = |l: &mut Fake, arena| {
            l.m.files.insert(
                PATH_C[..PATH_C.len() - 1].to_vec(),
                claiming_file(b'c', &[5], arena),
            );
        };
        let free = limit - arena_used(&mut rt);
        // a module's record takes the same bytes beside its claim as the first one's did
        let record = arena_used(&mut rt) - limit / 2;
        c(&mut l, free + 1);
        assert_eq!(rt.live_check_load(2, PATH_C.as_ptr()), E_PLAN_FIT);
        let d = l.take_refusal();
        assert_eq!(d.rule(), RULE_POOL_SHORT, "the detail says a pool is short");
        assert_eq!(
            (
                l.tables.table(2).len(),
                l.tables.is_accepted(2),
                crate::package::records::module(2).used
            ),
            (0, false, 0),
            "the check kept nothing"
        );
        assert_eq!(
            rt.live_load(2, PATH_C.as_ptr()),
            E_PLAN_FIT,
            "the load meets the same shortage"
        );
        c(&mut l, free - record - settle());
        assert_eq!(rt.live_check_load(2, PATH_C.as_ptr()), OK);
        assert_eq!(rt.live_load(2, PATH_C.as_ptr()), OK);
    }
}

/// The verdict of a module is the verdict for that module's package: judging the reload of module 1 lends the new table at index 1 and the manager reads it for package 1, so the
/// table of module 0 is never replaced or judged, whether the check passes or refuses.
#[test]
fn a_verdict_is_given_for_the_package_it_was_asked_for_and_leaves_the_other_tables_alone() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, (limit / 4 & !15));
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        let table_of_a = l.tables.table(0).to_vec();
        let others = arena_used(&mut rt) - (limit / 4 & !15);
        // too big for B alone: refused for package 1, though module 0's claims alone would fit it
        put_b(&mut l, limit - others - settle() + 1);
        assert_eq!(rt.reload_check(1, PATH_B.as_ptr()), E_PLAN_FIT);
        assert_eq!(l.tables.table(0).to_vec(), table_of_a);
        // what fits once B's own claim is back
        put_b(&mut l, limit - others - settle());
        assert_eq!(rt.reload_check(1, PATH_B.as_ptr()), OK);
        assert_eq!(l.tables.table(0).to_vec(), table_of_a);
        assert!(rt.manager().unwrap().live().contains(PackageId(0)));
        assert!(rt.manager().unwrap().live().contains(PackageId(1)));
    }
}

/// The scratch the services ask for is arena the load holds beside its module and record blocks: a live check that fits the file's claim but not the claim and the scratch is refused,
/// before anything is placed, and the same file fits when the claim leaves room for the scratch.
#[test]
fn a_live_check_counts_the_load_scratch_with_the_claim() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit / 2);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        let c = |l: &mut Fake, arena| {
            l.m.files.insert(
                PATH_C[..PATH_C.len() - 1].to_vec(),
                claiming_file(b'c', &[5], arena),
            );
        };
        let free = limit - arena_used(&mut rt);
        let record = arena_used(&mut rt) - limit / 2;
        let most = free - record - settle();
        c(&mut l, most);
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            OK,
            "the claim alone fits"
        );
        let (live, allocs) = (l.m.live.len(), l.m.held());
        l.r.scratch_bytes = 256;
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            E_PLAN_FIT,
            "the claim and the scratch together do not"
        );
        assert_eq!(l.take_refusal().rule(), RULE_POOL_SHORT);
        assert_eq!(
            (l.m.live.len(), l.m.held()),
            (live, allocs),
            "the check placed nothing"
        );
        assert_eq!(
            (
                l.tables.table(2).len(),
                l.tables.is_accepted(2),
                crate::package::records::module(2).used
            ),
            (0, false, 0),
            "the check kept nothing"
        );
        // the scratch is counted for the one load that is judged: the sheet holds no claim of it afterwards
        c(&mut l, most - 512);
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            OK,
            "with room for the scratch the same file fits"
        );
        l.r.scratch_bytes = 0;
        c(&mut l, most);
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            OK,
            "and the scratch of the last verdict is forgotten"
        );
    }
}

/// The settle block and the scratch are two blocks the load takes from the arena, so each pays its own header: a scratch of one granule fits only when the claim gives up its
/// block and its header (a count of both as one block would leave one header more).
#[test]
fn a_live_check_counts_a_header_for_the_settle_block_and_one_for_the_scratch() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit / 2);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        let c = |l: &mut Fake, arena| {
            l.m.files.insert(
                PATH_C[..PATH_C.len() - 1].to_vec(),
                claiming_file(b'c', &[5], arena),
            );
        };
        let free = limit - arena_used(&mut rt);
        let record = arena_used(&mut rt) - limit / 2;
        let most = free - record - settle();
        let scratch = dkheader::arena_block(16).expect("a block of one granule");
        l.r.scratch_bytes = 16;
        c(&mut l, most - scratch);
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            OK,
            "the claim leaves the scratch block, header included"
        );
        c(&mut l, most - scratch + 1);
        assert_eq!(
            rt.live_check_load(2, PATH_C.as_ptr()),
            E_PLAN_FIT,
            "one more byte of claim does not"
        );
    }
}

/// A reload that fits only without its scratch is refused by the fit, with the module, its blocks and its table as they were.
#[test]
fn a_reload_check_counts_the_load_scratch_and_a_refusal_touches_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        put_b(&mut l, limit * 3 / 4);
        assert_eq!(rt.live_load(1, PATH_B.as_ptr()), OK);
        row_loaded(1);
        let others = arena_used(&mut rt) - limit * 3 / 4;
        // the most the pool holds once the old claim is back
        put_b(&mut l, limit - others - settle());
        assert_eq!(
            rt.reload_check(1, PATH_B.as_ptr()),
            OK,
            "it fits without scratch"
        );
        let (live, allocs, table) = (l.m.live.len(), l.m.held(), l.tables.table(1).to_vec());
        l.r.scratch_bytes = 256;
        assert_eq!(rt.reload_check(1, PATH_B.as_ptr()), E_PLAN_FIT);
        assert!(rt.manager().unwrap().live().contains(PackageId(1)));
        assert_eq!(
            (
                l.m.live.len(),
                l.m.held(),
                crate::package::records::module(1).used
            ),
            (live, allocs, 1),
            "nothing was taken down and nothing placed"
        );
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Fini(..))));
        assert_eq!(l.tables.table(1).to_vec(), table, "the old table stays");
        assert_eq!(
            arena_limit(&mut rt),
            limit,
            "the verdict declared nothing in the ledger"
        );
    }
}

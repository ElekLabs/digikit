//! The load scratch: the arena block the services' builder calls use between the placing of a module and the end of its commit.
use super::*;
use dkrt_abi::service::commit_phase::{DECLARE, PREPARE, WRITE};

/// The sizes of the blocks the fake images allocated, in order: the module, the scratch (when asked for), the collect block, the record block.
fn alloc_sizes(l: &Loader<FakePlatform, FakeImages, FakeRegistry>) -> Vec<u32> {
    l.m.log
        .iter()
        .filter_map(|e| match e {
            Ev::Alloc(_, n) => Some(*n),
            _ => None,
        })
        .collect()
}

#[test]
fn the_scratch_is_placed_before_init_lent_to_the_services_and_freed_after_the_commit() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        l.r.scratch_bytes = 96;
        assert_eq!(l.load(PATH.as_ptr()), OK);
        assert_eq!(
            l.r.scratch_lent,
            vec![96],
            "the services were lent the bytes they asked for"
        );
        let sizes = alloc_sizes(&l);
        assert_eq!(
            sizes[1], 96,
            "the scratch comes after the module's block and before the collect block"
        );
        assert_eq!(
            l.m.live.iter().map(|b| b.0).collect::<Vec<_>>(),
            vec![FIRST_ADDR],
            "only the module's block is left: the scratch and the collect block are free"
        );
        // the scratch is freed once, before the load returns, and after `init` ran
        let at = |f: fn(&Ev) -> bool| l.m.log.iter().position(f).unwrap();
        let init = at(|e| matches!(e, Ev::Init(..)));
        let scratch_free =
            l.m.log
                .iter()
                .position(|e| matches!(e, Ev::Free(a) if *a == FIRST_ADDR * 2))
                .unwrap();
        assert!(init < scratch_free);
    }
}

#[test]
fn a_module_that_needs_no_scratch_places_none() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        assert_eq!(l.load(PATH.as_ptr()), OK);
        assert_eq!(l.r.scratch_lent, vec![0]);
        assert_eq!(
            alloc_sizes(&l).len(),
            2,
            "the module block and the collect block"
        );
    }
}

#[test]
fn the_scratch_is_freed_after_a_refusal_in_each_phase_of_the_commit() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        // the DECLARE pass runs after the registry walker's check, which refuses a record of a kind no service owns: that pass is reached with no record
        for (phase, code, record) in [
            (PREPARE, E_TYPE_USED, 16),
            (WRITE, E_PARAM_FULL, 16),
            (DECLARE, E_PAGE_FULL, 0),
        ] {
            let mut l = loader(Init::Ok);
            l.r.scratch_bytes = 64;
            l.r.service = FakeService {
                record,
                skew: 0,
                refuse: Some((phase, code)),
            };
            assert_eq!(l.load(PATH.as_ptr()), code);
            assert_eq!(
                l.r.scratch_lent,
                vec![64],
                "phase {phase}: the services had the block"
            );
            assert!(
                l.m.live.is_empty(),
                "phase {phase}: the module's, collect, scratch and record blocks are free"
            );
            assert_eq!(crate::package::records::module(0).used, 0);
            // the record loads again: nothing of the refused load stayed
            l.r.service = FakeService {
                record: 0,
                skew: 0,
                refuse: None,
            };
            assert_eq!(l.load(PATH.as_ptr()), OK, "phase {phase}");
            assert_eq!(l.r.scratch_lent, vec![64, 64]);
        }
    }
}

#[test]
fn the_scratch_is_freed_after_a_failed_init() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Fails(-9));
        l.r.scratch_bytes = 64;
        assert_ne!(l.load(PATH.as_ptr()), OK);
        assert_eq!(l.r.scratch_lent, vec![64]);
        assert!(
            l.m.live.is_empty(),
            "the scratch goes back with the other blocks"
        );
        assert_eq!(crate::package::records::module(0).used, 0);
    }
}

#[test]
fn a_scratch_the_arena_cannot_give_refuses_the_load_before_init_and_leaves_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        l.r.scratch_bytes = 64;
        // the module's block is the first alloc, the scratch the second
        l.m.fail_alloc = Some(2);
        assert_eq!(l.load(PATH.as_ptr()), E_NOMEM);
        assert!(
            !l.m.log.iter().any(|e| matches!(e, Ev::Init(..))),
            "init never ran"
        );
        assert!(l.r.svc.is_empty(), "no service was told the load began");
        assert!(l.m.live.is_empty());
        assert_eq!(crate::package::records::module(0).used, 0);
        // with room again the same load goes through
        l.m.fail_alloc = None;
        assert_eq!(l.load(PATH.as_ptr()), OK);
    }
}

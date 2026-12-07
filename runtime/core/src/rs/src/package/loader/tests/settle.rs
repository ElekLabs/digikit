//! The block of the arena that `settle` hands the services their key groups in: from the top, freed when they have answered, and none when there is no room.
use super::*;

#[test]
fn a_settle_takes_its_block_for_the_call_and_leaves_the_arena_as_it_was() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        assert_eq!(l.load(PATH.as_ptr()), OK);
        let (held, allocs) = (l.m.held(), l.m.allocs);
        l.number_boot_keys(&[true; BOOT_ROWS], 1);
        assert_eq!(l.m.allocs, allocs + 1, "one block for the groups");
        assert_eq!(l.m.held(), held, "and it is back: no live block is new");
        let asked = l.m.log.iter().rev().find_map(|e| match e {
            Ev::Alloc(_, n) => Some(*n),
            _ => None,
        });
        assert_eq!(
            asked,
            Some(dkrt_abi::service::SettleCtx::backing_bytes(BOOT_ROWS) as u32),
            "the groups of every row of the selection"
        );
    }
}

#[test]
fn a_settle_with_no_room_for_its_block_is_not_made_and_nothing_leaks() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        assert_eq!(l.load(PATH.as_ptr()), OK);
        let held = l.m.held();
        l.m.fail_alloc = Some(l.m.allocs + 1);
        l.number_boot_keys(&[true; BOOT_ROWS], 1);
        assert_eq!(l.m.held(), held);
    }
}

#[test]
fn the_boots_settle_uses_the_block_reserved_before_its_modules_and_frees_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        let (held, allocs) = (l.m.held(), l.m.allocs);
        l.reset_plan();
        l.reserve_boot_settle();
        assert_eq!(l.m.allocs, allocs + 1, "the block is reserved once, first");
        assert_ne!(l.m.held(), held, "and held until the settle");
        assert_eq!(l.load(PATH.as_ptr()), OK);
        let after_load = l.m.allocs;
        l.number_boot_keys(&[true; BOOT_ROWS], 1);
        assert_eq!(
            l.m.allocs, after_load,
            "the settle takes no block of its own"
        );
        assert!(l.boot_settle.is_none());
    }
}

#[test]
fn a_boot_that_cannot_reserve_its_settle_block_tries_again_for_one_at_the_settle() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        let held = l.m.held();
        l.m.fail_alloc = Some(l.m.allocs + 1);
        l.reset_plan();
        l.reserve_boot_settle();
        assert!(l.boot_settle.is_none());
        assert_eq!(l.m.held(), held, "nothing is held");
        let allocs = l.m.allocs;
        l.number_boot_keys(&[true; BOOT_ROWS], 0);
        assert_eq!(l.m.allocs, allocs + 1, "the settle asks for a block itself");
        assert_eq!(l.m.held(), held);
    }
}

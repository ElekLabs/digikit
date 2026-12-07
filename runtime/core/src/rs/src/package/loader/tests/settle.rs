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

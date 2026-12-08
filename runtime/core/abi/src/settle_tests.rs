//! `SettleCtx` over a pointer and a count: the key groups of the modules of the selection, in memory the caller owns.
use crate::service::{SettleCtx, SettleList};

const SVC: u32 = 0x5e7;
const KIND: u32 = 3;

#[test]
fn the_context_holds_the_groups_of_the_modules_it_has_room_for_and_nothing_past_them() {
    let mut room = [[SettleList::EMPTY; SettleCtx::LISTS_MAX]; 2];
    let mut sel = unsafe { SettleCtx::over(room.as_mut_ptr(), room.len()) };
    sel.count = 3;
    sel.add_key(0, SVC, KIND, 11);
    sel.add_key(1, SVC, KIND, 22);
    sel.add_key(2, SVC, KIND, 33);
    assert_eq!(sel.keys_of(0, SVC, KIND), &[11]);
    assert_eq!(sel.keys_of(1, SVC, KIND), &[22]);
    assert!(
        sel.keys_of(2, SVC, KIND).is_empty(),
        "past the room: not handed over"
    );
    assert!(sel.keys_of(99, SVC, KIND).is_empty());
}

#[test]
fn a_context_over_dirty_memory_starts_empty() {
    let mut room = [[SettleList {
        service: SVC,
        kind: KIND,
        n: 3,
        keys: [9; 8],
    }; SettleCtx::LISTS_MAX]; 1];
    let sel = unsafe { SettleCtx::over(room.as_mut_ptr(), 1) };
    assert_eq!(sel.count, 0);
    assert!(sel.keys_of(0, SVC, KIND).is_empty());
}

#[test]
fn a_group_past_the_third_and_a_key_past_the_eighth_are_not_handed_over() {
    let mut room = [[SettleList::EMPTY; SettleCtx::LISTS_MAX]; 1];
    let mut sel = unsafe { SettleCtx::over(room.as_mut_ptr(), 1) };
    for kind in 0..4 {
        sel.add_key(0, SVC, kind, kind + 100);
    }
    assert_eq!(sel.keys_of(0, SVC, 2), &[102]);
    assert!(
        sel.keys_of(0, SVC, 3).is_empty(),
        "a fourth group does not fit"
    );
    for key in 0..10 {
        sel.add_key(0, SVC, 0, key);
    }
    assert_eq!(sel.keys_of(0, SVC, 0), &[100, 0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn the_backing_of_a_selection_is_the_groups_of_each_module() {
    assert_eq!(
        SettleCtx::backing_bytes(dkrt_sdk::BOOT_ROWS),
        dkrt_sdk::BOOT_ROWS * SettleCtx::LISTS_MAX * core::mem::size_of::<SettleList>()
    );
}

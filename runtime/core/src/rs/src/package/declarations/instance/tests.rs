//! The edge: what a call gets by the task it comes from. What is held and given is the owner's own tests.

use super::*;
use crate::test_lock::LOCK;
use dkrt_abi::declared::DeclaredMachine;
use dkrt_sdk::E_NOT_FOUND;

#[test]
fn a_call_from_another_task_than_the_ui_task_is_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    crate::resident_query::reset();
    let mut out = DeclaredMachine::EMPTY;
    // SAFETY: the fake kernel's current task, under the lock.
    let answers = unsafe {
        crate::io::TEST_CURRENT = 1;
        crate::resident_query::note_ui_task();
        let ui = entry(1, 0, Wanted::Machine(&mut out));
        crate::io::TEST_CURRENT = 2;
        let other = entry(1, 0, Wanted::Machine(&mut out));
        crate::io::TEST_CURRENT = 0;
        (ui, other)
    };
    crate::resident_query::reset();
    assert_eq!(answers, (E_NOT_FOUND, E_CONTEXT));
}

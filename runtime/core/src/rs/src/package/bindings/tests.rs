use super::*;
use crate::test_lock::LOCK;
use dkrt_abi::binding::{ActionInfo, BindingRow, SourceKind};

#[test]
fn a_call_from_another_task_than_the_ui_task_is_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    let target = TargetId::new(1, 2);
    let mut info = ActionInfo::EMPTY;
    let mut out = [BindingRow::EMPTY; 1];
    // SAFETY: the fake kernel's current task, under the lock.
    let answers = unsafe {
        crate::io::TEST_CURRENT = 1;
        crate::resident_query::note_ui_task();
        let ui = (
            action(target, &mut info),
            rows(SourceKind::KEY.0, 0, &mut out),
        );
        crate::io::TEST_CURRENT = 2;
        let other = (
            action(target, &mut info),
            rows(SourceKind::KEY.0, 0, &mut out),
            fire(target, 0, true),
        );
        crate::io::TEST_CURRENT = 0;
        (ui, other)
    };
    reset();
    assert_eq!(answers.0, (dkrt_sdk::E_NOT_FOUND, Ok(0)));
    assert_eq!(answers.1, (E_CONTEXT, Err(E_CONTEXT), E_CONTEXT));
}

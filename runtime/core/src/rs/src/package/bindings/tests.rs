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

/// A module's change from the wrong task, or with a wrong argument, is refused by name before anything is read or written.
#[test]
fn a_modules_change_with_a_wrong_argument_or_task_is_refused() {
    use module_calls::{dk_bindings_rebind, dk_bindings_reset, dk_bindings_stores};
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    let keys = [0u8, 16, 0, 22];
    let no_press = [0u8, 16, 0, 0];
    // SAFETY: the fake kernel's current task, under the lock; the sources are four bytes.
    unsafe {
        let rebind = |scope, source: *const u8| dk_bindings_rebind(1, 2, scope, source);
        crate::io::TEST_CURRENT = 1;
        crate::resident_query::note_ui_task();
        assert_eq!(rebind(2, core::ptr::null()), dkrt_sdk::E_RANGE);
        assert_eq!(rebind(0, keys.as_ptr()), dkrt_sdk::proto::E_SET_SCOPE);
        assert_eq!(rebind(2, no_press.as_ptr()), dkrt_sdk::E_CONTRACT);
        // a number that names no key is refused, not cut to the key of its low byte
        for no_key in [[0u8, 16, 0x01, 0x10], [0x01, 0x10, 0, 22], [0, 0, 0, 22]] {
            assert_eq!(rebind(2, no_key.as_ptr()), dkrt_sdk::E_CONTRACT);
        }
        assert_eq!(rebind(2, keys.as_ptr()), dkrt_sdk::E_NOT_FOUND);
        crate::io::TEST_CURRENT = 2;
        assert_eq!(rebind(2, keys.as_ptr()), E_CONTEXT);
        assert_eq!(dk_bindings_reset(1, 2), E_CONTEXT);
        assert_eq!(dk_bindings_stores(), 0);
        crate::io::TEST_CURRENT = 0;
    }
    reset();
}

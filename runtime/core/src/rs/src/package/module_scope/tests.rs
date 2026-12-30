use super::*;

#[test]
fn the_module_is_the_source_through_the_facade_and_the_earlier_source_comes_back() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    crate::dlog::set_source_for_test(0);
    let seen = ModuleScope::run(2, dlog::PHASE_CALLBACK, || {
        (dlog::current_source(), crate::dlog::current_phase())
    });
    assert_eq!(seen, (3, dlog::PHASE_CALLBACK));
    assert_eq!(
        (dlog::current_source(), crate::dlog::current_phase()),
        (0, crate::dlog::PHASE_NONE)
    );
}

#[test]
fn nested_scopes_restore_each_one_in_turn() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    crate::dlog::set_source_for_test(0);
    let (inner, after_inner) = ModuleScope::run(0, dlog::PHASE_TICK, || {
        let inner = ModuleScope::run(4, dlog::PHASE_CALLBACK, dlog::current_source);
        (
            inner,
            (dlog::current_source(), crate::dlog::current_phase()),
        )
    });
    assert_eq!(inner, 5);
    assert_eq!(after_inner, (1, dlog::PHASE_TICK));
    assert_eq!(dlog::current_source(), 0);
}

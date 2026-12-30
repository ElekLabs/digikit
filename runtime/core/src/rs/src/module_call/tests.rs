use super::*;

#[test]
fn the_module_is_the_source_while_its_code_runs_and_the_earlier_source_comes_back() {
    let _g = crate::test_lock::LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    dlog::set_source_for_test(0);
    let seen = ModuleCall::run(2, dlog::PHASE_CALLBACK, || {
        (dlog::current_source(), dlog::current_phase())
    });
    assert_eq!(seen, (3, dlog::PHASE_CALLBACK));
    assert_eq!(
        (dlog::current_source(), dlog::current_phase()),
        (0, dlog::PHASE_NONE)
    );
}

#[test]
fn nested_calls_restore_each_one_in_turn() {
    let _g = crate::test_lock::LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    dlog::set_source_for_test(0);
    let (inner, after_inner) = ModuleCall::run(0, dlog::PHASE_TICK, || {
        let inner = ModuleCall::run(4, dlog::PHASE_CALLBACK, dlog::current_source);
        (inner, (dlog::current_source(), dlog::current_phase()))
    });
    assert_eq!(inner, 5);
    assert_eq!(
        after_inner,
        (1, dlog::PHASE_TICK),
        "the outer module is the source again"
    );
    assert_eq!(dlog::current_source(), 0);
}

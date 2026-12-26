//! Turn dispatch.
use super::*;
use crate::native_page::fake_firmware::*;
use dkrt_test_support::FakeCore;

#[test]
fn turn_dispatch() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let v = FakeView::new();
    let mut m = Module::default();
    let ev = |control, delta, coarse| Event {
        control,
        delta,
        coarse,
        func: false,
    };
    assert_eq!(
        turn(&t, &v, &ev(8, 1, false), &mut m),
        0,
        "PARAM edit runs stock"
    );
    assert_eq!(turn(&t, &v, &ev(1, -2, true), &mut m), 1);
    assert_eq!(m.events, [(0, 9, -2, true)]);
    assert_eq!(*v.invalidated.borrow(), 1);
    assert_eq!(
        turn(&t, &v, &ev(5, 1, false), &mut m),
        1,
        "unused is consumed"
    );
    assert_eq!(m.events.len(), 1);
    assert_eq!(turn(&t, &v, &ev(0, 1, false), &mut m), 0);
    assert_eq!(turn(&t, &v, &ev(9, 1, false), &mut m), 0);
    let mut other = FakeView::new();
    other.index = 0;
    assert_eq!(
        turn(&t, &other, &ev(1, 1, false), &mut m),
        0,
        "not a native page"
    );
}

#[test]
fn a_turn_with_func_held_gives_the_content_the_func_bit() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let v = FakeView::new();
    let mut m = Module::default();
    for func in [false, true] {
        let ev = Event {
            control: 1,
            delta: 1,
            coarse: false,
            func,
        };
        assert_eq!(turn(&t, &v, &ev, &mut m), 1);
    }
    assert_eq!(
        m.flags,
        [0, dkrt_sdk::input::INPUT_FLAG_FUNC],
        "FUNC bit only while FUNC is held"
    );
}

#[test]
fn a_turn_for_a_module_that_is_gone_runs_stock() {
    let core = FakeCore::new();
    let t = table(&core, 0, 1);
    let v = FakeView::new();
    let mut m = Module {
        gone: true,
        ..Module::default()
    };
    let ev = Event {
        control: 1,
        delta: 1,
        coarse: false,
        func: false,
    };
    assert_eq!(turn(&t, &v, &ev, &mut m), 0);
    assert_eq!(*v.invalidated.borrow(), 0);
}

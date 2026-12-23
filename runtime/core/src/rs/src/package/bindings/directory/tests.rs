use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use dkrt_abi::binding::ActionInfo;
use dkrt_test_support::FakeCore;

/// A module `id` loaded in record `rec` at its own base, with these actions and bindings, parsed as the loader parses it.
fn module(
    core: &FakeCore,
    rec: usize,
    id: &[u8],
    actions: &[Act],
    bindings: &[Bind],
) -> ModuleBindings {
    core.load_module(rec as u8 + 1, id);
    core.fake_module_code(0x10000 * (rec as u32 + 1)..0x10000 * (rec as u32 + 1) + SIZE);
    lay_out(0x10000 * (rec as u32 + 1), actions, bindings)
        .parse(id)
        .unwrap()
}

fn two() -> (FakeCore, Directory) {
    let core = FakeCore::new();
    let mut d = Directory::new();
    d.hold(
        0,
        module(
            &core,
            0,
            b"mod/one",
            &[action("open", "Open")],
            &[key("open", 16, 22)],
        ),
    )
    .unwrap();
    d.hold(
        1,
        module(&core, 1, b"mod/two", &[action("solo", "Solo")], &[]),
    )
    .unwrap();
    (core, d)
}

#[test]
fn a_held_module_is_not_read_until_it_is_published() {
    let (_, mut d) = two();
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"mod/one", "open"), &mut info), E_NOT_FOUND);
    assert_eq!(d.revision(), 0);
    d.publish(0);
    assert_eq!(d.action(target(b"mod/one", "open"), &mut info), OK);
    assert_eq!(info.label(), b"Open");
    assert_eq!(d.revision(), 1);
}

#[test]
fn publish_and_withdraw_move_the_revision_once_and_are_safe_to_repeat() {
    let (_, mut d) = two();
    d.publish(0);
    d.publish(0);
    assert_eq!(d.revision(), 1);
    d.withdraw(0);
    assert_eq!(d.revision(), 2);
    d.withdraw(0);
    // a module that never went live leaves no trace when its load fails
    d.withdraw(1);
    d.withdraw(7);
    assert_eq!(d.revision(), 2);
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"mod/one", "open"), &mut info), E_NOT_FOUND);
}

#[test]
fn each_goes_over_the_live_modules_in_load_order_whatever_the_order_they_were_held() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    d.hold(2, module(&core, 2, b"c", &[action("a", "A")], &[]))
        .unwrap();
    d.hold(0, module(&core, 0, b"a", &[action("a", "A")], &[]))
        .unwrap();
    d.hold(1, module(&core, 1, b"b", &[action("a", "A")], &[]))
        .unwrap();
    for rec in [2, 0] {
        d.publish(rec);
    }
    let mut seen = vec![];
    d.each(|owner, _| seen.push(owner.id()));
    assert_eq!(seen, [1, 3]);
}

#[test]
fn a_module_with_no_table_takes_no_slot_and_a_clash_of_module_ids_is_refused() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    d.hold(0, module(&core, 0, b"mod/none", &[], &[])).unwrap();
    d.hold(1, module(&core, 1, b"same", &[action("a", "A")], &[]))
        .unwrap();
    let again = module(&core, 2, b"same", &[action("b", "B")], &[]);
    assert_eq!(
        d.hold(2, again),
        Err(Refusal::of(Table::Module, None, Reason::IdClash))
    );
    // the first one is untouched; the same record holding again replaces itself
    d.publish(1);
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"same", "a"), &mut info), OK);
    d.hold(1, module(&core, 1, b"same", &[action("b", "B")], &[]))
        .unwrap();
    assert_eq!(d.action(target(b"same", "b"), &mut info), E_NOT_FOUND);
}

#[test]
fn the_directory_refuses_a_module_past_its_room_and_takes_it_back_when_one_goes() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    for rec in 0..DIRECTORY_MODULES {
        let id = [b'm', rec as u8];
        d.hold(rec, module(&core, rec % 8, &id, &[action("a", "A")], &[]))
            .unwrap();
    }
    let extra = module(&core, 3, b"extra", &[action("a", "A")], &[]);
    assert_eq!(
        d.hold(DIRECTORY_MODULES, extra.clone()),
        Err(Refusal::of(Table::Module, None, Reason::NoRoom))
    );
    d.withdraw(0);
    assert_eq!(d.hold(DIRECTORY_MODULES, extra), Ok(()));
}

#[test]
fn fire_runs_on_for_a_press_and_off_for_a_release_as_the_module_that_owns_it() {
    let (core, mut d) = two();
    d.publish(0);
    let t = target(b"mod/one", "open");
    assert_eq!(d.fire(&core, t, 3, true), OK);
    assert_eq!(d.fire(&core, t, 3, false), OK);
    // (owner, function, argument, index) of each call the core was asked to make
    assert_eq!(
        *core.module_calls.borrow(),
        [
            (1, 0x10000 + ON as usize, 0x55, 3),
            (1, 0x10000 + OFF as usize, 0x55, 3)
        ]
    );
}

#[test]
fn fire_on_a_target_that_is_gone_or_unknown_runs_nothing() {
    let (core, mut d) = two();
    d.publish(0);
    d.publish(1);
    d.withdraw(1);
    assert_eq!(
        d.fire(&core, target(b"mod/two", "solo"), 0, true),
        E_NOT_FOUND
    );
    assert_eq!(
        d.fire(&core, target(b"mod/one", "ghost"), 0, true),
        E_NOT_FOUND
    );
    assert!(core.module_calls.borrow().is_empty());
}

#[test]
fn an_action_with_no_off_does_nothing_on_a_release_and_is_not_an_error() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let one = Act {
        off: false,
        ..action("go", "Go")
    };
    d.hold(0, module(&core, 0, b"m", &[one], &[])).unwrap();
    d.publish(0);
    assert_eq!(d.fire(&core, target(b"m", "go"), 0, false), OK);
    assert!(core.module_calls.borrow().is_empty());
}

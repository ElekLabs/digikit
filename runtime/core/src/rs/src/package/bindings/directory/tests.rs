use super::*;
use crate::package::bindings::fixture::*;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use core::cell::RefCell;
use dkrt_abi::binding::{ActionInfo, ActionRow, TargetId};
use dkrt_sdk::shortcuts::{MODULE_ACTIONS, MODULE_BINDINGS};
use dkrt_sdk::{limits, E_TABLE_FULL};
use dkrt_test_support::FakeCore;

/// `Directory::fire` over a cell that holds `d` for the call.
fn fire(d: &RefCell<Directory>, core: &FakeCore, t: TargetId, index: u32, down: bool) -> i32 {
    Directory::fire(d, core, t, index, down)
}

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

/// The owners of the live modules, in the directory's order.
fn owners(d: &Directory) -> Vec<u8> {
    d.live().map(|(owner, _)| owner.id()).collect()
}

#[test]
fn live_modules_are_in_the_order_they_were_published_whatever_their_records() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    for (rec, id) in [(0, b"a"), (1, b"b"), (2, b"c")] {
        d.hold(rec, module(&core, rec, id, &[action("a", "A")], &[]))
            .unwrap();
    }
    for rec in [2, 0] {
        d.publish(rec);
    }
    assert_eq!(owners(&d), [3, 1]);
}

#[test]
fn a_module_in_a_freed_low_record_comes_after_the_ones_that_were_working() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let one = |core: &FakeCore, rec, id: &[u8]| {
        module(core, rec, id, &[action("go", "Go")], &[key("go", 16, 22)])
    };
    d.hold(0, one(&core, 0, b"a")).unwrap();
    d.publish(0);
    d.hold(1, one(&core, 1, b"b")).unwrap();
    d.publish(1);
    d.withdraw(0);
    d.hold(0, one(&core, 0, b"c")).unwrap();
    d.publish(0);
    // the first binding of the list keeps keys that clash, and it is still b's
    assert_eq!(owners(&d), [2, 1]);
}

#[test]
fn a_module_loaded_anew_into_its_record_takes_the_last_place() {
    let (core, mut d) = two();
    d.publish(0);
    d.publish(1);
    // a second publish of a live module moves nothing
    d.publish(0);
    assert_eq!(owners(&d), [1, 2]);
    d.hold(
        0,
        module(&core, 0, b"mod/one", &[action("open", "Open")], &[]),
    )
    .unwrap();
    d.publish(0);
    assert_eq!(owners(&d), [2, 1]);
}

#[test]
fn holding_a_record_again_replaces_what_it_held() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    d.hold(1, module(&core, 1, b"same", &[action("a", "A")], &[]))
        .unwrap();
    d.publish(1);
    d.hold(1, module(&core, 1, b"same", &[action("b", "B")], &[]))
        .unwrap();
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"same", "a"), &mut info), E_NOT_FOUND);
    d.publish(1);
    assert_eq!(d.action(target(b"same", "b"), &mut info), OK);
}

#[test]
fn an_emptied_record_answers_nothing() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    d.hold(
        0,
        module(&core, 0, b"m", &[action("a", "A")], &[cc("a", 1)]),
    )
    .unwrap();
    d.publish(0);
    d.hold(0, module(&core, 0, b"m", &[], &[])).unwrap();
    d.publish(0);
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"m", "a"), &mut info), E_NOT_FOUND);
    let d = RefCell::new(d);
    assert_eq!(fire(&d, &core, target(b"m", "a"), 0, true), E_NOT_FOUND);
    assert!(d
        .borrow()
        .live()
        .all(|(_, module)| module.defaults().count() == 0));
    // it came once and went once; the module with no table changes nothing a reader sees
    assert_eq!(d.borrow().revision(), 2);
    d.borrow_mut().withdraw(0);
    assert_eq!(d.borrow().revision(), 2);
}

#[test]
fn a_clash_of_module_ids_is_refused_also_with_a_module_that_has_no_table() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let refused = Err(Refusal::of(Table::Module, None, Reason::IdClash));
    d.hold(0, module(&core, 0, b"same", &[], &[])).unwrap();
    assert_eq!(
        d.hold(1, module(&core, 1, b"same", &[action("a", "A")], &[])),
        refused
    );
    d.hold(2, module(&core, 2, b"other", &[action("a", "A")], &[]))
        .unwrap();
    assert_eq!(d.hold(3, module(&core, 3, b"other", &[], &[])), refused);
    // the first is untouched
    d.publish(2);
    let mut info = ActionInfo::EMPTY;
    assert_eq!(d.action(target(b"other", "a"), &mut info), OK);
}

const NAMES: [&str; 16] = [
    "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "a10", "a11", "a12", "a13", "a14",
    "a15",
];

/// Hold a module in record `rec` with this many actions, key bindings and CC bindings.
fn hold(
    core: &FakeCore,
    d: &mut Directory,
    rec: usize,
    (actions, keys, ccs): (usize, u16, u16),
) -> Result<(), Refusal> {
    let actions: Vec<Act> = NAMES[..actions].iter().map(|id| action(id, id)).collect();
    // every binding has the same keys: one that will clash counts too
    let mut bindings: Vec<Bind> = (0..keys).map(|_| key("a0", 16, 22)).collect();
    bindings.extend((0..ccs).map(|n| cc("a0", n)));
    d.hold(
        rec,
        module(core, rec, &[b'm', rec as u8], &actions, &bindings),
    )
}

#[test]
fn a_module_past_the_actions_of_all_modules_is_refused_and_the_room_returns_after_an_unload() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let each = MODULE_ACTIONS as usize;
    let modules = limits::SHORTCUT_ACTIONS / each;
    for rec in 0..modules {
        hold(&core, &mut d, rec, (each, 0, 0)).unwrap();
        d.publish(rec);
    }
    let over = Refusal::of(Table::Actions, None, Reason::Full);
    assert_eq!(hold(&core, &mut d, modules, (1, 0, 0)), Err(over));
    assert_eq!(over.status(), E_TABLE_FULL);
    assert_eq!(over.log_args()[3], limits::SHORTCUT_ACTIONS as u32);
    // the others are untouched
    d.publish(modules);
    assert_eq!(listed(&d, 0, 64).len(), limits::SHORTCUT_ACTIONS);
    // a module loaded anew into its record does not count against itself
    hold(&core, &mut d, 0, (each, 0, 0)).unwrap();
    d.withdraw(0);
    hold(&core, &mut d, modules, (1, 0, 0)).unwrap();
}

#[test]
fn a_module_past_the_key_bindings_of_all_modules_is_refused_and_other_sources_do_not_count() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let each = MODULE_BINDINGS as u16;
    let modules = limits::SHORTCUT_BINDINGS / usize::from(each);
    for rec in 0..modules {
        hold(&core, &mut d, rec, (1, each, 0)).unwrap();
    }
    let over = Refusal::of(Table::Bindings, None, Reason::Full);
    assert_eq!(hold(&core, &mut d, modules, (1, 1, 0)), Err(over));
    assert_eq!(over.log_args()[3], limits::SHORTCUT_BINDINGS as u32);
    hold(&core, &mut d, modules, (1, 0, each)).unwrap();
    d.withdraw(0);
    hold(&core, &mut d, modules + 1, (1, 1, 0)).unwrap();
}

#[test]
fn fire_runs_on_for_a_press_and_off_for_a_release_as_the_module_that_owns_it() {
    let (core, mut d) = two();
    d.publish(0);
    let t = target(b"mod/one", "open");
    let d = RefCell::new(d);
    assert_eq!(fire(&d, &core, t, 3, true), OK);
    assert_eq!(fire(&d, &core, t, 3, false), OK);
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
    let d = RefCell::new(d);
    assert_eq!(
        fire(&d, &core, target(b"mod/two", "solo"), 0, true),
        E_NOT_FOUND
    );
    assert_eq!(
        fire(&d, &core, target(b"mod/one", "ghost"), 0, true),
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
    let d = RefCell::new(d);
    assert_eq!(fire(&d, &core, target(b"m", "go"), 0, false), OK);
    assert!(core.module_calls.borrow().is_empty());
}

#[test]
fn a_numbered_action_runs_for_its_numbers_and_refuses_any_other() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    let numbered = Act {
        count: 16,
        ..action("set", "Set")
    };
    let plain = action("go", "Go");
    d.hold(0, module(&core, 0, b"m", &[numbered, plain], &[]))
        .unwrap();
    d.publish(0);
    let d = RefCell::new(d);
    let set = target(b"m", "set");
    assert_eq!(fire(&d, &core, set, 15, true), OK);
    assert_eq!(core.module_calls.borrow().len(), 1);
    assert_eq!(fire(&d, &core, set, 16, true), E_RANGE);
    assert_eq!(fire(&d, &core, set, 16, false), E_RANGE);
    assert_eq!(core.module_calls.borrow().len(), 1);
    // a plain action takes the place of a key in its group, as before
    assert_eq!(fire(&d, &core, target(b"m", "go"), 16, true), OK);
    assert_eq!(core.module_calls.borrow().len(), 2);
}

#[test]
fn a_call_resolved_before_its_module_was_reloaded_runs_nothing() {
    let (core, mut d) = two();
    d.publish(0);
    let t = target(b"mod/one", "open");
    let call = d.resolve(&core, t, 0, true).unwrap().unwrap();
    // another file goes into the record before the call runs
    core.load_module(1, b"mod/next");
    assert_eq!(call.call(&core, 0), E_NOT_FOUND);
    assert!(core.module_calls.borrow().is_empty());
}

/// The actions from the `from`th on, at most `room`: each row's record, target and label.
fn listed(d: &Directory, from: usize, room: usize) -> Vec<(u8, TargetId, String)> {
    let mut out = vec![ActionRow::EMPTY; room];
    let n = d.actions(None, from, &mut out);
    out[..n]
        .iter()
        .map(|r| {
            let end = r.label.iter().position(|&b| b == 0).unwrap();
            let label = String::from_utf8(r.label[..end].to_vec()).unwrap();
            (r.owner.id(), r.target, label)
        })
        .collect()
}

#[test]
fn actions_are_listed_in_load_order_and_paged_the_unbound_ones_too() {
    let core = FakeCore::new();
    let mut d = Directory::new();
    // `a` is held last and sits in the earlier record; `solo` and `mute` have no binding
    let b = [action("solo", "Solo")];
    d.hold(2, module(&core, 2, b"b", &b, &[])).unwrap();
    let a = [action("open", "Open"), action("mute", "Mute")];
    d.hold(0, module(&core, 0, b"a", &a, &[key("open", 16, 22)]))
        .unwrap();
    assert!(listed(&d, 0, 8).is_empty(), "held is not listed");
    d.publish(0);
    d.publish(2);
    let all = [
        (1, target(b"a", "open"), "Open".to_string()),
        (1, target(b"a", "mute"), "Mute".to_string()),
        (3, target(b"b", "solo"), "Solo".to_string()),
    ];
    assert_eq!(listed(&d, 0, 8), all);
    // pages of two, across the module boundary, and past the end
    assert_eq!(listed(&d, 0, 2), all[..2]);
    assert_eq!(listed(&d, 2, 2), all[2..]);
    assert_eq!(listed(&d, 1, 2), all[1..]);
    assert!(listed(&d, 3, 2).is_empty());
    assert!(listed(&d, 0, 0).is_empty());
}

#[test]
fn a_withdrawn_module_s_actions_are_no_longer_listed() {
    let (_, mut d) = two();
    d.publish(0);
    d.publish(1);
    assert_eq!(listed(&d, 0, 8).len(), 2);
    d.withdraw(0);
    assert_eq!(
        listed(&d, 0, 8),
        [(2, target(b"mod/two", "solo"), "Solo".to_string())]
    );
}

/// An action with a key and a key group as defaults takes a group, and the device lacks it only when it has none of the declared groups, whichever default comes first.
#[test]
fn a_group_is_missing_only_when_the_device_has_none_of_the_declared_ones() {
    let core = FakeCore::new();
    let device = dkrt_abi::profiles::ALL[0];
    let group = |n: u16| dkrt_abi::profiles::KEY_GROUP_BASE as u16 + n;
    let mut d = Directory::new();
    let actions = [action("has", "Has"), action("lacks", "Lacks")];
    let bindings = [
        key("has", 16, 22),
        key("has", 16, group(2)),
        key("lacks", 16, 23),
        key("lacks", 16, group(6)),
    ];
    d.hold(0, module(&core, 0, b"mod/one", &actions, &bindings))
        .unwrap();
    d.publish(0);
    let mut out = [ActionRow::EMPTY; 2];
    assert_eq!(d.actions(Some(&device), 0, &mut out), 2);
    assert_eq!(
        out.map(|r| (r.group, r.no_group)),
        [(true, false), (true, true)]
    );
}

//! The calls a module makes (`dk_shortcuts_*`): what they fill, who may capture, and what each refusal is.
mod support;

use dkrt_abi::binding::{layer, BindingRow, SourceKind, TargetId};
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_abi::provider::{name_hash, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::keys::{NO, TRK, YES};
use dkrt_sdk::logk;
use dkrt_sdk::{E_CONTEXT, E_CONTRACT, E_NOT_FOUND, E_RANGE};
use dkrt_svc_shortcuts::module_calls::{
    CaptureResult, Entry, CAPTURE_CLASH, MARK_CHANGED, MARK_CLASH, MARK_GROUP, MARK_INACTIVE,
    MARK_NO_GROUP, MARK_NO_ROOM, MARK_PAGE_ONLY, MARK_STOCK,
};
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_test_support::{start_boxed, FakeCore, OwnerBox, ServiceCall};
use support::{
    act, core_with_table, owner, session, target, unbound, Act, FakeRoutine, Modules, Owner,
};

fn started(modules: &[(u8, &[Act])]) -> (FakeCore, OwnerBox<Owner>, Modules) {
    let mut core = core_with_table();
    core.device = dkrt_abi::profiles::ALL[0].id;
    let mut s = start_boxed::<Owner>(&core).unwrap();
    let mut m = Modules::default();
    for (owner, acts) in modules {
        m.load(&core, *owner, acts);
    }
    s.refresh(&core);
    FakeRoutine::answer(None);
    (core, s, m)
}

fn entry(size: usize) -> Entry {
    Entry {
        size: size as u32,
        module: 0,
        action: 0,
        hold: 0,
        press: 0,
        press_count: 0,
        marks: 0,
        pad: [0; 2],
        label: [0; 24],
        module_name: [0; 32],
    }
}

fn list(s: &Owner, core: &FakeCore, first: u32, max: usize) -> Vec<Entry> {
    let mut out = vec![entry(core::mem::size_of::<Entry>()); max];
    let n = unsafe { s.list_into(core, first, out.as_mut_ptr(), max as u32) }.unwrap();
    out.truncate(n);
    out
}

/// The page of module `id` is on top.
fn page_of(id: u8) {
    FakeRoutine::answer(Some(TopPage::new(
        owner(id),
        name_hash("page"),
        0,
        0,
        false,
    )));
}

fn result(s: &Owner, core: &FakeCore) -> CaptureResult {
    let mut out = CaptureResult {
        size: core::mem::size_of::<CaptureResult>() as u32,
        phase: 0xff,
        flags: 0,
        press_count: 0,
        pad: 0,
        hold: 0,
        press: 0,
        source: [0; 4],
        stock_name: [0; 16],
    };
    unsafe { s.capture_into(core, &mut out) }.unwrap();
    out
}

#[test]
fn the_list_gives_each_action_with_its_module_its_keys_and_its_marks() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[
        (
            1,
            &[act("first", TRK, YES).on_page("page"), unbound("loose")],
        ),
        (2, &[act("second", TRK, YES)]),
    ]);
    let rows = list(&s, &core, 0, 8);
    assert_eq!(rows.len(), 3);
    let first = rows[0];
    assert_eq!((first.module, first.action), (1, name_hash("first")));
    assert_eq!(
        (
            u32::from(first.hold),
            u32::from(first.press),
            first.press_count
        ),
        (TRK, YES, 1)
    );
    assert!(first.module_name.starts_with(b"test/module\0"));
    assert!(first.label.starts_with(b"first\0"));
    assert_eq!(
        first.marks & (MARK_PAGE_ONLY | MARK_CHANGED),
        MARK_PAGE_ONLY
    );
    assert_eq!((rows[1].press_count, rows[1].marks), (0, 0));
    // TRK+YES of a page wins on its page; the global one of another module is not clashed by it
    assert_eq!(rows[2].marks & MARK_CLASH, 0);
    // a window: the next page starts where the last one ended, and the end is empty
    assert_eq!(list(&s, &core, 2, 8), rows[2..]);
    assert_eq!(list(&s, &core, 3, 8), []);
}

#[test]
fn an_action_is_listed_under_the_modules_name_and_says_whether_it_takes_a_key_group() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[
        (1, &[act("one", TRK, YES)]),
        (
            2,
            &[
                act("bank", TRK, KEY_GROUP_BASE + 2),
                act("lacking", TRK, KEY_GROUP_BASE + 6),
            ],
        ),
    ]);
    core.titles.borrow_mut().push((2, b"Mantra".to_vec()));
    let rows = list(&s, &core, 0, 8);
    // a file without a name keeps its id
    assert!(rows[0].module_name.starts_with(b"test/module\0"));
    assert!(rows[1].module_name.starts_with(b"Mantra\0"));
    let shape: Vec<u8> = rows
        .iter()
        .map(|r| r.marks & (MARK_GROUP | MARK_NO_GROUP))
        .collect();
    assert_eq!(shape, [0, MARK_GROUP, MARK_GROUP | MARK_NO_GROUP]);
}

#[test]
fn a_clash_a_users_choice_and_a_stock_combination_are_marked() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[
        (1, &[act("a", TRK, YES).chosen(layer::PROJECT)]),
        (2, &[act("b", TRK, YES)]),
    ]);
    let rows = list(&s, &core, 0, 8);
    assert_eq!(rows[0].marks & MARK_CHANGED, MARK_CHANGED);
    assert_eq!(rows[1].marks & (MARK_CLASH | MARK_CHANGED), MARK_CLASH);
    let keys = dkrt_sdk::key_pair::KeyPair::new(
        TRK as u8,
        dkrt_sdk::key_range::KeyRange::single(YES as u8),
    );
    let stock = dkrt_abi::stock_combo::stock_action(core.device, &keys).is_some();
    assert_eq!(rows[0].marks & MARK_STOCK != 0, stock);
}

#[test]
fn a_wrong_size_a_null_pointer_and_another_task_are_refused() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[(1, &[act("a", TRK, YES)])]);
    let mut out = [entry(4)];
    let list_into =
        |core: &FakeCore, out: *mut Entry, max| unsafe { s.list_into(core, 0, out, max) };
    assert_eq!(list_into(&core, out.as_mut_ptr(), 1), Err(E_CONTRACT));
    assert_eq!(list_into(&core, core::ptr::null_mut(), 1), Err(E_RANGE));
    assert_eq!(list_into(&core, out.as_mut_ptr(), 0), Err(E_RANGE));
    assert_eq!(out[0], entry(4));
    assert_eq!(
        unsafe { s.capture_into(&core, core::ptr::null_mut()) },
        Err(E_RANGE)
    );
    core.other_task.set(true);
    assert_eq!(list_into(&core, out.as_mut_ptr(), 1), Err(E_CONTEXT));
    assert_eq!(
        unsafe { s.capture_into(&core, core::ptr::null_mut()) },
        Err(E_CONTEXT)
    );
}

#[test]
fn only_the_module_whose_page_is_on_top_captures() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _) = started(&[(1, &[act("a", TRK, YES)]), (2, &[])]);
    let a: TargetId = target(1, "a");
    let waiting = 1;
    // no module code, no page, another module's page
    for (source, page) in [(0, Some(2)), (2, None), (2, Some(1))] {
        core.source.set(source);
        match page {
            Some(id) => page_of(id),
            None => FakeRoutine::answer(None),
        }
        assert_eq!(s.capture_by_module(&core, a), Err(E_CONTEXT));
        assert_eq!(result(&s, &core).phase, 0);
    }
    core.source.set(2);
    page_of(2);
    assert_eq!(
        s.capture_by_module(&core, target(1, "gone")),
        Err(E_NOT_FOUND)
    );
    assert_eq!(s.capture_by_module(&core, a), Ok(()));
    assert_eq!(s.capture_by_module(&core, a), Ok(()));
    assert_eq!(result(&s, &core).phase, waiting);
    core.other_task.set(true);
    s.cancel_by_module(&core);
    core.other_task.set(false);
    assert_eq!(result(&s, &core).phase, waiting);
    s.cancel_by_module(&core);
    s.cancel_by_module(&core);
    assert_eq!(result(&s, &core).phase, 0);
}

#[test]
fn another_module_neither_reads_nor_ends_a_capture() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _) = started(&[(1, &[act("a", TRK, YES)]), (2, &[])]);
    core.source.set(2);
    page_of(2);
    assert_eq!(s.capture_by_module(&core, target(1, "a")), Ok(()));
    for source in [0, 1] {
        core.source.set(source);
        let mut out = CaptureResult {
            size: core::mem::size_of::<CaptureResult>() as u32,
            phase: 0xff,
            flags: 0,
            press_count: 0,
            pad: 0,
            hold: 0,
            press: 0,
            source: [0; 4],
            stock_name: [0; 16],
        };
        assert_eq!(unsafe { s.capture_into(&core, &mut out) }, Err(E_CONTEXT));
        assert_eq!(out.phase, 0xff);
        s.cancel_by_module(&core);
    }
    core.source.set(2);
    assert_eq!(result(&s, &core).phase, 1);
}

/// A page that closes, or goes with its unloaded module, ends its capture at the next UI pass, with no key pressed.
#[test]
fn a_capture_ends_when_its_page_is_gone() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _) = started(&[(1, &[act("a", TRK, YES)]), (2, &[])]);
    core.source.set(2);
    page_of(2);
    assert_eq!(s.capture_by_module(&core, target(1, "a")), Ok(()));
    Ticker::tick(&mut *s, &core, tick_phase::EARLY);
    assert_eq!(result(&s, &core).phase, 1);
    FakeRoutine::answer(None);
    Ticker::tick(&mut *s, &core, tick_phase::EARLY);
    assert_eq!(result(&s, &core).phase, 0);
}

#[test]
fn a_captured_chord_comes_with_its_source_and_its_checks() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _) = started(&[(1, &[act("a", TRK, YES), unbound("b")])]);
    core.source.set(1);
    page_of(1);
    s.capture_by_module(&core, target(1, "b")).unwrap();
    let p = &dkrt_abi::profiles::ALL[0];
    session::key(&mut s, p, &core, TRK, 0);
    session::key(&mut s, p, &core, YES, 0);
    let got = result(&s, &core);
    assert_eq!(
        (
            got.phase,
            u32::from(got.hold),
            u32::from(got.press),
            got.press_count
        ),
        (2, TRK, YES, 1)
    );
    assert_eq!(got.source, [0, TRK as u8, 0, YES as u8]);
    assert_eq!(got.flags & CAPTURE_CLASH, CAPTURE_CLASH);
}

/// Every action is listed, also one with no keys, with its page and the keys of a key group as they are on the device.
#[test]
fn an_action_is_listed_with_its_page_and_the_keys_of_its_group() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[
        (3, &[act("pads", YES, KEY_GROUP_BASE + 1).on_page("page")]),
        (5, &[unbound("loose")]),
    ]);
    let group = dkrt_abi::platform::DeviceProfile::by_id(core.device)
        .unwrap()
        .key_group(KEY_GROUP_BASE + 1)
        .unwrap();
    let rows = list(&s, &core, 0, 8);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].hold, rows[0].press, rows[0].press_count),
        (YES as u16, u16::from(group.first), group.count)
    );
    assert_eq!(rows[0].marks & MARK_PAGE_ONLY, MARK_PAGE_ONLY);
    assert_eq!(
        (rows[1].module, rows[1].press_count, rows[1].marks),
        (5, 0, 0)
    );
}

#[test]
fn a_clash_leaves_with_the_module_that_kept_the_keys() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, mut m) = started(&[
        (3, &[act("first", TRK, YES)]),
        (5, &[act("second", TRK, YES)]),
    ]);
    let rows = list(&s, &core, 0, 8);
    assert_eq!(rows[0].marks & MARK_CLASH, 0);
    assert_eq!(rows[1].marks & (MARK_CLASH | MARK_INACTIVE), MARK_CLASH);
    m.unload(&core, 3);
    s.refresh(&core);
    let after = list(&s, &core, 0, 8);
    assert_eq!(after.len(), 1, "the module that unloaded left the list");
    assert_eq!(after[0].marks & MARK_CLASH, 0);
}

#[test]
fn a_key_the_device_lacks_is_inactive_and_not_clashed() {
    let _g = dkrt_test_support::contract::locked();
    let (core, s, _) = started(&[(3, &[act("lacking", TRK, KEY_GROUP_BASE + 40)])]);
    assert_eq!(
        list(&s, &core, 0, 8)[0].marks & (MARK_CLASH | MARK_INACTIVE),
        MARK_INACTIVE
    );
}

/// A module loaded after the user's bindings can declare more than the table has room for: the action past it keeps its keys and is marked, never dropped from the list unsaid.
#[test]
fn an_action_whose_binding_is_past_the_table_is_marked_with_its_keys() {
    let _g = dkrt_test_support::contract::locked();
    let mut full = act("many", TRK, 1);
    for press in 2..=dkrt_sdk::limits::SHORTCUT_BINDINGS as u32 {
        full = full.also(TRK, press);
    }
    let (core, s, _) = started(&[(3, &[full]), (5, &[act("late", TRK, NO)])]);
    let late = list(&s, &core, 0, 8).pop().unwrap();
    assert_eq!(late.marks & MARK_NO_ROOM, MARK_NO_ROOM);
    assert_eq!(
        (late.hold, late.press, late.press_count),
        (TRK as u16, NO as u16, 1)
    );
}

/// The user's keys alone can be more than the table holds (the values of a module that comes back, or this project's beside every project's): the same mark and log as for a default.
#[test]
fn a_user_binding_past_the_table_is_marked_and_logged_as_a_default_is() {
    let _g = dkrt_test_support::contract::locked();
    let (core, mut s, _) = started(&[(3, &[unbound("many")]), (5, &[unbound("late")])]);
    let row = |id, name, press: u32| {
        (
            SourceKind::KEY.0,
            BindingRow {
                source: [0, TRK as u8, 0, press as u8],
                target: target(id, name),
                owner: owner(id),
                layer: layer::ALL_PROJECTS,
            },
        )
    };
    let mut saved: Vec<_> = (1..=dkrt_sdk::limits::SHORTCUT_BINDINGS as u32)
        .map(|press| row(3, "many", press))
        .collect();
    saved.push(row(5, "late", NO));
    core.set_bindings(100, &saved, None);
    s.refresh(&core);
    let late = list(&s, &core, 0, 8).pop().unwrap();
    assert_eq!(late.marks & MARK_NO_ROOM, MARK_NO_ROOM);
    let logged = core.calls().iter().any(|c| {
        matches!(c, ServiceCall::Log { kind, args, .. } if *kind == logk::SHORTCUT_NO_ROOM && args[0] == 5)
    });
    assert!(logged);
}

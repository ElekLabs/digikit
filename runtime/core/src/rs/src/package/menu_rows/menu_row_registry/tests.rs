use super::*;
use crate::package::menu_rows::TextAt;
use dkrt_test_support::FakeCore;

fn owner(record: usize) -> ModuleOwner {
    ModuleOwner::of_record(record).unwrap()
}

const CODE: u32 = 0x10000;

/// A core with the records `0..5` loaded and their module code at `CODE`.
fn core() -> FakeCore {
    let core = FakeCore::new();
    for rec in 0..5 {
        core.load_module(owner(rec).id(), b"mod/x");
    }
    core.fake_module_code(CODE..CODE + 0x100);
    core
}

/// A row with `sel` to tell the rows apart.
fn row(sel: u8) -> MenuRow {
    MenuRow {
        open: CODE + 2 * u32::from(sel),
        arg: u32::from(sel),
        text: TextAt::Name(sel),
    }
}

fn shown(registry: &MenuRowRegistry) -> Vec<TextAt> {
    (0..registry.count())
        .map(|i| registry.row(i).unwrap().1)
        .collect()
}

#[test]
fn rows_show_in_the_order_they_were_published_and_each_verb_is_safe_to_repeat() {
    let core = core();
    let mut registry = MenuRowRegistry::new();
    for rec in 0..3 {
        registry.hold(&core, owner(rec), 1, row(rec as u8)).unwrap();
    }
    assert_eq!((registry.count(), registry.revision()), (0, 0));
    // a record with a DSP part goes live after a later one
    registry.publish(owner(1));
    registry.publish(owner(0));
    registry.publish(owner(1));
    assert_eq!(shown(&registry), [TextAt::Name(1), TextAt::Name(0)]);
    assert_eq!(registry.revision(), 2);
    // a row that never went live leaves without a change
    registry.withdraw(owner(2));
    assert_eq!(registry.revision(), 2);
    registry.withdraw(owner(1));
    registry.withdraw(owner(1));
    assert_eq!(shown(&registry), [TextAt::Name(0)]);
    assert_eq!(registry.revision(), 3);
}

#[test]
fn open_runs_the_module_of_the_exact_key_and_nothing_for_a_stale_one() {
    let core = core();
    let registry = RefCell::new(MenuRowRegistry::new());
    let hold = |core: &FakeCore| {
        let mut r = registry.borrow_mut();
        r.hold(core, owner(4), 77, row(5)).unwrap();
        r.publish(owner(4));
    };
    hold(&core);
    let first = registry.borrow().row(0).unwrap().0;
    assert_eq!(MenuRowRegistry::open(&registry, &core, first), 0);
    let calls = core.module_calls.borrow().len();
    assert_eq!(core.module_calls.borrow()[0].0, owner(4).id());
    // the file is loaded again: the same path, another generation
    core.unload_module(owner(4).id());
    core.load_module(owner(4).id(), b"mod/x");
    hold(&core);
    let second = registry.borrow().row(0).unwrap().0;
    assert_eq!(first.path(), second.path());
    assert_ne!(first, second);
    assert_eq!(MenuRowRegistry::open(&registry, &core, first), E_NOT_FOUND);
    assert_eq!(core.module_calls.borrow().len(), calls);
}

#[test]
fn a_key_stays_stale_when_its_file_comes_back_in_another_record_at_the_same_generation() {
    let core = FakeCore::new();
    core.fake_module_code(CODE..CODE + 0x100);
    let registry = RefCell::new(MenuRowRegistry::new());
    let load = |record: usize, path: u32| {
        core.load_module(owner(record).id(), b"mod/x");
        let mut r = registry.borrow_mut();
        r.hold(&core, owner(record), path, row(1)).unwrap();
        r.publish(owner(record));
    };
    load(0, 77);
    let first = registry.borrow().row(0).unwrap().0;
    // the file leaves record 0, another takes it, and the first comes back in an unused record
    core.unload_module(owner(0).id());
    registry.borrow_mut().withdraw(owner(0));
    load(0, 88);
    load(1, 77);
    assert_eq!(registry.borrow().row(1).unwrap().0.path(), first.path());
    assert_eq!(MenuRowRegistry::open(&registry, &core, first), E_NOT_FOUND);
    assert!(core.module_calls.borrow().is_empty());
}

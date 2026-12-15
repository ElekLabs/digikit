//! `ModuleTables`: the actions and default key bindings of the module that is attaching, read from its header items (`CoreApi::header_items`) and the entries in its image.
use dkrt_abi::provider::{Consumer, ConsumerId};
use dkrt_svc_shortcuts::tables::ModuleTables;
use dkrt_test_support::FakeCore;

mod support;
use support::declared::{binding, entry, header, id, trigger, value, BASE};

/// A consumer whose image is at `BASE`, the module at selection index `sel` loading (`boot_index`).
fn attaching(core: &FakeCore, sel: u32, owner: u8) -> Consumer<'static> {
    core.boot_index.set(sel);
    // SAFETY: no section: a module with no records
    unsafe { Consumer::of_section(ConsumerId::new(owner), core::ptr::null(), BASE) }
}

#[test]
fn both_tables_of_the_module_are_read_with_the_callbacks_of_each_trigger() {
    let core = FakeCore::new();
    core.load_module(2, b"demo");
    header(
        &core,
        1,
        &[trigger("mantra", 0x100), value("density", 0x140, 0, 32)],
        &[binding("mantra", 0x200, 1, 5)],
    );
    entry(&core, 0x100, 40, 0x7000, 0x7010, 0x55);
    let c = attaching(&core, 1, 2);
    let t = ModuleTables::of(&core, &c);

    let mut actions = vec![];
    t.actions(|a| actions.push(a)).unwrap();
    assert_eq!(actions.len(), 2);
    let (mantra, density) = (&actions[0], &actions[1]);
    assert_eq!((mantra.owner(), mantra.id()), (2, id("mantra")));
    assert!(mantra.is_trigger());
    assert_eq!(&mantra.label()[..6], b"MANTRA");
    let (on, off) = (mantra.on().unwrap(), mantra.off().unwrap());
    assert_eq!((on.address(), off.address()), (0x7000, 0x7010));
    assert_eq!((on.arg() as usize, on.owner()), (0x55, 2));
    assert!(!density.is_trigger());
    assert_eq!(density.range(), (0, 32));
    assert!(
        density.on().is_none() && density.off().is_none(),
        "a value action has no callback a service can run"
    );

    let mut bindings = vec![];
    t.key_bindings(|b| bindings.push(b)).unwrap();
    assert_eq!(bindings.len(), 1);
    assert_eq!(
        (
            bindings[0].action(),
            bindings[0].hold(),
            bindings[0].press()
        ),
        (id("mantra"), 1, 5)
    );
}

#[test]
fn an_entry_larger_than_this_reader_knows_is_read_by_the_fields_it_knows() {
    let core = FakeCore::new();
    header(&core, 0, &[trigger("go", 0x80)], &[]);
    // a later SDK appended a field: `size` 48
    entry(&core, 0x80, 48, 0x7100, 0x7110, 0x66);
    core.mem.borrow_mut().insert(BASE + 0x80 + 40, 0xdead);
    let c = attaching(&core, 0, 1);
    let mut got = vec![];
    ModuleTables::of(&core, &c)
        .actions(|a| got.push(a))
        .unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].on().unwrap().address(), 0x7100);
    assert_eq!(got[0].off().unwrap().arg() as usize, 0x66);
}

#[test]
fn an_entry_smaller_than_this_reader_knows_has_no_field_past_its_size() {
    let core = FakeCore::new();
    header(&core, 0, &[trigger("go", 0x80)], &[]);
    // an older SDK: the entry ends after `on` (size 28), and the words after it are other data
    entry(&core, 0x80, 28, 0x7100, 0x7110, 0x66);
    let c = attaching(&core, 0, 1);
    let mut got = vec![];
    ModuleTables::of(&core, &c)
        .actions(|a| got.push(a))
        .unwrap();
    let a = &got[0];
    assert_eq!(a.on().unwrap().address(), 0x7100);
    assert!(a.off().is_none());
    assert_eq!(a.on().unwrap().arg() as usize, 0, "no `arg` field: null");
}

#[test]
fn a_module_without_tables_and_another_modules_tables_give_nothing() {
    let core = FakeCore::new();
    header(
        &core,
        3,
        &[trigger("go", 0x80)],
        &[binding("go", 0x90, 1, 5)],
    );
    entry(&core, 0x80, 40, 0x7100, 0, 0);
    // module 0 declares nothing; the tables of selection index 3 are not its
    let c = attaching(&core, 0, 1);
    let t = ModuleTables::of(&core, &c);
    let (mut a, mut b) = (0, 0);
    t.actions(|_| a += 1).unwrap();
    t.key_bindings(|_| b += 1).unwrap();
    assert_eq!((a, b), (0, 0));
    // no module is loading at all
    let c = attaching(&core, u32::MAX, 1);
    ModuleTables::of(&core, &c).actions(|_| a += 1).unwrap();
    assert_eq!(a, 0);
}

#[test]
fn a_table_over_the_module_limit_is_refused_not_read_as_empty() {
    let core = FakeCore::new();
    // one action more than a module may declare: the planner would not have accepted such a table, so the copy has no room and the answer is an error, not "no actions"
    let n = dkheader::MODULE_ACTIONS as usize + 1;
    core.set_header_items(
        0,
        dkheader::tag::ACTIONS,
        n,
        &vec![0u8; n * dkheader::ACTION_BYTES],
    );
    let c = attaching(&core, 0, 1);
    assert_eq!(
        ModuleTables::of(&core, &c).actions(|_| unreachable!()),
        Err(dkrt_sdk::E_TABLE_FULL)
    );
}

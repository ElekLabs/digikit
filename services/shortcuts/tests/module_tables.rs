//! `ModuleTables`: the actions and default key bindings of the module that is attaching, read from the loaded module: its tables are found through its exports
//! (`CoreApi::header_items`), the entries and strings are read from its image.
use dkrt_abi::provider::{Consumer, ConsumerId};
use dkrt_svc_shortcuts::tables::ModuleTables;
use dkrt_test_support::FakeCore;

mod support;
use support::declared::{
    binding, entry, header, header_in, id, put32, scoped, trigger, value, Image, BASE, SIZE,
};

/// A consumer whose image is at `BASE` and `SIZE` bytes long, the module at selection index `sel` loading (`boot_index`).
fn attaching(core: &FakeCore, sel: u32, owner: u8) -> Consumer<'static> {
    core.boot_index.set(sel);
    // a damaged module is refused without a read outside its image
    core.forbid_reads_outside(BASE, SIZE);
    // SAFETY: no section: a module with no records
    unsafe { Consumer::of_section(ConsumerId::new(owner), core::ptr::null(), BASE, SIZE) }
}

#[test]
fn both_tables_of_the_module_are_read_with_the_callbacks_of_each_trigger() {
    let core = FakeCore::new();
    core.fake_module_code(0x7000..0x8000);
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
    assert_eq!((on.address().get(), off.address().get()), (0x7000, 0x7010));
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
    core.fake_module_code(0x7000..0x8000);
    header(&core, 0, &[trigger("go", 0x80)], &[]);
    // a later SDK appended a field after `scope`: `size` 48
    entry(&core, 0x80, 48, 0x7100, 0x7110, 0x66);
    core.mem.borrow_mut().insert(BASE + 0x80 + 44, 0xdead);
    let c = attaching(&core, 0, 1);
    let mut got = vec![];
    ModuleTables::of(&core, &c)
        .actions(|a| got.push(a))
        .unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].on().unwrap().address().get(), 0x7100);
    assert_eq!(got[0].off().unwrap().arg() as usize, 0x66);
}

#[test]
fn an_entry_smaller_than_version_1_is_refused_as_damaged_and_none_of_its_module_is_delivered() {
    let core = FakeCore::new();
    core.fake_module_code(0x7000..0x8000);
    // an entry of 28 bytes (it ends after `on`) is no entry any SDK made: the packer refuses it too
    let image = Image {
        action_stride: 28,
        ..Image::at(BASE)
    };
    header_in(&core, &image, 0, &[trigger("go", 0x80)], &[]);
    let c = attaching(&core, 0, 1);
    assert_eq!(
        ModuleTables::of(&core, &c).actions(|_| unreachable!()),
        Err(dkrt_sdk::E_FORMAT)
    );
    let image = Image {
        binding_stride: 8,
        ..Image::at(BASE)
    };
    header_in(&core, &image, 0, &[], &[binding("go", 0x90, 1, 5)]);
    assert_eq!(
        ModuleTables::of(&core, &c).key_bindings(|_| unreachable!()),
        Err(dkrt_sdk::E_FORMAT)
    );
}

#[test]
fn a_count_at_a_two_byte_aligned_address_is_read_whole() {
    let core = FakeCore::new();
    core.fake_module_code(0x7000..0x8000);
    let image = Image {
        count_skew: 2,
        ..Image::at(BASE)
    };
    header_in(
        &core,
        &image,
        0,
        &[trigger("one", 0x100), trigger("two", 0x100)],
        &[
            binding("one", 0x300, 1, 5),
            binding("two", 0x300, 1, 6),
            binding("two", 0x300, 2, 7),
        ],
    );
    let c = attaching(&core, 0, 1);
    let t = ModuleTables::of(&core, &c);
    let (mut a, mut b) = (0, 0);
    t.actions(|_| a += 1).unwrap();
    t.key_bindings(|_| b += 1).unwrap();
    assert_eq!((a, b), (2, 3));
}

#[test]
fn an_entry_larger_than_version_1_is_stepped_over_by_its_own_size() {
    let core = FakeCore::new();
    core.fake_module_code(0x7000..0x8000);
    // a later SDK appended 8 bytes to the entry: the second entry is 48 bytes after the first
    let image = Image {
        action_stride: 48,
        binding_stride: 20,
        ..Image::at(BASE)
    };
    header_in(
        &core,
        &image,
        0,
        &[trigger("a", 0x100), trigger("b", 0x100)],
        &[binding("a", 0x300, 1, 5), binding("b", 0x300, 2, 6)],
    );
    entry(&core, 0x100, 48, 0x7000, 0x7010, 0x11);
    entry(&core, 0x100 + 48, 48, 0x7100, 0x7110, 0x22);
    put32(&core, BASE + 0x100 + 44, 0xdead);
    let c = attaching(&core, 0, 1);
    let t = ModuleTables::of(&core, &c);
    let mut actions = vec![];
    t.actions(|a| actions.push(a)).unwrap();
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].id(), id("a"));
    assert_eq!(actions[1].id(), id("b"));
    assert_eq!(actions[1].on().unwrap().address().get(), 0x7100);
    assert_eq!(actions[1].on().unwrap().arg() as usize, 0x22);
    let mut bindings = vec![];
    t.key_bindings(|b| bindings.push((b.action(), b.hold(), b.press())))
        .unwrap();
    assert_eq!(bindings, [(id("a"), 1, 5), (id("b"), 2, 6)]);
}

#[test]
fn a_module_without_tables_and_another_modules_tables_give_nothing() {
    let core = FakeCore::new();
    core.fake_module_code(0x7000..0x8000);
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
    core.fake_module_code(0x7000..0x8000);
    // one action more than a module may declare: the planner would not have accepted such a table, so the answer is an error, not "no actions"
    let n = dkrt_sdk::shortcuts::MODULE_ACTIONS as usize + 1;
    let items: Vec<_> = (0..n).map(|i| trigger(&format!("a{i}"), 0x100)).collect();
    header(&core, 0, &items, &[]);
    let c = attaching(&core, 0, 1);
    assert_eq!(
        ModuleTables::of(&core, &c).actions(|_| unreachable!()),
        Err(dkrt_sdk::E_TABLE_FULL)
    );
}

/// The scope of each action of the module at selection index 0, whose entries are `stride` bytes.
fn scopes(core: &FakeCore, stride: u32, acts: &[support::declared::Act]) -> Result<Vec<u32>, i32> {
    let image = Image {
        action_stride: stride,
        ..Image::at(BASE)
    };
    header_in(core, &image, 0, acts, &[]);
    let c = attaching(core, 0, 1);
    let mut got = vec![];
    ModuleTables::of(core, &c).actions(|a| got.push(a.scope()))?;
    Ok(got)
}

#[test]
fn an_action_for_a_page_has_the_hash_of_the_page_id_as_its_scope_and_an_entry_of_version_1_is_global(
) {
    let page = scoped(trigger("clear", 0x100), "the-page");
    let global = trigger("open", 0x100 + 44);
    assert_eq!(
        scopes(&FakeCore::new(), 44, &[page.clone(), global.clone()]),
        Ok(vec![id("the-page"), 0])
    );
    // an entry of 40 bytes has no field for it: global, whatever the word after the entry holds
    let core = FakeCore::new();
    put32(&core, BASE + 0x100 + 40, 0xdead);
    assert_eq!(scopes(&core, 40, &[trigger("clear", 0x100)]), Ok(vec![0]));
}

#[test]
fn a_scope_that_is_not_a_string_of_the_module_damages_it() {
    let core = FakeCore::new();
    let acts = [scoped(trigger("clear", 0x100), "the-page")];
    header_in(
        &core,
        &Image {
            action_stride: 44,
            ..Image::at(BASE)
        },
        0,
        &acts,
        &[],
    );
    // the scope pointer leaves the image
    put32(&core, BASE + 0x100 + 40, BASE + SIZE + 0x10);
    let c = attaching(&core, 0, 1);
    assert_eq!(
        ModuleTables::of(&core, &c).actions(|_| {}),
        Err(dkrt_sdk::E_FORMAT)
    );
    // an empty page id names nothing
    let core = FakeCore::new();
    let acts = [scoped(trigger("clear", 0x100), "")];
    header_in(
        &core,
        &Image {
            action_stride: 44,
            ..Image::at(BASE)
        },
        0,
        &acts,
        &[],
    );
    let c = attaching(&core, 0, 1);
    assert_eq!(
        ModuleTables::of(&core, &c).actions(|_| {}),
        Err(dkrt_sdk::E_FORMAT)
    );
}

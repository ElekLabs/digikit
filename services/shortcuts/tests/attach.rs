//! The service over the tables of a module: `attach` registers its actions and binds its default keys, `detach` drops both, a reload leaves nothing of the old file, a
//! binding fires its callback with its argument and index, and a clash disables the later binding. A `FakeCore` with the module's exports and image words, as every device
//! profile with the keys has them.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::keys::{PAGE, TRIG1, TRK};
use dkrt_sdk::shortcuts::{
    ACTION_DEF_ID, ACTION_DEF_LABEL, ACTION_LABEL_BYTES, KEY_BINDING_DEF_ACTION,
};
use dkrt_sdk::{logk, E_FORMAT, E_TABLE_FULL};
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;
use support::declared::{
    binding, entry, header, header_in, id, put, put32, trigger, value, Act, Bind, Image, BASE, SIZE,
};
use support::Owner as Shortcuts;

/// The group of the keys that select a track (`DK_KEYGROUP_TRACK`).
const TRACK: u16 = KEY_GROUP_BASE as u16 + 1;

/// Every device profile that has the hold key, the page key and the track group.
fn profiles() -> impl Iterator<Item = DeviceProfile> {
    ALL.iter().copied().filter(|p| {
        p.key_code(TRK) != 0 && p.key_code(PAGE) != 0 && p.key_group(u32::from(TRACK)).is_some()
    })
}

/// A core of the device `p` with the modules 1 and 2 loaded; its callbacks are addresses of a 32-bit machine, so the core records their calls and runs nothing.
fn core(p: &DeviceProfile) -> FakeCore {
    let mut core = FakeCore::new();
    core.device = p.id;
    core.load_module(1, b"mod/one");
    core.load_module(2, b"mod/two");
    core.fake_module_code(0x7000..0x8000);
    core
}

/// The module `owner`, whose header table is the one of selection index `sel`, attaches.
fn attach(s: &mut Shortcuts, core: &FakeCore, sel: u32, owner: u8) -> Result<(), i32> {
    core.boot_index.set(sel);
    // a damaged module is refused without a read outside its image
    core.forbid_reads_outside(BASE, SIZE);
    // SAFETY: no records
    let c = unsafe { Consumer::of_section(ConsumerId::new(owner), core::ptr::null(), BASE, SIZE) };
    let r = Provider::attach(s, core, &c);
    core.boot_index.set(u32::MAX);
    r
}

fn detach(s: &mut Shortcuts, core: &FakeCore, owner: u8) {
    Provider::detach(s, core, ConsumerId::new(owner));
}

/// A module with the trigger `name` (its entry in the image 0x100 bytes apart for each selection index, as the tests share one image; `on`, and its `off` 0x10 after) bound to
/// `hold` + `press`.
fn module(core: &FakeCore, sel: u32, name: &str, on: u32, hold: u32, press: u16) {
    let at = 0x100 + 0x100 * sel;
    header(
        core,
        sel,
        &[trigger(name, at)],
        &[binding(name, at + 0x80, hold as u8, press)],
    );
    entry(core, at, 40, on, on + 0x10, 0x55);
}

/// One key event and the UI pass after it.
fn key(s: &mut Shortcuts, p: &DeviceProfile, core: &FakeCore, key: u32, flags: u32) -> Verdict {
    let fw = if flags & KeyFlags::RELEASE != 0 {
        0
    } else {
        1 << p.key_flags.press
    };
    let v = s.dispatch(core, p.key_code(key), fw);
    Ticker::tick(s, core, tick_phase::EARLY);
    v
}

fn logs(core: &FakeCore) -> Vec<(u16, [u32; 5])> {
    core.calls()
        .into_iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, args, .. } => Some((kind, args)),
            _ => None,
        })
        .collect()
}

#[test]
fn attach_registers_the_actions_and_binds_the_default_keys_and_detach_drops_them() {
    for p in profiles() {
        let core = core(&p);
        let mut s = Shortcuts::new();
        header(
            &core,
            0,
            &[trigger("mantra", 0x100), value("density", 0x140, 0, 32)],
            &[binding("mantra", 0x200, TRK as u8, PAGE as u16)],
        );
        entry(&core, 0x100, 40, 0x7000, 0x7010, 0x55);
        attach(&mut s, &core, 0, 1).unwrap();
        // both actions are registered (a value action has no key binding), one binding is made with the callbacks and argument of the module's entry
        assert_eq!(s.actions().len(), 2, "{}", p.name);
        assert!(s.actions().find(1, id("mantra")).is_some());
        assert!(s.actions().find(1, id("density")).is_some());
        assert_eq!(s.bindings().count(), 1);
        let b = s.bindings().get(0).unwrap();
        assert_eq!((b.owner, b.disabled, b.inactive), (1, false, false));
        assert_eq!(
            (b.keys.hold(), b.keys.press().first()),
            (TRK as u8, PAGE as u8)
        );
        assert_eq!(b.action, id("mantra"));
        assert_eq!(&b.label[..6], b"MANTRA");
        assert_eq!(b.on.unwrap().address().get(), 0x7000);
        assert_eq!(b.off.unwrap().address().get(), 0x7010);
        assert_eq!(b.on.unwrap().arg() as usize, 0x55);
        detach(&mut s, &core, 1);
        assert_eq!((s.actions().len(), s.bindings().count()), (0, 0));
    }
}

#[test]
fn a_reload_leaves_nothing_of_the_old_file() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    module(&core, 0, "old", 0x7000, TRK, PAGE as u16);
    attach(&mut s, &core, 0, 1).unwrap();
    // the reload: the module goes down, and the new file attaches to the same record with other tables
    detach(&mut s, &core, 1);
    core.load_module(1, b"mod/one");
    module(&core, 0, "new", 0x7800, TRK, PAGE as u16);
    attach(&mut s, &core, 0, 1).unwrap();
    assert!(s.actions().find(1, id("old")).is_none());
    assert!(s.actions().find(1, id("new")).is_some());
    assert_eq!(s.bindings().count(), 1);
    assert_eq!(s.bindings().get(0).unwrap().action, id("new"));
    assert_eq!(
        s.bindings().get(0).unwrap().on.unwrap().address().get(),
        0x7800
    );
}

#[test]
fn a_binding_fires_its_callback_with_the_argument_and_the_index_of_the_key_in_the_group() {
    for p in profiles() {
        let core = core(&p);
        let mut s = Shortcuts::new();
        module(&core, 0, "solo", 0x7000, TRK, TRACK);
        attach(&mut s, &core, 0, 1).unwrap();
        let first = p.key_group(u32::from(TRACK)).unwrap().first;
        assert_eq!(key(&mut s, &p, &core, TRK, 0), Verdict::Pass);
        assert_eq!(
            key(&mut s, &p, &core, u32::from(first) + 2, 0),
            Verdict::Swallow
        );
        assert_eq!(
            key(&mut s, &p, &core, u32::from(first) + 2, KeyFlags::RELEASE),
            Verdict::Pass
        );
        let calls = core.module_calls.borrow().clone();
        assert_eq!(
            calls,
            [(1, 0x7000, 0x55, 2), (1, 0x7010, 0x55, 2)],
            "{}: on then off, with the argument and the index 2",
            p.name
        );
        let _ = TRIG1;
    }
}

#[test]
fn a_binding_that_clashes_with_an_earlier_modules_keys_is_disabled_and_logged() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    module(&core, 0, "first", 0x7000, TRK, PAGE as u16);
    module(&core, 1, "second", 0x7800, TRK, PAGE as u16);
    attach(&mut s, &core, 0, 1).unwrap();
    attach(&mut s, &core, 1, 2).unwrap();
    assert_eq!(s.bindings().count(), 2);
    assert!(!s.bindings().get(0).unwrap().disabled);
    assert!(
        s.bindings().get(1).unwrap().disabled,
        "the later binding does nothing"
    );
    assert_eq!(
        logs(&core),
        [(logk::SHORTCUT_CLASH, [2, 1, TRK, u32::from(PAGE as u8), 0])]
    );
    // the key calls the first module's callback only
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    assert_eq!(core.module_calls.borrow()[0].1, 0x7000);
    // once the first module is gone the second one's binding works
    detach(&mut s, &core, 1);
    assert!(!s.bindings().get(1).unwrap().disabled);
}

#[test]
fn a_refused_module_leaves_the_registrations_of_another_module_alone() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    module(&core, 0, "first", 0x7000, TRK, PAGE as u16);
    attach(&mut s, &core, 0, 1).unwrap();
    // module 2 registers its action, then its binding table is found damaged: the action of the binding is outside the image
    module(&core, 1, "second", 0x7800, TRK, TRIG1 as u16);
    put32(
        &core,
        BASE + 0x100 + 0x100 + 0x80 + KEY_BINDING_DEF_ACTION,
        BASE + SIZE + 0x10,
    );
    assert_eq!(attach(&mut s, &core, 1, 2), Err(E_FORMAT));
    // nothing of module 2 is left, and module 1's action and binding are as they were
    assert_eq!((s.actions().len(), s.bindings().count()), (1, 1));
    assert!(s.actions().find(1, id("first")).is_some());
    assert!(s.actions().find(2, id("second")).is_none());
    let b = s.bindings().get(0).unwrap();
    assert_eq!((b.owner, b.disabled, b.action), (1, false, id("first")));
    // module 1's binding still fires its callback
    key(&mut s, &p, &core, TRK, 0);
    key(&mut s, &p, &core, PAGE, 0);
    let calls = core.module_calls.borrow().clone();
    assert!(
        !calls.is_empty() && calls.iter().all(|c| c.0 == 1 && c.1 == 0x7000),
        "{calls:?}"
    );
}

#[test]
fn a_key_group_the_device_lacks_binds_nothing_that_could_fire_and_logs_it() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    // the press group of a number that names no group on the device
    module(&core, 0, "odd", 0x7000, TRK, KEY_GROUP_BASE as u16 + 40);
    attach(&mut s, &core, 0, 1).unwrap();
    let b = s.bindings().get(0).unwrap();
    assert!(b.disabled && b.inactive);
    assert_eq!(logs(&core)[0].0, logk::SHORTCUT_INACTIVE);
}

#[test]
fn a_binding_of_an_action_the_module_does_not_declare_or_of_a_value_action_is_no_binding() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    header(
        &core,
        0,
        &[value("density", 0x140, 0, 32)],
        &[
            binding("density", 0x200, TRK as u8, PAGE as u16),
            binding("ghost", 0x20c, TRK as u8, PAGE as u16),
        ],
    );
    attach(&mut s, &core, 0, 1).unwrap();
    assert_eq!((s.actions().len(), s.bindings().count()), (1, 0));
}

#[test]
fn a_module_with_no_exports_attaches_and_has_no_actions() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    attach(&mut s, &core, 0, 1).unwrap();
    assert_eq!((s.actions().len(), s.bindings().count()), (0, 0));
}

/// The module attaches with `actions` and `bindings` as it declares them, `image` laid out as given and then changed by `patch`: the answer, and the actions and bindings
/// that stay (no `detach` is called: a refused attach cleans up itself).
fn attach_patched(
    image: &Image,
    actions: &[Act],
    bindings: &[Bind],
    patch: impl FnOnce(&FakeCore),
) -> (Result<(), i32>, usize, usize) {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    header_in(&core, image, 0, actions, bindings);
    patch(&core);
    let r = attach(&mut s, &core, 0, 1);
    (r, s.actions().len(), s.bindings().count())
}

/// As `attach_patched`, the image as laid out.
fn attach_layout(
    image: &Image,
    actions: &[Act],
    bindings: &[Bind],
) -> (Result<(), i32>, usize, usize) {
    attach_patched(image, actions, bindings, |_| {})
}

#[test]
fn a_string_with_no_end_within_its_limit_refuses_the_module_and_nothing_of_it_stays() {
    let image = Image::at(BASE);
    let hold = TRK as u8;
    let press = PAGE as u16;
    let good = [trigger("ok", 0x100)];
    let keys = [binding("ok", 0x300, hold, press)];
    // the longest ones are taken: an id of 64 characters, a label of `ACTION_LABEL_BYTES - 1`, an action name of 64
    let mut longest = trigger("longest", 0x100);
    longest.id = "i".repeat(64);
    longest.label = "l".repeat(ACTION_LABEL_BYTES - 1);
    let named = [binding(&"i".repeat(64), 0x300, hold, press)];
    assert_eq!(attach_layout(&image, &[longest], &named).0, Ok(()));
    // the action before the bad one has been registered when the module is refused
    let mut long_id = trigger("bad", 0x100);
    long_id.id = "i".repeat(65);
    assert_eq!(
        attach_layout(&image, &[good[0].clone(), long_id], &keys),
        (Err(E_FORMAT), 0, 0),
        "id"
    );
    let mut long_label = trigger("bad", 0x100);
    long_label.label = "l".repeat(ACTION_LABEL_BYTES);
    assert_eq!(
        attach_layout(&image, &[good[0].clone(), long_label], &keys),
        (Err(E_FORMAT), 0, 0),
        "label"
    );
    // a binding that names its action with no end: the first binding was made
    let long_action = binding(&"a".repeat(65), 0x300, hold, press);
    assert_eq!(
        attach_layout(&image, &good, &[keys[0].clone(), long_action]),
        (Err(E_FORMAT), 0, 0),
        "action name"
    );
}

#[test]
fn an_entry_under_the_version_1_size_refuses_the_module_and_nothing_of_it_stays() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    let image = Image {
        action_stride: 28,
        ..Image::at(BASE)
    };
    header_in(&core, &image, 0, &[trigger("go", 0x100)], &[]);
    assert_eq!(attach(&mut s, &core, 0, 1), Err(E_FORMAT));
    assert_eq!((s.actions().len(), s.bindings().count()), (0, 0));
}

/// A module with one good trigger `ok` bound to TRK + PAGE, so that a refusal after the action table or after the first binding has something to undo.
fn good() -> (Vec<Act>, Vec<Bind>) {
    (
        vec![trigger("ok", 0x100)],
        vec![binding("ok", 0x300, TRK as u8, PAGE as u16)],
    )
}

/// The module is refused as damaged (`E_FORMAT`) and nothing of it stays.
fn refused(
    what: &str,
    image: &Image,
    actions: &[Act],
    bindings: &[Bind],
    patch: impl FnOnce(&FakeCore),
) {
    assert_eq!(
        attach_patched(image, actions, bindings, patch),
        (Err(E_FORMAT), 0, 0),
        "{what}"
    );
}

#[test]
fn a_damaged_key_binding_table_behind_a_good_action_table_refuses_the_module_and_nothing_of_it_stays(
) {
    let (actions, keys) = good();
    // the good table was registered and its binding made when the second binding is found damaged
    let two = [
        keys[0].clone(),
        binding("ok", 0x30c, TRK as u8, PAGE as u16),
    ];
    let image = Image::at(BASE);
    refused(
        "the second binding names its action outside the image",
        &image,
        &actions,
        &two,
        |core| {
            put32(
                core,
                BASE + 0x30c + KEY_BINDING_DEF_ACTION,
                BASE + SIZE + 0x10,
            )
        },
    );
    let stride = Image {
        binding_stride: SIZE,
        ..Image::at(BASE)
    };
    refused(
        "a binding stride past the image",
        &stride,
        &actions,
        &keys,
        |_| {},
    );
}

#[test]
fn a_table_a_pointer_a_callback_or_a_count_outside_the_image_refuses_the_module_and_nothing_of_it_stays(
) {
    let (actions, keys) = good();
    let image = Image::at(BASE);
    let entry_at = BASE + 0x100;
    let far = BASE + SIZE + 0x10;
    // a stride that runs the table past the image
    let long = Image {
        action_stride: SIZE,
        ..Image::at(BASE)
    };
    refused("stride past the image", &long, &actions, &keys, |_| {});
    // a string pointer outside it, above and below
    for (what, ptr) in [("id above", far), ("id below", BASE - 0x10)] {
        refused(what, &image, &actions, &keys, |core| {
            put32(core, entry_at + ACTION_DEF_ID, ptr)
        });
    }
    refused("label above", &image, &actions, &keys, |core| {
        put32(core, entry_at + ACTION_DEF_LABEL, far)
    });
    // a text that reaches the end of the image with no NUL: the byte after it is outside, and zero
    refused(
        "text to the end of the image",
        &image,
        &actions,
        &keys,
        |core| {
            put(core, BASE + SIZE - 4, b"abcd");
            put32(core, entry_at + ACTION_DEF_ID, BASE + SIZE - 4);
        },
    );
    // a callback outside the image, or at an odd address
    for (what, on, off) in [
        ("on above", far, 0),
        ("on below", BASE - 0x10, 0),
        ("off above", 0x7000, far),
        ("on odd", 0x7001, 0),
    ] {
        refused(what, &image, &actions, &keys, |core| {
            entry(core, 0x100, 40, on, off, 0x55)
        });
    }
    // a count word that crosses the end of the image
    let count = Image {
        count_skew: 0xfffe,
        ..Image::at(BASE)
    };
    refused("count across the end", &count, &actions, &[], |_| {});
    // a table whose first entry is at an odd address
    let (mut odd, _) = good();
    odd[0].at = 0x101;
    refused("odd table", &image, &odd, &[], |_| {});
    // an action that is neither a trigger nor a value
    let mut unknown = trigger("ok", 0x100);
    unknown.kind = 3;
    refused("unknown kind", &image, &[unknown], &[], |_| {});
}

#[test]
fn a_module_with_more_actions_than_the_registry_has_room_for_is_refused() {
    let p = profiles().next().unwrap();
    let core = core(&p);
    let mut s = Shortcuts::new();
    // 16 actions of module 1 and 16 of module 2 fill the registry; a third module's first action finds no room
    for (sel, owner) in [(0u32, 1u8), (1, 2), (2, 3)] {
        let items: Vec<_> = (0..16)
            .map(|i| trigger(&format!("a{sel}-{i}"), 0x100 + 0x40 * i))
            .collect();
        header(&core, sel, &items, &[]);
        core.load_module(owner, b"mod/x");
        let r = attach(&mut s, &core, sel, owner);
        assert_eq!(
            r,
            if owner == 3 {
                Err(E_TABLE_FULL)
            } else {
                Ok(())
            }
        );
    }
    // the refused module left none of its 16 actions
    assert_eq!(s.actions().len(), 32);
}

/// The exports of selection index 0 without the one named `name`: the module does not export it.
fn without_export(core: &FakeCore, name: &str) {
    let hash = dkheader::name_hash(name);
    let (_, _, _, bytes) = core
        .header_items
        .borrow()
        .iter()
        .find(|(at, t, _, _)| *at == 0 && *t == dkheader::tag::EXPORTS)
        .cloned()
        .unwrap();
    let kept: Vec<u8> = bytes
        .chunks(8)
        .filter(|c| u32::from_be_bytes(c[..4].try_into().unwrap()) != hash)
        .flatten()
        .copied()
        .collect();
    core.set_header_items(0, dkheader::tag::EXPORTS, kept.len() / 8, &kept);
}

#[test]
fn a_key_binding_table_over_the_module_limit_refuses_the_module_and_nothing_of_it_stays() {
    let (actions, _) = good();
    // the action table is good and registered when the key binding table is found over the limit
    let n = dkrt_sdk::shortcuts::MODULE_KEY_BINDINGS as usize;
    let at_limit: Vec<_> = (0..n)
        .map(|_| binding("ok", 0x300, TRK as u8, PAGE as u16))
        .collect();
    let over: Vec<_> = (0..=n)
        .map(|_| binding("ok", 0x300, TRK as u8, PAGE as u16))
        .collect();
    let image = Image::at(BASE);
    assert_eq!(attach_layout(&image, &actions, &at_limit).0, Ok(()));
    assert_eq!(
        attach_layout(&image, &actions, &over),
        (Err(E_TABLE_FULL), 0, 0)
    );
}

#[test]
fn a_table_exported_without_its_count_refuses_the_module_and_a_count_without_its_table_is_no_table()
{
    let (actions, keys) = good();
    let image = Image::at(BASE);
    // a table without its count word cannot be read: the module is damaged, and the action table before it is dropped
    refused("actions without a count", &image, &actions, &keys, |core| {
        without_export(core, "dk_module_actions_count")
    });
    refused(
        "key bindings without a count",
        &image,
        &actions,
        &keys,
        |core| without_export(core, "dk_module_key_bindings_count"),
    );
    // a count word without its table: the module declares no such table, so it has none of it
    assert_eq!(
        attach_patched(&image, &actions, &keys, |core| {
            without_export(core, "dk_module_actions")
        }),
        (Ok(()), 0, 0),
        "no action table: the binding names no action"
    );
    assert_eq!(
        attach_patched(&image, &actions, &keys, |core| {
            without_export(core, "dk_module_key_bindings")
        }),
        (Ok(()), 1, 0),
        "no key binding table"
    );
}

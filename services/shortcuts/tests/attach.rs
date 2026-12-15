//! The service over the tables of a module: `attach` registers its actions and binds its default keys, `detach` drops both, a reload leaves nothing of the old file, a
//! binding fires its callback with its argument and index, and a clash disables the later binding. A `FakeCore` with the module's header items and image words, as every device
//! profile with the keys has them.
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::{ALL, KEY_GROUP_BASE};
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::keys::{PAGE, TRIG1, TRK};
use dkrt_sdk::{logk, E_TABLE_FULL};
use dkrt_svc_shortcuts::chords::KeyFlags;
use dkrt_svc_shortcuts::shortcuts::Verdict;
use dkrt_test_support::{FakeCore, ServiceCall};

mod support;
use support::declared::{binding, entry, header, id, trigger, value, BASE};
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
    core.module_code_is_fake.set(true);
    core
}

/// The module `owner`, whose header table is the one of selection index `sel`, attaches.
fn attach(s: &mut Shortcuts, core: &FakeCore, sel: u32, owner: u8) -> Result<(), i32> {
    core.boot_index.set(sel);
    // SAFETY: no records
    let c = unsafe { Consumer::of_section(ConsumerId::new(owner), core::ptr::null(), BASE) };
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
        assert_eq!(b.on.unwrap().address(), 0x7000);
        assert_eq!(b.off.unwrap().address(), 0x7010);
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
    assert_eq!(s.bindings().get(0).unwrap().on.unwrap().address(), 0x7800);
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
    // the core detaches a module that attach refused: nothing of it stays
    detach(&mut s, &core, 3);
    assert_eq!(s.actions().len(), 32);
}

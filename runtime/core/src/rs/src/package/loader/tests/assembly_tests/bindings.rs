use super::*;
use crate::dlog;
use crate::package::bindings;
use crate::package::bindings::module_calls::{dk_bindings_rebind, dk_bindings_reset};
use crate::package::boot_idx;
use crate::package::core_api::REAL_CORE;
use crate::package::handlers::test_seams::{
    CaptureResult, CheckResult, Entry, KeyMode, KeyRoutine, Shared, Shortcuts, TopPage,
    MARK_CHANGED,
};
use crate::package::lifecycle::Rt;
use crate::package::reload::Change;
use crate::settings::tests as layer;
use dkrt_abi::binding::{ActionInfo, ActionRow, BindingRow, SourceKind, TargetId};
use dkrt_abi::boot_paths::BootPaths;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::service::tick_phase;
use dkrt_abi::settings_scope::Scope;
use dkrt_abi::written_stores::WrittenStores;
use dkrt_sdk::keys::{DOWN, LEFT, PAGE, TRK, UP, YES};
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::shortcuts::binding_source;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};
use dkrt_test_support::FakeCore;

/// A compiled module with two trigger actions (`page`, with an `off`, and `density`) and three default bindings: two key chords of `page` (one of a key group) and a CC of `density`.
const ACTION_TABLES: Fixture = Fixture {
    leaf: "action-tables",
    nx: "test/action-tables",
};

fn target(module: usize, id: &str) -> TargetId {
    let name = unsafe { records::module(module).name };
    let n = name.iter().position(|b| *b == 0).unwrap();
    TargetId::new(dkheader::name_hash_bytes(&name[..n]), name_hash(id))
}

fn rows(kind: u8) -> Vec<BindingRow> {
    let mut out = [BindingRow::EMPTY; 16];
    let n = bindings::rows(kind, 0, &mut out).unwrap();
    out[..n].to_vec()
}

/// The count word of `dk_module_actions` in the packed file is damaged.
fn break_the_actions_count(leaf: &str, file: &mut Vec<u8>) {
    if leaf == ACTION_TABLES.leaf {
        damage_count(file, "dk_module_actions_count");
    }
}

/// Two packed modules load through the package manager and their tables read back through the real directory, as the packer and the loader left them: the rows of each kind in load order,
/// what the core says of an action, and the run of one as its module is left to the unit tests (the host does not run module code).
#[test]
fn the_tables_of_two_loaded_modules_read_back_through_the_directory_and_leave_with_them() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let both = [&SHORTCUT_DEMO, &ACTION_TABLES];
            let (mut l, plan) = planned(*dev, &image, &both, &SERVICES[5..6]);
            let before = bindings::revision();
            let run = boot_run(&mut l, &plan, &both, false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            assert_eq!(run.verdict(1), Verdict::Accepted, "{}", dev.name);
            assert_ne!(bindings::revision(), before, "{}: published", dev.name);
            let keys = rows(binding_source::KEY);
            assert_eq!(keys.len(), 5, "{}", dev.name);
            // load order: the three of shortcut-demo, then the two of action-tables
            assert_eq!(
                keys.iter().map(|r| r.owner.id()).collect::<Vec<_>>(),
                [1, 1, 1, 2, 2],
                "{}",
                dev.name
            );
            let cc = rows(binding_source::CC);
            assert_eq!(cc.len(), 1, "{}", dev.name);
            assert_eq!(
                (cc[0].target, cc[0].source, cc[0].owner.id()),
                (target(1, "density"), [0, 20, 0, 0], 2),
                "{}",
                dev.name
            );
            let mut info = ActionInfo::EMPTY;
            assert_eq!(bindings::action(target(1, "page"), &mut info), OK);
            assert_eq!((info.label(), info.scope), (&b"Test page"[..], 0));
            assert_eq!(bindings::action(target(1, "nope"), &mut info), E_NOT_FOUND);
            assert_eq!(bindings::fire(target(1, "nope"), 0, true), E_NOT_FOUND);
            let _ = SourceKind::KEY;
        }
        let _ = clean_state();
        assert!(
            rows(binding_source::KEY).is_empty(),
            "{}: nothing left",
            dev.name
        );
    }
}

/// A module whose table was damaged after it was packed is refused at its load with `E_FORMAT`, before its `init` runs: nothing of it is published (the revision of the other module's
/// publish is all there is), and the module that is whole loads.
#[test]
fn a_module_with_a_damaged_table_is_refused_and_leaves_nothing_published() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let both = [&SHORTCUT_DEMO, &ACTION_TABLES];
            let (mut l, plan) = planned_with(
                *dev,
                &image,
                &both,
                &SERVICES[5..6],
                &break_the_actions_count,
            );
            let run = boot_run(&mut l, &plan, &both, false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            assert_eq!(run.code(1), E_FORMAT, "{}", dev.name);
            // only the whole module is read: three keys, no CC, and no action of the refused one
            assert_eq!(rows(binding_source::KEY).len(), 3, "{}", dev.name);
            assert!(rows(binding_source::CC).is_empty(), "{}", dev.name);
            let mut info = ActionInfo::EMPTY;
            assert_eq!(
                bindings::action(target(1, "page"), &mut info),
                E_NOT_FOUND,
                "{}",
                dev.name
            );
        }
        let _ = clean_state();
    }
}

struct NoPage;

impl KeyRoutine for NoPage {
    fn address() -> u32 {
        0
    }

    fn top_page<C: CoreApi>(_core: &C) -> Option<TopPage> {
        None
    }

    fn main_page<C: CoreApi>(_core: &C) -> bool {
        false
    }

    fn key_down<C: CoreApi>(_core: &C, _id: u32) -> bool {
        false
    }

    fn mode() -> &'static Shared<KeyMode> {
        static MODE: Shared<KeyMode> = Shared::new(KeyMode::new());
        &MODE
    }
}

/// `core` answers as the real directory does now.
fn answer_from_the_directory(core: &FakeCore) {
    let mut actions = [ActionRow::EMPTY; 16];
    let n = bindings::actions(0, &mut actions).unwrap();
    core.set_actions(&actions[..n]);
    let keys: Vec<(u8, BindingRow)> = rows(binding_source::KEY)
        .into_iter()
        .map(|r| (binding_source::KEY, r))
        .collect();
    core.set_bindings(bindings::revision(), &keys, None);
}

/// A UI pass (the service reads the list there, never at a key), TRK held, `press` tapped, both released, and the UI pass: what the service asked the core to fire.
fn tap(
    s: &mut Shortcuts<NoPage>,
    core: &FakeCore,
    p: &DeviceProfile,
    press: u32,
) -> Vec<(TargetId, u32, bool)> {
    let before = core.fired().len();
    let down = 1 << p.key_flags.press;
    dkrt_abi::provider::Ticker::tick(s, core, tick_phase::EARLY);
    for (key, flags) in [(TRK, down), (press, down), (press, 0), (TRK, 0)] {
        s.dispatch(core, p.key_code(key), flags);
    }
    dkrt_abi::provider::Ticker::tick(s, core, tick_phase::EARLY);
    core.fired()[before..].to_vec()
}

/// The shortcuts service over the tables of two packed modules as the loader published them: a key fires the action its own module binds, and once a module unloads its key stops.
/// The service's core is a `FakeCore` given what the real directory lists, because the host runs no module code, so `fire` is recorded there.
#[test]
fn a_key_fires_the_action_of_its_module_and_stops_when_the_module_unloads() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        let p = dev.profile;
        unsafe {
            let both = [&SHORTCUT_DEMO, &ACTION_TABLES];
            let (mut l, _plan) = planned(*dev, &image, &both, &SERVICES[5..6]);
            let record = boot_record(&["shortcut-demo", "action-tables"]);
            let mut rt = Box::new(Rt::new(&mut l as *mut _));
            rt.boot(&BootPaths::of_head(&record));
            boot_idx::set(u32::MAX);
            let mut core = FakeCore::new();
            core.device = p.id;
            core.load_module(1, b"demo");
            core.load_module(2, b"tables");
            answer_from_the_directory(&core);
            let mut s = Shortcuts::<NoPage>::new();
            let (hint, page) = (target(0, "hint"), target(1, "page"));
            assert_eq!(
                tap(&mut s, &core, &p, YES),
                [(hint, 0, true), (hint, 0, false)],
                "{}",
                dev.name
            );
            assert_eq!(
                tap(&mut s, &core, &p, PAGE),
                [(page, 0, true), (page, 0, false)],
                "{}",
                dev.name
            );
            assert_eq!(rt.unload(1), Change::Over(OK), "{}", dev.name);
            answer_from_the_directory(&core);
            assert!(tap(&mut s, &core, &p, PAGE).is_empty(), "{}", dev.name);
            assert_eq!(tap(&mut s, &core, &p, YES).len(), 2, "{}", dev.name);
        }
        let _ = clean_state();
    }
}

/// A saved rebind through the real directory, settings record and project layer, as the service then reads it: the new keys fire and the old do not, this project's choice goes with
/// its project, and the choice for every project is still there after the modules load again.
#[test]
fn a_saved_rebind_fires_its_new_keys_and_follows_its_scope() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        let p = dev.profile;
        let chord = |press: u32| [0, TRK as u8, 0, press as u8];
        unsafe {
            layer::record_and_project();
            let both = [&SHORTCUT_DEMO, &ACTION_TABLES];
            let mut core = FakeCore::new();
            core.device = p.id;
            core.load_module(1, b"demo");
            core.load_module(2, b"tables");
            let boot = || {
                bindings::reset();
                let (l, _plan) = planned(*dev, &image, &both, &SERVICES[5..6]);
                let mut l = Box::new(l);
                let record = boot_record(&["shortcut-demo", "action-tables"]);
                let mut rt = Box::new(Rt::new(&mut *l as *mut _));
                rt.boot(&BootPaths::of_head(&record));
                boot_idx::set(u32::MAX);
                // the loader and the manager own what is loaded: the caller keeps them
                (l, rt)
            };
            let first = boot();
            let hint = target(0, "hint");
            let fired = [(hint, 0, true), (hint, 0, false)];
            let mut s = Shortcuts::<NoPage>::new();
            let mut fires = |press: u32| {
                answer_from_the_directory(&core);
                tap(&mut s, &core, &p, press)
            };
            assert_eq!(fires(YES), fired, "{}: the module's keys", dev.name);
            assert_eq!(
                bindings::rebind(hint, Scope::Device, chord(LEFT)),
                Ok(WrittenStores::of(Scope::Device))
            );
            assert_eq!(fires(LEFT), fired, "{}: the new keys", dev.name);
            assert!(fires(YES).is_empty(), "{}: the old keys", dev.name);
            assert_eq!(
                bindings::rebind(hint, Scope::Project, chord(UP)),
                Ok(WrittenStores::of(Scope::Project))
            );
            assert_eq!(fires(UP), fired, "{}: this project's keys", dev.name);
            // another action may have these keys; `hint` has not
            assert_ne!(fires(LEFT), fired, "{}", dev.name);
            // another project is loaded: its install names the owners whose values differ
            let before = bindings::revision();
            let mine = layer::swap_project(Default::default());
            REAL_CORE.settings_changed(b"~b");
            assert_ne!(bindings::revision(), before, "{}", dev.name);
            assert_eq!(fires(LEFT), fired, "{}: every project's keys", dev.name);
            // another action may have these keys; `hint` has not
            assert_ne!(fires(UP), fired, "{}", dev.name);
            layer::swap_project(mine);
            REAL_CORE.settings_changed(b"~b");
            assert_eq!(fires(UP), fired, "{}: the first project again", dev.name);
            // a restart without a project: the device value is what is left
            layer::close_project();
            drop(first);
            let _ = clean_state();
            let _second = boot();
            assert_eq!(fires(LEFT), fired, "{}: after a restart", dev.name);
        }
        let _ = clean_state();
    }
}

/// A module that calls every shortcut call (`dk_shortcuts_*`, `dk_bindings_*`).
const SHORTCUT_CALLS: Fixture = Fixture {
    leaf: "shortcut-calls",
    nx: "test/shortcut-calls",
};

/// The page of the module in record 0 is on top.
struct ItsPage;

impl KeyRoutine for ItsPage {
    fn address() -> u32 {
        0
    }

    fn top_page<C: CoreApi>(_core: &C) -> Option<TopPage> {
        Some(TopPage::new(ModuleOwner::of_record(0)?, 1, 0, 0, false))
    }

    fn main_page<C: CoreApi>(_core: &C) -> bool {
        false
    }

    fn key_down<C: CoreApi>(_core: &C, _id: u32) -> bool {
        false
    }

    fn mode() -> &'static Shared<KeyMode> {
        static MODE: Shared<KeyMode> = Shared::new(KeyMode::new());
        &MODE
    }
}

/// The calls of a module over the real core: the packed module that imports them loads against the service file and the package, then, as that module, its action is listed,
/// keys are captured for it and saved with `dk_bindings_rebind`, and the service reads the new keys. No module code runs on the host, so the test makes the calls.
#[test]
fn a_module_changes_the_keys_of_its_action_through_the_service_and_the_core() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        let p = dev.profile;
        unsafe {
            layer::record_and_project();
            bindings::reset();
            let calls = [&SHORTCUT_CALLS];
            let (mut l, plan) = planned(*dev, &image, &calls, &SERVICES[5..6]);
            let run = boot_run(&mut l, &plan, &calls, false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            dlog::set_source_for_test(1);
            let mut s = Shortcuts::<ItsPage>::new();
            dkrt_abi::provider::Ticker::tick(&mut s, &REAL_CORE, tick_phase::EARLY);
            // the name is read from the header tables of the device's one loader, not of the test's: that one gets the table of the same file, at record 0 and selection index 0
            let file = packed(*dev, SHORTCUT_CALLS.leaf, "dkm", SHORTCUT_CALLS.nx);
            let kept = crate::package::loader::loader();
            kept.reset_plan();
            kept.tables.keep(0, &table_of(&file));
            kept.tables.set_accepted(0, true);
            kept.sel_of_rec[0] = 1;
            let mut entry: Entry = core::mem::zeroed();
            entry.size = core::mem::size_of::<Entry>() as u32;
            assert_eq!(s.list_into(&REAL_CORE, 0, &mut entry, 1), Ok(1));
            // the NAME entry of the packed file
            assert!(entry.module_name.starts_with(b"Shortcut calls\0"));
            assert_eq!(u32::from(entry.press), DOWN, "{}", dev.name);
            let target = TargetId::new(entry.module, entry.action);
            assert_eq!(s.capture_by_module(&REAL_CORE, target), Ok(()));
            for key in [TRK, LEFT] {
                s.dispatch(&REAL_CORE, p.key_code(key), 1 << p.key_flags.press);
            }
            let mut got: CaptureResult = core::mem::zeroed();
            got.size = core::mem::size_of::<CaptureResult>() as u32;
            assert_eq!(s.capture_into(&REAL_CORE, &mut got), Ok(()));
            assert_eq!(u32::from(got.press), LEFT, "{}", dev.name);
            let mut checked: CheckResult = core::mem::zeroed();
            checked.size = core::mem::size_of::<CheckResult>() as u32;
            assert_eq!(
                s.check_into(&REAL_CORE, target, TRK, LEFT, &mut checked),
                Ok(())
            );
            assert_eq!(checked.source, got.source, "{}", dev.name);
            let device = Scope::Device.code();
            let saved = dk_bindings_rebind(entry.module, entry.action, device, got.source.as_ptr());
            assert_eq!(saved, WrittenStores::of(Scope::Device).bits() as i32);
            dkrt_abi::provider::Ticker::tick(&mut s, &REAL_CORE, tick_phase::EARLY);
            assert_eq!(s.list_into(&REAL_CORE, 0, &mut entry, 1), Ok(1));
            assert_eq!(
                (u32::from(entry.press), entry.marks & MARK_CHANGED),
                (LEFT, MARK_CHANGED),
                "{}",
                dev.name
            );
            assert_eq!(
                dk_bindings_reset(entry.module, entry.action),
                WrittenStores::of(Scope::Device).bits() as i32
            );
            dlog::set_source_for_test(0);
            kept.reset_plan();
            kept.sel_of_rec[0] = 0;
            layer::close_project();
        }
        let _ = clean_state();
    }
}

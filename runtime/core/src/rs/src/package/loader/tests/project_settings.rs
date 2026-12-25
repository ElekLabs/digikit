//! The contract of settings per project over the real wiring: a service file registers a settings overlay in its `init`, a module reads its settings in `init` through
//! `dk_settings_open` and `dk_settings_get`, the service names the module whose values changed, the tick queues its reload, and the service file's record takes the overlay
//! with it. The rules of the overlay and of the reload queue on their own are in `settings_overlay/tests.rs` and `settings_reload/tests.rs`; here the loader, the package
//! hooks and the imports a service links (`svc_imports`) are the callers. The service stands for the project service: what it layers for a module is the map of `settings::tests`.
use super::*;
use crate::package::entry;
use crate::package::reload;
use crate::package::svc_imports::shims;
use crate::settings::tests as fake;
use dkrt_abi::hooks::tick_phase;
use dkrt_sdk::{LIVE_RELOAD, OK};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::vec::Vec;

/// While set, the `init` of the service registers the overlay and the `init` of the module reads its settings.
static ON: AtomicBool = AtomicBool::new(false);
/// The module's settings handle of its last `init`.
static HANDLE: AtomicUsize = AtomicUsize::new(0);
/// What each `init` of the module read under `k`.
static READ: Mutex<Vec<Result<Vec<u8>, i32>>> = Mutex::new(Vec::new());

const KEY: *const u8 = b"k\0".as_ptr();

/// The part of the fake `enter_init` that this contract adds.
pub(super) unsafe fn on_init(rec: usize) {
    if !ON.load(Ordering::SeqCst) {
        return;
    }
    crate::dlog::set_source_for_test(rec as u8 + 1);
    if rec >= PROVIDER_BASE {
        shims::dkc_settings_overlay_set(&fake::SCOPE);
    } else if rec == MODULE {
        let ctx = core::ptr::addr_of_mut!(crate::package::entry::DKRT_CTXS[rec]) as *mut u8;
        let mut handle = core::ptr::null_mut();
        assert_eq!(entry::dk_settings_open(ctx, &mut handle), OK);
        HANDLE.store(handle as usize, Ordering::SeqCst);
        READ.lock().unwrap().push(read());
    }
    crate::dlog::set_source_for_test(0);
}

unsafe fn read() -> Result<Vec<u8>, i32> {
    let handle = HANDLE.load(Ordering::SeqCst) as *mut u8;
    let mut out = [0u8; 8];
    let n = entry::dk_settings_get(handle, KEY, out.as_mut_ptr(), 8);
    if n < 0 {
        Err(n)
    } else {
        Ok(out[..n as usize].to_vec())
    }
}

unsafe fn write(value: &[u8]) {
    let handle = HANDLE.load(Ordering::SeqCst) as *mut u8;
    assert_eq!(
        entry::dk_settings_put(handle, KEY, value.as_ptr(), value.len() as u32),
        OK
    );
}

/// The id of the module under test, and the overlay's name of its key `k`.
unsafe fn module() -> (Vec<u8>, Vec<u8>) {
    let name = &records::module(MODULE).name;
    let id = name[..cstr_len(name.as_ptr(), 31)].to_vec();
    let key = [&id[..], b"/k"].concat();
    (id, key)
}

/// One UI pass of the package, as the tick hook runs it.
unsafe fn ui_pass() {
    (crate::package::hooks::HOOKS.tick.tick.unwrap())(tick_phase::POLL_JOB);
}

/// The record of the module under test. It needs no service, so it stays when the service goes; the module of record 0 needs the service and brings it up.
const MODULE: usize = 1;

/// Booted: the project service (provider record 0) and the module under test, whose values the project `first` holds.
/// The loader is boxed: the manager keeps its address.
unsafe fn booted_with(
    first: &[u8],
) -> (
    Box<Fake>,
    Box<crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>>,
) {
    fake::setup(false);
    reload::test_reset();
    crate::package::settings_reload::note_unloaded(MODULE);
    READ.lock().unwrap().clear();
    let mut l = Box::new(staged_boot(
        svc_with_settings(),
        consumer_file(&user_table()),
    ));
    let file = keyed_file(b'b', &[9]);
    l.m.files
        .insert(PATH_B[..PATH_B.len() - 1].to_vec(), file.clone());
    l.capture(MODULE, &file);
    l.find_providers(1);
    ON.store(true, Ordering::SeqCst);
    // the project that is loaded has its values before the module's `init` reads them: the module's name is the file's
    fake::set_overlay_entry(b"b/k", first);
    let rt = boot_selection(&mut l, &[PATH, PATH_B]);
    assert_eq!(
        (
            records::module(PROVIDER_BASE).used,
            records::module(MODULE).used
        ),
        (1, 1)
    );
    // the live job finds the module's file in the device's loader, which booted it: here the fake one did, so the device's takes its selection index
    (*crate::package::loader::real()).sel_of_rec[MODULE] = MODULE as u8 + 1;
    (l, rt)
}

fn svc_with_settings() -> Vec<u8> {
    use dkheader::{name_hash, Pair, Table};
    let provides = [Pair {
        a: name_hash(SVC),
        b: 0x000802,
    }];
    let hooks = [Pair {
        a: name_hash("hook.a"),
        b: 4,
    }];
    let exports = [Pair {
        a: name_hash("dk_svctest_ping"),
        b: 8,
    }];
    service_file(
        &Table {
            provides: &provides,
            exports: &exports,
            hooks: &hooks,
            ..Default::default()
        },
        0,
    )
}

/// Ends the test's state, also when it fails.
struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        ON.store(false, Ordering::SeqCst);
        unsafe {
            reload::test_reset();
            crate::package::settings_reload::forget_all();
            (*crate::package::loader::real()).sel_of_rec[MODULE] = 0;
            // the table is the service's record's: it must not outlive the test
            crate::package::settings_overlay::withdraw(PROVIDER_BASE);
            fake::teardown();
        }
    }
}

#[test]
fn another_project_reloads_the_module_that_read_its_settings_and_it_reads_the_new_values() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _done = Done;
    unsafe {
        let (_l, mut rt) = booted_with(b"A");
        let (id, key) = module();
        assert_eq!(*READ.lock().unwrap(), [Ok(b"A".to_vec())]);
        ui_pass();
        assert_eq!(reload::state().phase, 0, "no change, no reload");

        // the service loads another project: it holds other values and names the module
        fake::set_overlay_entry(&key, b"B");
        shims::dkc_settings_changed(id.as_ptr(), id.len() as u32);
        ui_pass();
        assert_eq!(
            (reload::state().phase, reload::state().op as u32),
            (1, LIVE_RELOAD),
            "the module's reload is queued"
        );
        // the job's two steps over the manager: the module goes and comes back, and its `init` reads the new project's value
        assert_eq!(rt.unload(MODULE), OK);
        assert_eq!(rt.reload_load(MODULE, PATH_B.as_ptr()), OK);
        assert_eq!(
            *READ.lock().unwrap(),
            [Ok(b"A".to_vec()), Ok(b"B".to_vec())]
        );
    }
}

#[test]
fn a_reload_the_service_asks_for_by_name_is_queued_at_the_next_ui_pass() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _done = Done;
    unsafe {
        let (_l, _rt) = booted_with(b"A");
        let (id, _) = module();
        // forget that it opened its settings: this call does not ask for that
        crate::package::settings_reload::note_unloaded(MODULE);
        shims::dkc_settings_changed(id.as_ptr(), id.len() as u32);
        ui_pass();
        assert_eq!(reload::state().phase, 0);
        shims::dkc_reload_when_possible(id.as_ptr(), id.len() as u32);
        ui_pass();
        assert_eq!(
            (reload::state().phase, reload::state().op as u32),
            (1, LIVE_RELOAD)
        );
    }
}

#[test]
fn when_the_service_goes_the_modules_keep_their_values_and_no_reload_waits() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let _done = Done;
    unsafe {
        let (_l, mut rt) = booted_with(b"A");
        let (id, key) = module();
        // the module's write goes to the project and to the device's record
        write(b"mine");
        assert_eq!(fake::overlay_value(&key), Some(b"mine".to_vec()));
        fake::set_overlay_entry(&key, b"B");
        assert_eq!(read(), Ok(b"B".to_vec()));
        shims::dkc_settings_changed(id.as_ptr(), id.len() as u32);

        assert_eq!(rt.unload(PROVIDER_BASE), OK);

        ui_pass();
        assert_eq!(reload::state().phase, 0, "the wait went with the service");
        assert_eq!(read(), Ok(b"mine".to_vec()), "the record's value");
        write(b"later");
        assert_eq!(read(), Ok(b"later".to_vec()));
        assert_eq!(
            fake::overlay_value(&key),
            Some(b"B".to_vec()),
            "the table of a service that is gone is not called"
        );
    }
}

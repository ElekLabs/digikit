//! The service file's own code over the owner cell, on the host: the key hook `dk_shortcuts_key` reaches the owner through `DK_SVC_OWNER.with` and answers the neutral way (the stock
//! walker runs) when there is none or when a call of the service runs already. The imports of the file (`dkc_*`) are stubs here.
use core::sync::atomic::Ordering::SeqCst;
use dkrt_abi::profiles::ALL;
use dkrt_sdk::keys::{TRK, YES};
use dkrt_svc_shortcuts::bindings::Binding;
use dkrt_svc_shortcuts::key_pair::KeyPair;
use dkrt_svc_shortcuts::key_range::KeyRange;

use dkrt_test_support::hook_context::HookContext;

// the service file's source, as the ColdFire build has it: the key hook reaches the owner as `crate::DK_SVC_OWNER`
#[path = "../dks/src/lib.rs"]
pub mod file;
use file::hooks::dk_shortcuts_key;
pub use file::{exports, DK_SVC_OWNER};

/// The owner of the file: the service over the file's own key routine.
type Shortcuts = file::Owner;
use file::{dk_svc_start, dk_svc_stop};

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;
use dkrt_test_support::address_map::AddressMap;
use stubs::DEVICE;

/// One key event as the walker hands it over: the firmware's `KeyEvent` has the key code at +0xc and the flags at +0x10.
fn key(code: u32, flags: u32) -> u32 {
    let ev = [0u32, 0, 0, code, flags];
    // SAFETY: `ev` is as long as the words the routine reads; it runs no module code
    unsafe { dk_shortcuts_key(core::ptr::null_mut(), ev.as_ptr().cast()) }
}

/// The device of a profile that has TRK and YES, the owner started with the binding TRK + YES, and the key codes and the press flag of that device.
fn started_with_binding() -> (u32, u32, u32) {
    let p = ALL
        .iter()
        .find(|p| p.key_code(TRK) != 0 && p.key_code(YES) != 0)
        .expect("a profile with TRK and YES");
    DEVICE.store(p.id, SeqCst);
    dk_svc_start().expect("start");
    DK_SVC_OWNER.with(|s: &mut Shortcuts| {
        let mut b = Binding::free();
        b.owner = 1;
        b.keys = KeyPair::new(TRK as u8, KeyRange::single(YES as u8));
        s.bindings_mut().bind(b)
    });
    // the press flag of the device's key word is set for a press (`[input.key_flags]`)
    (p.key_code(TRK), p.key_code(YES), 1u32 << p.key_flags.press)
}

#[test]
fn without_an_owner_the_hook_answers_the_neutral_way() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    assert!(DK_SVC_OWNER.with(|_| ()).is_none());
    assert_eq!(key(1, 0), 0, "the stock walker runs");
}

#[test]
fn the_hook_swallows_a_completed_binding_and_passes_again_after_the_service_stops() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    let (trk, yes, press) = started_with_binding();
    assert_eq!(key(trk, press), 0, "the first key passes");
    assert_eq!(key(yes, press), 1, "the second key is swallowed");
    dk_svc_stop();
    assert_eq!(key(yes, press), 0, "after fini the stock walker runs");
}

#[test]
fn a_key_in_the_ui_task_with_the_owner_idle_enters_the_owner_and_is_not_refused() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    let (trk, yes, press) = started_with_binding();
    let hold = |f: &mut dyn FnMut()| {
        DK_SVC_OWNER.run((), |_| f());
    };
    let refused = || DK_SVC_OWNER.refused();
    let first = HookContext::UiTask.fire(&hold, &refused, &mut || key(trk, press));
    let second = HookContext::UiTask.fire(&hold, &refused, &mut || key(yes, press));
    assert_eq!(
        (first.result, second.result),
        (0, 1),
        "the owner saw both keys: the second completes the binding"
    );
    assert_eq!((first.refused, second.refused), (0, 0));
    dk_svc_stop();
}

#[test]
fn a_key_that_arrives_inside_a_call_of_the_service_is_refused_and_counted() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    let (trk, yes, press) = started_with_binding();
    // the hook fires inside a part call (a module's callback reaches the key walker): the stock walker runs and the service never sees the key
    let hold = |f: &mut dyn FnMut()| {
        DK_SVC_OWNER.run((), |_| f());
    };
    let refused = || DK_SVC_OWNER.refused();
    let inside = HookContext::InPartCall.fire(&hold, &refused, &mut || key(trk, press));
    assert_eq!(inside.result, 0, "the key passes to the stock walker");
    assert_eq!(inside.refused, 1, "refused and counted");
    assert_eq!(
        key(yes, press),
        0,
        "the refused first key was not seen: the second key alone completes nothing"
    );
    dk_svc_stop();
}

#[test]
fn the_row_reaches_the_object_through_the_owner_guard() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    dk_svc_start().expect("start");
    dkrt_test_support::contract::row_is_guarded(
        file::dk_svc_row(),
        &|f| {
            DK_SVC_OWNER.with(|_| f());
        },
        &|| DK_SVC_OWNER.refused(),
    );
    dk_svc_stop();
}

/// The queued `on` and `off` calls only run in the UI pass: the file must adopt the tick part, and no query or records part.
#[test]
fn the_file_adopts_the_tick_part_alone() {
    use dkrt_abi::provider::{
        check, PartLookup, PART_QUERY, PART_RECORDS, PART_TICK, QUERY_NEWEST, RECORDS_NEWEST,
        TICK_NEWEST,
    };
    // SAFETY: the row is a static of this binary
    let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
    assert!(matches!(
        row.part(PART_TICK, TICK_NEWEST),
        PartLookup::Found { .. }
    ));
    for (tag, newest) in [(PART_QUERY, QUERY_NEWEST), (PART_RECORDS, RECORDS_NEWEST)] {
        assert!(
            !matches!(row.part(tag, newest), PartLookup::Found { .. }),
            "part {tag}"
        );
    }
}

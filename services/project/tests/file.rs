//! The service file's own code over the owner cell, on the host: the tick, the write job's entries, the project scope table and the two exports reach the owner through
//! `DK_SVC_OWNER`, and answer the neutral way when there is none. The imports of the file (`dkc_*`) are stubs here, and so are the SDK calls (`glue/sdk_imports.rs`).
use dkrt_abi::provider::{check, PartLookup, PART_RECORDS, RECORDS_NEWEST};
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_OFF};
use std::sync::Mutex;

// the service file's source, as the ColdFire build has it: its code reaches the owner as `crate::DK_SVC_OWNER` and the pending record as `crate::hooks`
#[path = "../dks/src/lib.rs"]
pub mod file;
use file::{dk_svc_start, dk_svc_stop};
pub use file::{glue, hooks, DK_SVC_OWNER};

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

/// The cell is one per process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// One UI pass of the service in the phase it ticks in, as the runtime's tick calls the part (`ProviderHandle::tick`); with no owner the cell refuses it and nothing happens.
fn tick() {
    use dkrt_abi::provider::Ticker;
    use dkrt_abi::service::tick_phase;
    DK_SVC_OWNER.with(|p| Ticker::tick(p, &dkrt_svc_rt::ImportCore, tick_phase::LAST));
}

fn passes() -> Option<u32> {
    DK_SVC_OWNER.with(|p| p.host().passes())
}

#[test]
fn the_file_adopts_the_tick_part_and_no_records() {
    use dkrt_abi::provider::{PART_TICK, TICK_NEWEST};
    // SAFETY: the row is a static of this binary
    let row = unsafe { check(file::dk_svc_row(), 0..usize::MAX) }.expect("a valid row");
    assert!(
        matches!(row.part(PART_TICK, TICK_NEWEST), PartLookup::Found { .. }),
        "the tick of the pass is the Tick part"
    );
    assert!(
        !matches!(
            row.part(PART_RECORDS, RECORDS_NEWEST),
            PartLookup::Found { .. }
        ),
        "the service owns no record kind"
    );
}

#[test]
fn without_an_owner_the_entries_answer_the_neutral_way() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    assert!(DK_SVC_OWNER.with(|_| ()).is_none());
    tick();
    // SAFETY: the entries take no pointer the test does not give
    unsafe {
        assert_eq!(file::glue::dk_project_status(), 0);
        assert_eq!(
            file::glue::dk_project_current(core::ptr::null_mut(), core::ptr::null_mut()),
            dkrt_sdk::E_NOT_FOUND
        );
        let mut out = [0u8; 400];
        assert_eq!(file::glue::dk_project_list(0, out.as_mut_ptr(), 4), 0);
        assert_eq!(
            file::glue::dk_project_get(3, out.as_mut_ptr()),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(
            (file::glue::SCOPE.get)(b"m".as_ptr(), 1, b"k".as_ptr(), 1, core::ptr::null_mut(), 0),
            E_SET_NOKEY
        );
        assert_eq!(
            (file::glue::SCOPE.put)(b"m".as_ptr(), 1, b"k".as_ptr(), 1, b"v".as_ptr(), 1),
            E_SET_OFF
        );
        assert_eq!(
            (file::glue::SCOPE.remove)(b"m".as_ptr(), 1, b"k".as_ptr(), 1),
            E_SET_OFF
        );
        // no owner: the write job's entries do nothing and fail the step
        assert_eq!(
            file::glue::io_step(core::ptr::null_mut()),
            dkrt_sdk::E_NOT_FOUND
        );
    }
}

#[test]
fn the_tick_and_the_exports_reach_the_one_instance_that_start_made() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    dk_svc_start().expect("start");
    assert_eq!(passes(), Some(0));
    tick();
    tick();
    // SAFETY: as above
    unsafe { assert_eq!(file::glue::dk_project_status(), 0) };
    assert_eq!(passes(), Some(2), "both ticks reached the same instance");
    // a second start is refused and leaves the instance as it is
    assert!(dk_svc_start().is_err());
    assert_eq!(passes(), Some(2));
    dk_svc_stop();
    assert_eq!(passes(), None, "after fini there is no instance");
    tick();
    assert_eq!(passes(), None);
}

#[test]
fn an_export_called_inside_the_owner_answers_neutrally_and_changes_nothing() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    dk_svc_start().expect("start");
    // `with` refuses a nested call. Nothing in `tick` calls an export or the overlay table synchronously (the engine's module settings change only queues a reload), so this
    // is not reached on the device; the test pins that a nested call is refused and leaves the state as it was
    let nested = DK_SVC_OWNER.with(|_| {
        // SAFETY: as above
        unsafe {
            (
                file::glue::dk_project_status(),
                (file::glue::SCOPE.put)(b"m".as_ptr(), 1, b"k".as_ptr(), 1, b"v".as_ptr(), 1),
            )
        }
    });
    assert_eq!(nested, Some((0, E_SET_OFF)));
    assert_eq!(passes(), Some(0));
    dk_svc_stop();
}

#[test]
fn the_row_reaches_the_object_through_the_owner_guard() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let map = dkrt_test_support::address_map::AddressMap::new();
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

#[test]
fn the_status_export_answers_from_the_published_copy_while_the_owner_is_inside_a_call() {
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    dk_svc_start().expect("start");
    // the copy as an earlier tick left it (the engine has no bound project on the host to make bits)
    glue::DK_STATUS.with(&dkrt_svc_rt::ImportCore, |s| *s = 3);
    let refused = DK_SVC_OWNER.refused();
    // SAFETY: the export takes no pointer
    let inside = DK_SVC_OWNER.run(None, |_| Some(unsafe { glue::dk_project_status() }));
    assert_eq!(
        inside,
        Some(3),
        "the MIDI task gets the bits while the UI task is in a call"
    );
    assert_eq!(
        DK_SVC_OWNER.refused(),
        refused,
        "the export does not go through the guard"
    );
    // the tick publishes what the owner says
    tick();
    assert_eq!(
        unsafe { glue::dk_project_status() },
        DK_SVC_OWNER.with(|p| p.status()).unwrap()
    );
    assert_eq!(unsafe { glue::dk_project_status() }, 0);
    dk_svc_stop();
    // SAFETY: as above
    assert_eq!(unsafe { glue::dk_project_status() }, 0, "no service");
}

unsafe extern "C" fn part_nothing(_: *mut u8, _: u32) {}

#[test]
fn the_part_exports_take_the_calling_module_as_the_parts_owner_and_refuse_what_cannot_be_served() {
    use dkrt_sdk::{E_BUSY, E_CONTEXT, E_FORMAT, E_NOT_FOUND, E_RANGE};
    use std::sync::atomic::Ordering::SeqCst;
    let _locked = dkrt_test_support::contract::locked();
    let _t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    let mut out = core::ptr::null_mut::<u8>();
    // SAFETY: the exports take the pointers this test gives
    unsafe {
        // no owner: the service is not running, so the part may call again
        stubs::RUNNING.store(2, SeqCst);
        assert_eq!(
            glue::dk_project_part_register(3, Some(part_nothing), core::ptr::null_mut()),
            E_BUSY
        );
        dk_svc_start().expect("start");
        assert_eq!(
            glue::dk_project_part_register(3, None, core::ptr::null_mut()),
            E_FORMAT
        );
        assert_eq!(
            glue::dk_project_part_register(2, Some(part_nothing), core::ptr::null_mut()),
            dkrt_sdk::E_RANGE
        );
        assert_eq!(
            glue::dk_project_part_register(300, Some(part_nothing), core::ptr::null_mut()),
            E_RANGE
        );
        // outside module code nobody owns the callback
        stubs::RUNNING.store(0, SeqCst);
        assert_eq!(
            glue::dk_project_part_register(3, Some(part_nothing), core::ptr::null_mut()),
            E_CONTEXT
        );
        stubs::RUNNING.store(2, SeqCst);
        assert_eq!(
            glue::dk_project_part_register(3, Some(part_nothing), core::ptr::null_mut()),
            0
        );
        assert_eq!(
            glue::dk_project_part_register(4, Some(part_nothing), core::ptr::null_mut()),
            E_BUSY
        );
        // a project is not current on the host: the window is off, and a null out is a range error
        assert_eq!(
            glue::dk_project_part_splice(3, 0, 0, 4, &mut out),
            dkrt_sdk::proto::E_SET_OFF
        );
        assert_eq!(
            glue::dk_project_part_splice(3, 0, 0, 4, core::ptr::null_mut()),
            E_RANGE
        );
        let mut bytes = core::ptr::null::<u8>();
        assert_eq!(
            glue::dk_project_part_bytes(3, &mut bytes),
            dkrt_sdk::proto::E_SET_OFF
        );
        assert_eq!(glue::dk_project_part_bytes(4, &mut bytes), E_NOT_FOUND);
        assert_eq!(glue::dk_project_part_reserve(3, 100), 0);
        // the tick fires nothing that is not due (the stub of the core does not run a callback)
        glue::tick(core::ptr::null_mut());
        assert_eq!(glue::dk_project_part_unregister(3), 0);
        assert_eq!(glue::dk_project_part_unregister(3), E_NOT_FOUND);
        assert_eq!(glue::dk_project_part_reserve(3, 100), E_NOT_FOUND);
    }
    stubs::RUNNING.store(0, SeqCst);
    dk_svc_stop();
}

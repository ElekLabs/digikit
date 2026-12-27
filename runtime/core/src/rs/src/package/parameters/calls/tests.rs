//! The C calls over the real wiring: the running services, the resident table and the gate. The firmware functions are fakes in the resident table that record what was asked.
use super::*;
use crate::package::fixture_provider::Fixture;
use crate::package::provider_rows;
use crate::platform::ProfileGuard;
use crate::resident::TABLE;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{Row, RowCode, SCOPE_KIT, SCOPE_TRACK};
use dkrt_abi::profiles;
use dkrt_abi::provider::{name_hash, ParameterStore, Provider};
use dkrt_abi::resident::{Group, ParameterFns, ResidentTable};
use dkrt_sdk::proto::E_SET_NO_PROJECT;
use dkrt_sdk::{E_NOT_FOUND, E_RANGE};
use dkrt_test_support::address_map::AddressMap;
use std::boxed::Box;
use std::cell::{Cell, RefCell};
use std::vec::Vec;

/// The device address the fake project answers with.
const PROJECT: u32 = 0x4000_0000;
const KNOB: TargetId = TargetId::new(1, 2);
const EFFECT: TargetId = TargetId::new(1, 3);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asked {
    Project,
    ObjectOf(u32, u32),
    Set(u32, i32, u32),
    KeyDown,
}

std::thread_local! {
    static ASKED: RefCell<Vec<Asked>> = const { RefCell::new(Vec::new()) };
    static NO_PROJECT: Cell<bool> = const { Cell::new(false) };
    static NO_OBJECT: Cell<bool> = const { Cell::new(false) };
}

fn note(asked: Asked) {
    ASKED.with_borrow_mut(|all| all.push(asked));
}

fn asked() -> Vec<Asked> {
    ASKED.take()
}

unsafe extern "C" fn project() -> u32 {
    note(Asked::Project);
    if NO_PROJECT.get() {
        0
    } else {
        PROJECT
    }
}
unsafe extern "C" fn object_of(_: *mut u8, code: u32, track: u32) -> *mut u8 {
    note(Asked::ObjectOf(code, track));
    if NO_OBJECT.get() {
        core::ptr::null_mut()
    } else {
        0x1000 as *mut u8
    }
}
unsafe extern "C" fn set_value(
    _: *const u8,
    code: u32,
    raw: i32,
    track: u32,
    _: u32,
    _: u32,
    _: u32,
) -> u32 {
    note(Asked::Set(code, raw, track));
    0
}
unsafe extern "C" fn key_down(_: u32) -> u32 {
    note(Asked::KeyDown);
    0
}

/// One knob per track and one of the kit.
struct Knobs;

impl<C: CoreApi> Provider<C> for Knobs {
    fn start_in(_: &C, slot: &mut core::mem::MaybeUninit<Knobs>) -> Result<(), i32> {
        slot.write(Knobs);
        Ok(())
    }
}

impl<C: CoreApi> ParameterStore<C> for Knobs {
    fn find(&self, _: &C, id: TargetId) -> Option<Row> {
        [KNOB, EFFECT]
            .iter()
            .position(|&p| p == id)
            .map(|at| Row(at as u32))
    }
    fn id_at(&self, _: &C, index: u32) -> Option<TargetId> {
        [KNOB, EFFECT].get(index as usize).copied()
    }
    fn info(&self, _: &C, row: Row) -> ParameterInfo {
        ParameterInfo {
            max: 0x7f00,
            scope: if row.0 == 0 { SCOPE_TRACK } else { SCOPE_KIT },
            ..ParameterInfo::EMPTY
        }
    }
    fn row_code(&self, _: &C, row: Row, _: Track) -> Result<RowCode, Status> {
        Ok(RowCode(100 + row.0))
    }
}

/// The service in the running table and the fakes in the resident table, for one test.
struct Wired;

const RECORD: usize = dkrt_abi::REC_CEIL + dkrt_sdk::PROVIDER_MAX - 2;

impl Wired {
    fn new() -> Wired {
        let fns: &'static Group<ParameterFns> = Box::leak(Box::new(Group::new(ParameterFns {
            project: Some(project),
            object_of: Some(object_of),
            set_value: Some(set_value),
            key_down: Some(key_down),
            invalidate: None,
        })));
        let table: &'static ResidentTable = Box::leak(Box::new(ResidentTable {
            parameters: fns,
            ..TABLE
        }));
        unsafe {
            crate::package::resident::install(table).expect("the table fits the package");
            let row = Fixture::of::<Knobs>("parameter_calls")
                .parameters::<Knobs>()
                .source();
            assert_eq!(provider_rows::add(RECORD, row, None), OK);
        }
        NO_PROJECT.set(false);
        NO_OBJECT.set(false);
        asked();
        Wired
    }
}

impl Drop for Wired {
    fn drop(&mut self) {
        // SAFETY: the test holds the lock of the package
        unsafe {
            provider_rows::remove(RECORD);
            crate::package::resident::install(&TABLE).expect("the table fits the package");
        }
    }
}

/// Run `test` under the package lock, on `device`, with the project's address mapped.
fn on(device: dkrt_abi::platform::DeviceProfile, test: impl FnOnce()) {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    let _device = ProfileGuard::set(device);
    let mut project = [0u8; 16];
    let map = AddressMap::new();
    map.map(PROJECT..PROJECT + 16, project.as_mut_ptr());
    let _space = map.install();
    let _wired = Wired::new();
    test();
}

fn get(p: TargetId, track: u32) -> i32 {
    let mut value = 0;
    // SAFETY: `value` is writable
    unsafe { dk_param_get(p, track, &mut value) }
}

#[test]
fn a_track_the_syntakt_bars_reaches_no_firmware_function() {
    on(profiles::ST, || {
        for track in profiles::ST.sound_tracks..=16 {
            assert_eq!(get(KNOB, track), E_RANGE, "track {track}");
            assert_eq!(dk_param_set(KNOB, track, 0x100), E_RANGE, "track {track}");
        }
        assert_eq!(get(EFFECT, 0), E_RANGE);
        assert_eq!(dk_param_set(EFFECT, 0, 0x100), E_RANGE);
        assert_eq!(asked(), []);
        // the same wiring does reach the firmware for a digital track
        assert_eq!(dk_param_set(KNOB, 0, 0x100), OK);
        assert!(asked().contains(&Asked::Set(100, 0x100, 0)));
    });
}

#[test]
fn find_next_and_info_ask_the_firmware_nothing() {
    on(profiles::ST, || {
        let mut p = TargetId::new(0, 0);
        let mut info = ParameterInfo::EMPTY;
        // SAFETY: the pointers are to locals
        unsafe {
            assert_eq!(dk_param_next(&mut p), OK);
            assert_eq!(dk_param_info(p, &mut info), OK);
            let absent = b"no/such\0".as_ptr();
            assert_eq!(dk_param_find(absent, absent, &mut p), E_NOT_FOUND);
        }
        assert_eq!(asked(), []);
    });
}

#[test]
fn before_the_project_is_made_get_and_set_ask_nothing_more() {
    on(profiles::DT2, || {
        NO_PROJECT.set(true);
        assert_eq!(get(KNOB, 0), E_SET_NO_PROJECT);
        assert_eq!(asked(), [Asked::Project]);
        assert_eq!(dk_param_set(KNOB, 0, 0x100), E_SET_NO_PROJECT);
        let after: Vec<Asked> = asked()
            .into_iter()
            .filter(|&a| a != Asked::KeyDown)
            .collect();
        assert_eq!(after, [Asked::Project]);
    });
}

#[test]
fn no_parameter_object_refuses_get_and_set() {
    on(profiles::DT2, || {
        NO_OBJECT.set(true);
        assert_eq!(get(KNOB, 0), E_NOT_FOUND);
        assert_eq!(dk_param_set(KNOB, 0, 0x100), E_NOT_FOUND);
        assert!(!asked().iter().any(|a| matches!(a, Asked::Set(..))));
    });
}

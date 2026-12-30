//! The C calls over the real wiring: the running services, the resident table and the gate. The firmware functions are fakes in the resident table that record what was asked.
use super::*;
use crate::package::declarations;
use crate::package::fixture_provider::Fixture;
use crate::package::provider_rows;
use crate::package::records::{self, test_module};
use crate::platform::ProfileGuard;
use crate::resident::TABLE;
use core::ptr::NonNull;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode};
use dkrt_abi::profiles;
use dkrt_abi::provider::{name_hash, ParameterStore, Provider};
use dkrt_abi::resident::{Group, ParameterFns, ResidentTable};
use dkrt_sdk::declaration as layout;
use dkrt_sdk::proto::E_SET_NO_PROJECT;
use dkrt_sdk::{E_NOT_FOUND, E_RANGE};
use dkrt_test_support::address_map::AddressMap;
use std::boxed::Box;
use std::cell::{Cell, RefCell};
use std::vec::Vec;

/// The device address the fake project answers with.
const PROJECT: u32 = 0x4000_0000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asked {
    Project,
    ObjectOf(u32, u32),
    /// The code, the value, the track and the setter's three switches.
    Set(u32, i32, u32, [u32; 3]),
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
    record_lock: u32,
    send_midi: u32,
    tell_page: u32,
) -> u32 {
    note(Asked::Set(
        code,
        raw,
        track,
        [record_lock, send_midi, tell_page],
    ));
    0
}
unsafe extern "C" fn key_down(_: u32) -> u32 {
    note(Asked::KeyDown);
    0
}

/// The rows of the module's knobs.
struct Knobs;

impl<C: CoreApi> Provider<C> for Knobs {
    fn start_in(_: &C, slot: &mut core::mem::MaybeUninit<Knobs>) -> Result<(), i32> {
        slot.write(Knobs);
        Ok(())
    }
}

impl<C: CoreApi> ParameterStore<C> for Knobs {
    fn row_code(
        &self,
        _: &C,
        at: &ParameterPlace,
        _: Option<Track>,
        _: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        let kit = u32::from(at.unit_kind) == unit_kind::EFFECT;
        Ok(RowCode(100 + u32::from(kit)))
    }
}

const MODULE: &str = "made";
const BASE: u32 = 0x0100_0000;

/// The image of a module with one machine knob (`knob`) and one effect knob (`wet`), as its tables lie in memory, and the `EXPORTS` items of its header table.
fn module_image() -> (&'static mut [u8], Vec<u8>) {
    let image: &'static mut [u8] = Vec::leak(vec![0u8; 0x800]);
    let mut exports = Vec::new();
    let mut text_at = 0x600;
    let mut word = |image: &mut [u8], at: usize, w: u32| {
        image[at..at + 4].copy_from_slice(&w.to_be_bytes());
    };
    let mut text = |image: &mut [u8], t: &str| {
        let at = text_at;
        image[at..at + t.len()].copy_from_slice(t.as_bytes());
        text_at += t.len() + 1;
        BASE + at as u32
    };
    let identity = [
        layout::IDENTITY_DEF_ID,
        layout::IDENTITY_DEF_LABEL,
        layout::IDENTITY_DEF_SHORT_LABEL,
    ];
    let mut at = 0x10;
    for (export, count, bytes, rows) in [
        (
            "dk_module_machines",
            0x000,
            layout::MACHINE_DEF_BYTES,
            &[("m", "")][..],
        ),
        (
            "dk_module_effects",
            0x004,
            layout::EFFECT_DEF_BYTES,
            &[("e", "")][..],
        ),
        (
            "dk_module_parameters",
            0x008,
            layout::PARAMETER_DEF_BYTES,
            &[("knob", "m"), ("wet", "e")][..],
        ),
    ] {
        let symbol = std::format!("{export}_count");
        for (name, offset) in [(export, at), (symbol.as_str(), count)] {
            exports.extend(name_hash(name).to_be_bytes());
            exports.extend((offset as u32).to_be_bytes());
        }
        word(image, count, rows.len() as u32);
        for &(id, unit) in rows {
            word(image, at, bytes);
            let value = text(image, id);
            for field in identity {
                word(image, at + field as usize, value);
            }
            if !unit.is_empty() {
                let unit = text(image, unit);
                word(image, at + layout::PARAMETER_DEF_UNIT as usize, unit);
            }
            at += bytes as usize;
        }
    }
    (image, exports)
}

fn knob() -> TargetId {
    TargetId::new(name_hash(MODULE), name_hash("knob"))
}

fn effect() -> TargetId {
    TargetId::new(name_hash(MODULE), name_hash("wet"))
}

/// The service in the running table and the fakes in the resident table, for one test.
struct Wired;

const RECORD: usize = dkrt_abi::REC_CEIL + dkrt_sdk::PROVIDER_MAX - 2;
/// The record of the module that declares the knobs.
const DECLARING: usize = 0;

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
            records::reset();
            let row = Fixture::of::<Knobs>("parameter_calls")
                .parameters::<Knobs>()
                .source();
            assert_eq!(provider_rows::add(RECORD, row, None), OK);
            test_module(DECLARING).name[..MODULE.len()].copy_from_slice(MODULE.as_bytes());
            let (image, exports) = module_image();
            let len = image.len() as u32;
            let image = NonNull::new(image.as_mut_ptr()).expect("an image");
            let admitted = declarations::admit(&REAL_CORE, DECLARING, image, BASE, len, &exports);
            assert_eq!(admitted, Ok(()));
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
            records::reset();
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
            assert_eq!(get(knob(), track), E_RANGE, "track {track}");
            assert_eq!(dk_param_set(knob(), track, 0x100), E_RANGE, "track {track}");
            assert_eq!(
                dk_param_turn(knob(), track, 0x100),
                E_RANGE,
                "track {track}"
            );
        }
        assert_eq!(get(effect(), 0), E_RANGE);
        assert_eq!(dk_param_set(effect(), 0, 0x100), E_RANGE);
        assert_eq!(dk_param_turn(effect(), 0, 0x100), E_RANGE);
        assert_eq!(asked(), []);
        // the same wiring does reach the firmware for a digital track
        assert_eq!(dk_param_set(knob(), 0, 0x100), OK);
        assert!(asked().contains(&Asked::Set(100, 0x100, 0, [0, 0, 1])));
        assert_eq!(dk_param_turn(knob(), 0, 0x200), OK);
        assert!(asked().contains(&Asked::Set(100, 0x200, 0, [1, 1, 1])));
    });
}

#[test]
fn a_received_value_lands_with_its_switches() {
    on(profiles::DT2, || {
        assert_eq!(dk_param_receive(knob(), 0, 0x100), OK);
        assert!(asked().contains(&Asked::Set(100, 0x100, 0, [1, 0, 1])));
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
        assert_eq!(get(knob(), 0), E_SET_NO_PROJECT);
        assert_eq!(asked(), [Asked::Project]);
        assert_eq!(dk_param_set(knob(), 0, 0x100), E_SET_NO_PROJECT);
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
        assert_eq!(get(knob(), 0), E_NOT_FOUND);
        assert_eq!(dk_param_set(knob(), 0, 0x100), E_NOT_FOUND);
        assert!(!asked().iter().any(|a| matches!(a, Asked::Set(..))));
    });
}

#[test]
fn a_service_gets_the_code_from_the_store_that_owns_the_knob() {
    on(profiles::DT2, || {
        assert_eq!(REAL_CORE.parameter_code(knob(), 0), 100);
        assert_eq!(REAL_CORE.parameter_code(effect(), 16), 101);
        let gone = TargetId::new(name_hash(MODULE), name_hash("none"));
        assert_eq!(REAL_CORE.parameter_code(gone, 0), E_NOT_FOUND);
        // nothing is asked of the firmware and nothing is written
        assert_eq!(asked(), []);
    });
}

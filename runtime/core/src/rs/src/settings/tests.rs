use super::*;

#[test]
fn the_load_state_says_none_loaded_or_damaged() {
    assert_eq!(
        load_state(set::NONE, 0),
        0,
        "no valid copy, nothing damaged"
    );
    assert_eq!(
        load_state(set::NONE, 2),
        0,
        "both copies damaged: still no record"
    );
    assert_eq!(load_state(0, 0), 1);
    assert_eq!(load_state(1, 0), 1);
    assert_eq!(load_state(0, 1), 2, "A taken, B damaged");
    assert_eq!(load_state(1, 1), 2, "B taken, A damaged");
}

#[test]
fn the_next_write_goes_to_the_other_copy_with_the_next_seq() {
    assert_eq!(next_write(0, 4), (1, 5));
    assert_eq!(next_write(1, 9), (0, 10));
    assert_eq!(next_write(set::NONE, 0), (0, 1), "no valid copy: A, seq 1");
    assert_eq!(next_write(1, u32::MAX), (0, 0), "the seq wraps");
}

#[test]
fn a_change_is_written_once_it_has_been_quiet_for_the_delay() {
    let (changed, delay) = (1000u32, 3000u32);
    assert!(
        !write_due(changed, changed, delay, 5, 5),
        "right after the change"
    );
    assert!(!write_due(changed + delay - 1, changed, delay, 5, 5));
    assert!(write_due(changed + delay, changed, delay, 5, 5));
    // the clock wraps between the change and now
    let near_end = u32::MAX - 100;
    assert!(!write_due(
        near_end.wrapping_add(delay - 1),
        near_end,
        delay,
        5,
        5
    ));
    assert!(write_due(
        near_end.wrapping_add(delay),
        near_end,
        delay,
        5,
        5
    ));
}

#[test]
fn a_block_counter_that_does_not_move_is_taken_for_dead_after_many_passes() {
    let (changed, delay) = (7u32, 3000u32);
    assert!(!write_due(changed, changed, delay, DEAD_PASSES - 1, 0));
    assert!(write_due(changed, changed, delay, DEAD_PASSES, 0));
    assert!(!write_due(
        changed,
        changed,
        delay,
        10 + DEAD_PASSES - 1,
        10
    ));
}

// ---- the settings overlay of the module calls (settings_overlay.rs) ---------------------------------------------------------------

use crate::package::settings_overlay;
use dkrt_abi::service::{SettingsOverlay, SETTINGS_OVERLAY_VERSION};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::vec::Vec;

/// The overlay's entries as the service holds them, `<id>/<key>`.
static ENTRIES: Mutex<BTreeMap<Vec<u8>, Vec<u8>>> = Mutex::new(BTreeMap::new());
unsafe fn full(id: *const u8, il: u32, key: *const u8, kl: u32) -> Vec<u8> {
    [
        core::slice::from_raw_parts(id, il as usize),
        b"/",
        core::slice::from_raw_parts(key, kl as usize),
    ]
    .concat()
}
/// What the table was asked, in order: `get`, `put` (with the value) and `remove` of `<id>/<key>`.
static CALLS: Mutex<Vec<std::string::String>> = Mutex::new(Vec::new());
fn log(verb: &str, full: &[u8], value: Option<&[u8]>) {
    let mut line = std::format!("{verb} {}", std::string::String::from_utf8_lossy(full));
    if let Some(v) = value {
        line += &std::format!(" = {}", std::string::String::from_utf8_lossy(v));
    }
    CALLS.lock().unwrap().push(line);
}
/// What the table's `put` answers from now on instead of storing (`None`: stores).
pub(crate) fn answer_put(answer: Option<i32>) {
    *PUT_ANSWER.lock().unwrap() = answer;
}
/// The value the project layer holds for `<id>/<key>`.
pub(crate) fn set_overlay_entry(full: &[u8], value: &[u8]) {
    ENTRIES
        .lock()
        .unwrap()
        .insert(full.to_vec(), value.to_vec());
}
/// The calls the overlay table got since `setup`.
pub(crate) fn overlay_calls() -> Vec<std::string::String> {
    CALLS.lock().unwrap().clone()
}
unsafe extern "C" fn p_get(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    out: *mut u8,
    cap: u32,
) -> i32 {
    log("get", &full(id, il, key, kl), None);
    match ENTRIES.lock().unwrap().get(&full(id, il, key, kl)) {
        None => E_SET_NOKEY,
        Some(v) if v.len() > cap as usize => E_SET_VALUE,
        Some(v) => {
            core::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len());
            v.len() as i32
        }
    }
}
/// What the table's `put` answers instead of storing, when set.
static PUT_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
unsafe extern "C" fn p_put(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    v: *const u8,
    len: u32,
) -> i32 {
    log(
        "put",
        &full(id, il, key, kl),
        Some(core::slice::from_raw_parts(v, len as usize)),
    );
    if let Some(a) = *PUT_ANSWER.lock().unwrap() {
        return a;
    }
    ENTRIES.lock().unwrap().insert(
        full(id, il, key, kl),
        core::slice::from_raw_parts(v, len as usize).to_vec(),
    );
    0
}
/// What the table's `remove` answers after removing, when set.
static REMOVE_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
unsafe extern "C" fn p_remove(id: *const u8, il: u32, key: *const u8, kl: u32) -> i32 {
    log("remove", &full(id, il, key, kl), None);
    ENTRIES.lock().unwrap().remove(&full(id, il, key, kl));
    REMOVE_ANSWER.lock().unwrap().unwrap_or(0)
}
unsafe extern "C" fn p_module_removed(_: *const u8, _: u32) {}

static SCOPE: SettingsOverlay = SettingsOverlay {
    version: SETTINGS_OVERLAY_VERSION,
    get: p_get,
    put: p_put,
    remove: p_remove,
    module_removed: p_module_removed,
};

/// An empty settings record in RAM and a loaded module `test/m` at record 0 (handle 1); an overlay is set when `service`.
pub(crate) unsafe fn setup(service: bool) {
    // nothing of a test before this one stays: its copy on the card, its dirty mark (a flush would write to a card whose layout this thread has not set)
    let s = state();
    *s = State::INITIAL;
    s.loaded = 1;
    set::init(&mut area()[..], 0);
    ENTRIES.lock().unwrap().clear();
    CALLS.lock().unwrap().clear();
    *PUT_ANSWER.lock().unwrap() = None;
    *REMOVE_ANSWER.lock().unwrap() = None;
    let m = crate::module_entries::tests::host_module(0);
    m.used = 1;
    m.name = [0; 32];
    m.name[..6].copy_from_slice(b"test/m");
    if service {
        crate::dlog::set_source_for_test(1);
        settings_overlay::set(&SCOPE);
        crate::dlog::set_source_for_test(0);
    }
}
/// The record of the overlay a test sets beside loaded modules: past every record one loads into.
const LAYER_RECORD: u8 = 30;

/// An empty settings record in RAM and an open project that holds nothing, beside whatever modules the test loads.
pub(crate) unsafe fn record_and_project() {
    let s = state();
    *s = State::INITIAL;
    s.loaded = 1;
    set::init(&mut area()[..], 0);
    ENTRIES.lock().unwrap().clear();
    *PUT_ANSWER.lock().unwrap() = None;
    *REMOVE_ANSWER.lock().unwrap() = None;
    crate::dlog::set_source_for_test(LAYER_RECORD + 1);
    settings_overlay::set(&SCOPE);
    crate::dlog::set_source_for_test(0);
}
/// Another project becomes current: the layer holds its values (`entries`), and the ones of the project before are returned.
pub(crate) fn swap_project(entries: BTreeMap<Vec<u8>, Vec<u8>>) -> BTreeMap<Vec<u8>, Vec<u8>> {
    std::mem::replace(&mut ENTRIES.lock().unwrap(), entries)
}
pub(crate) unsafe fn close_project() {
    settings_overlay::withdraw(usize::from(LAYER_RECORD));
}
pub(crate) unsafe fn teardown() {
    settings_overlay::withdraw(0);
    crate::module_entries::tests::host_module(0).used = 0;
}
pub(crate) fn overlay_value(key: &[u8]) -> Option<Vec<u8>> {
    ENTRIES.lock().unwrap().get(key).cloned()
}
unsafe fn rd(key: &[u8]) -> i32 {
    let mut out = [0u8; 8];
    module_get(1, key.as_ptr(), out.as_mut_ptr(), 8)
}

#[test]
fn without_the_service_module_settings_are_the_record_alone() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(false);
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"v".as_ptr(), 1), 0);
        assert_eq!(rd(b"k\0"), 1);
        assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
        assert_eq!(rd(b"k\0"), E_SET_NOKEY);
        assert!(ENTRIES.lock().unwrap().is_empty());
        teardown();
    }
}

/// A second loaded module `test/n` at record 1 (handle 2).
unsafe fn second_module() {
    let m = crate::module_entries::tests::host_module(1);
    m.used = 1;
    m.name = [0; 32];
    m.name[..6].copy_from_slice(b"test/n");
}

#[test]
fn the_same_key_of_two_modules_is_two_records_and_a_remove_leaves_the_other() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(false);
        second_module();
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"A1".as_ptr(), 2), 0);
        assert_eq!(module_put(2, b"k\0".as_ptr(), b"B2".as_ptr(), 2), 0);
        let mut out = [0u8; 8];
        assert_eq!(get(b"test/m/k", &mut out), 2);
        assert_eq!(&out[..2], b"A1");
        assert_eq!(get(b"test/n/k", &mut out), 2);
        assert_eq!(&out[..2], b"B2");
        assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 2);
        assert_eq!(&out[..2], b"A1");
        assert_eq!(module_get(2, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 2);
        assert_eq!(&out[..2], b"B2");
        assert_eq!(module_remove(2, b"k\0".as_ptr()), 0);
        assert_eq!(
            get(b"test/m/k", &mut out),
            2,
            "removing the key of B leaves the key of A"
        );
        assert_eq!(
            module_get(2, b"k\0".as_ptr(), out.as_mut_ptr(), 8),
            E_SET_NOKEY
        );
        crate::module_entries::tests::host_module(1).used = 0;
        teardown();
    }
}

#[test]
fn a_module_key_that_breaks_the_rules_or_a_stale_handle_is_refused_and_writes_nothing() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(false);
        let dirty = state().dirty;
        // the stored key is `test/m/` and the key: 47 bytes at most, so 40 are the longest the module has
        let longest = [&[b'k'; 40][..], b"\0"].concat();
        let too_long = [&[b'k'; 41][..], b"\0"].concat();
        let writes = state().writes;
        for key in [
            &too_long[..],
            b"../test/n/k\0",
            b"a/../b\0",
            b"/other\0",
            b"has space\0",
            b"\0",
        ] {
            let k = key.as_ptr();
            assert_eq!(module_put(1, k, b"x".as_ptr(), 1), E_SET_KEY, "put {key:?}");
            assert_eq!(
                module_get(1, k, [0u8; 8].as_mut_ptr(), 8),
                E_SET_KEY,
                "get {key:?}"
            );
            assert_eq!(module_remove(1, k), E_SET_KEY, "remove {key:?}");
        }
        // a handle of no loaded module (0, an empty record, past the table) is the same refusal
        for handle in [0, 2, dkrt_abi::REC_CEIL as u32 + 1] {
            assert_eq!(
                module_put(handle, b"k\0".as_ptr(), b"x".as_ptr(), 1),
                E_SET_KEY,
                "handle {handle}"
            );
        }
        assert_eq!(state().dirty, dirty, "nothing was written to the record");
        assert_eq!(flush_if_dirty(), OK);
        assert_eq!(
            state().writes,
            writes,
            "and no sector of the store was written"
        );
        // the boundary: the longest legal key is taken, one byte more is not
        assert_eq!(
            module_put(1, longest.as_ptr(), b"x".as_ptr(), 1),
            0,
            "40 bytes"
        );
        assert_eq!(module_get(1, longest.as_ptr(), [0u8; 8].as_mut_ptr(), 8), 1);
        assert_eq!(
            module_put(1, too_long.as_ptr(), b"x".as_ptr(), 1),
            E_SET_KEY,
            "41 bytes"
        );
        teardown();
    }
}

#[test]
fn with_an_overlay_a_read_prefers_it_and_a_write_goes_to_both() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        // the record's value is the answer while the overlay holds none
        assert_eq!(put(b"test/m/k", b"rec"), 0);
        let mut out = [0u8; 8];
        assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
        assert_eq!(&out[..3], b"rec");
        // the overlay's value wins
        ENTRIES
            .lock()
            .unwrap()
            .insert(b"test/m/k".to_vec(), b"proj".to_vec());
        assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 4);
        assert_eq!(&out[..4], b"proj");
        // a write: the record has the last used value and so has the overlay
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
        let mut rec = [0u8; 8];
        assert_eq!(get(b"test/m/k", &mut rec), 3);
        assert_eq!(&rec[..3], b"new");
        assert_eq!(
            ENTRIES
                .lock()
                .unwrap()
                .get(&b"test/m/k".to_vec())
                .map(|v| v.as_slice()),
            Some(&b"new"[..])
        );
        // a remove leaves neither
        assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
        assert_eq!(get(b"test/m/k", &mut rec), E_SET_NOKEY);
        assert!(ENTRIES.lock().unwrap().is_empty());
        teardown();
    }
}

#[test]
fn a_write_the_overlay_refuses_leaves_the_record_unchanged() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        assert_eq!(put(b"test/m/k", b"old"), 0);
        *PUT_ANSWER.lock().unwrap() = Some(E_SET_FULL);
        assert_eq!(
            module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3),
            E_SET_FULL
        );
        let mut rec = [0u8; 8];
        assert_eq!(get(b"test/m/k", &mut rec), 3);
        assert_eq!(&rec[..3], b"old");
        // another answer is a refusal too: the record stays
        *PUT_ANSWER.lock().unwrap() = Some(dkrt_sdk::proto::E_STATE);
        assert_eq!(
            module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3),
            dkrt_sdk::proto::E_STATE
        );
        assert_eq!(get(b"test/m/k", &mut rec), 3);
        assert_eq!(&rec[..3], b"old");
        // the provider has nothing to layer now (`E_SET_OFF`): the record alone takes it
        *PUT_ANSWER.lock().unwrap() = Some(E_SET_OFF);
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
        assert_eq!(get(b"test/m/k", &mut rec), 3);
        assert_eq!(&rec[..3], b"new");
        teardown();
    }
}

/// Fill the record until it takes no further 900-byte value.
unsafe fn fill_record() {
    let mut i = 0u32;
    loop {
        let key = std::format!("fill/{i}");
        if put(key.as_bytes(), &[7u8; 900]) != 0 {
            break;
        }
        i += 1;
    }
}

#[test]
fn a_put_the_record_refuses_never_reaches_the_overlay() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"old".as_ptr(), 3), 0);
        fill_record();
        // the record has no room for a value of 1000 bytes in place of 3: the module is told, and reads the old value from the overlay as before
        let big = [9u8; 1000];
        assert_eq!(
            module_put(1, b"k\0".as_ptr(), big.as_ptr(), 1000),
            E_SET_FULL
        );
        assert_eq!(
            ENTRIES
                .lock()
                .unwrap()
                .get(&b"test/m/k".to_vec())
                .map(|v| v.as_slice()),
            Some(&b"old"[..])
        );
        let mut out = [0u8; 8];
        assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
        assert_eq!(&out[..3], b"old");
        // a new key with no room: the overlay holds no entry for it
        assert_eq!(
            module_put(1, b"n\0".as_ptr(), big.as_ptr(), 1000),
            E_SET_FULL
        );
        assert!(!ENTRIES.lock().unwrap().contains_key(&b"test/m/n".to_vec()));
        // a value that fits in place of the old one is taken by both
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3), 0);
        assert_eq!(
            ENTRIES
                .lock()
                .unwrap()
                .get(&b"test/m/k".to_vec())
                .map(|v| v.as_slice()),
            Some(&b"new"[..])
        );
        teardown();
    }
}

#[test]
fn with_the_settings_off_a_put_and_a_remove_leave_the_overlay_alone() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"old".as_ptr(), 3), 0);
        state().off = 1;
        assert_eq!(
            module_put(1, b"k\0".as_ptr(), b"new".as_ptr(), 3),
            E_SET_OFF
        );
        assert_eq!(module_remove(1, b"k\0".as_ptr()), E_SET_OFF);
        assert_eq!(
            ENTRIES
                .lock()
                .unwrap()
                .get(&b"test/m/k".to_vec())
                .map(|v| v.as_slice()),
            Some(&b"old"[..])
        );
        state().off = 0;
        let mut out = [0u8; 8];
        assert_eq!(module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 8), 3);
        assert_eq!(&out[..3], b"old");
        teardown();
    }
}

#[test]
fn a_remove_the_overlay_refuses_leaves_the_record_and_the_overlay() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        assert_eq!(module_put(1, b"k\0".as_ptr(), b"v".as_ptr(), 1), 0);
        *REMOVE_ANSWER.lock().unwrap() = Some(dkrt_sdk::proto::E_STATE);
        assert_eq!(module_remove(1, b"k\0".as_ptr()), dkrt_sdk::proto::E_STATE);
        let mut rec = [0u8; 8];
        assert_eq!(get(b"test/m/k", &mut rec), 1);
        // the provider has nothing to layer now: the record alone drops the key
        *REMOVE_ANSWER.lock().unwrap() = Some(E_SET_OFF);
        assert_eq!(module_remove(1, b"k\0".as_ptr()), 0);
        assert_eq!(get(b"test/m/k", &mut rec), E_SET_NOKEY);
        teardown();
    }
}

#[test]
fn the_runtimes_own_keys_do_not_pass_through_the_overlay() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        setup(true);
        // the runtime's own `put` (the core's `settings_put`, the menu's `dkrt_settings_put`) is device scope: a route or a send never reaches the overlay
        assert_eq!(put(b"fx/route/test/x", b"\x01"), 0);
        assert_eq!(put(b"fx/send/test/x", b"\x07"), 0);
        assert!(ENTRIES.lock().unwrap().is_empty());
        // and a module cannot reach them: its keys are `<id>/<key>`
        let mut out = [0u8; 4];
        assert_eq!(
            module_get(1, b"fx/route/test/x\0".as_ptr(), out.as_mut_ptr(), 4),
            E_SET_KEY
        );
        teardown();
    }
}

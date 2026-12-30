use super::*;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_KEY, E_SET_NOKEY};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::vec::Vec;

/// The service's table as a map of `<id>/<key>`.
static STORE: Mutex<BTreeMap<Vec<u8>, Vec<u8>>> = Mutex::new(BTreeMap::new());
/// What the table's `put` answers instead of storing, when set.
static PUT_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
/// What the table's `remove` answers (after removing), when set.
static REMOVE_ANSWER: Mutex<Option<i32>> = Mutex::new(None);
fn full(id: &[u8], key: &[u8]) -> Vec<u8> {
    [id, b"/", key].concat()
}
unsafe extern "C" fn t_get(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    out: *mut u8,
    cap: u32,
) -> i32 {
    let k = full(
        core::slice::from_raw_parts(id, il as usize),
        core::slice::from_raw_parts(key, kl as usize),
    );
    match STORE.lock().unwrap().get(&k) {
        None => E_SET_NOKEY,
        Some(v) if v.len() > cap as usize => E_SET_VALUE,
        Some(v) => {
            core::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len());
            v.len() as i32
        }
    }
}
unsafe extern "C" fn t_put(
    id: *const u8,
    il: u32,
    key: *const u8,
    kl: u32,
    value: *const u8,
    len: u32,
) -> i32 {
    let k = full(
        core::slice::from_raw_parts(id, il as usize),
        core::slice::from_raw_parts(key, kl as usize),
    );
    if let Some(a) = *PUT_ANSWER.lock().unwrap() {
        return a;
    }
    if len > 100 {
        return E_SET_FULL;
    }
    STORE
        .lock()
        .unwrap()
        .insert(k, core::slice::from_raw_parts(value, len as usize).to_vec());
    OK
}
unsafe extern "C" fn t_remove(id: *const u8, il: u32, key: *const u8, kl: u32) -> i32 {
    let k = full(
        core::slice::from_raw_parts(id, il as usize),
        core::slice::from_raw_parts(key, kl as usize),
    );
    STORE.lock().unwrap().remove(&k);
    REMOVE_ANSWER.lock().unwrap().unwrap_or(OK)
}
unsafe extern "C" fn t_module_removed(_: *const u8, _: u32) {}

static TABLE: SettingsOverlay = SettingsOverlay {
    version: SETTINGS_OVERLAY_VERSION,
    get: t_get,
    put: t_put,
    remove: t_remove,
    module_removed: t_module_removed,
};
static OTHER_VERSION: SettingsOverlay = SettingsOverlay {
    version: 99,
    get: t_get,
    put: t_put,
    remove: t_remove,
    module_removed: t_module_removed,
};

/// The tests own their provider; the store and the answer are shared statics, so they take the runtime's test lock.
fn fresh() -> (std::sync::MutexGuard<'static, ()>, Provider) {
    let g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    STORE.lock().unwrap().clear();
    *PUT_ANSWER.lock().unwrap() = None;
    *REMOVE_ANSWER.lock().unwrap() = None;
    (g, Provider::new())
}

#[test]
fn a_table_of_another_version_or_a_second_one_is_refused_and_the_record_takes_it_away() {
    let (_g, mut p) = fresh();
    unsafe {
        p.set(1, &OTHER_VERSION);
        assert!(!p.loaded());
        p.set(0, &TABLE);
        assert!(!p.loaded(), "from outside a file");
        p.set(1, &TABLE);
        assert!(p.loaded());
        p.set(2, &TABLE);
        assert!(
            !p.withdraw(1),
            "the record of another file does not take it"
        );
        assert!(p.loaded());
        assert!(p.withdraw(0), "the provider's record takes it");
        assert!(!p.loaded());
    }
}

#[test]
fn a_file_clears_its_own_table_only() {
    let (_g, mut p) = fresh();
    unsafe {
        p.set(1, &TABLE);
        assert!(!p.set(2, core::ptr::null()));
        assert!(p.loaded());
        assert!(p.set(1, core::ptr::null()));
        assert!(!p.loaded());
    }
}

#[test]
fn without_a_provider_the_overlay_is_not_there() {
    let (_g, p) = fresh();
    unsafe {
        let mut out = [0u8; 4];
        assert_eq!(p.get(b"test/m", b"k", &mut out), None);
        assert_eq!(p.put(b"test/m", b"k", b"v"), OK);
        assert_eq!(p.remove(b"test/m", b"k"), OK);
        assert!(STORE.lock().unwrap().is_empty());
    }
}

#[test]
fn a_read_takes_the_layer_value_first_and_the_record_when_the_layer_has_none() {
    let (_g, mut p) = fresh();
    unsafe {
        p.set(1, &TABLE);
        let mut out = [0u8; 4];
        // the layer holds nothing: the record decides
        assert_eq!(p.get(b"test/m", b"k", &mut out), None);
        STORE
            .lock()
            .unwrap()
            .insert(full(b"test/m", b"k"), b"abc".to_vec());
        assert_eq!(p.get(b"test/m", b"k", &mut out), Some(3));
        assert_eq!(&out[..3], b"abc");
        // a value that does not fit is the layer's answer too, not a fall back to a stale record value
        assert_eq!(p.get(b"test/m", b"k", &mut out[..2]), Some(E_SET_VALUE));
        // another module's key is another owner's
        assert_eq!(p.get(b"test/other", b"k", &mut out), None);
    }
}

#[test]
fn a_write_goes_to_the_layer_and_a_remove_takes_the_key_from_it() {
    let (_g, mut p) = fresh();
    unsafe {
        p.set(1, &TABLE);
        assert_eq!(p.put(b"test/m", b"k", b"v"), OK);
        assert_eq!(
            STORE
                .lock()
                .unwrap()
                .get(&full(b"test/m", b"k"))
                .map(|v| v.as_slice()),
            Some(&b"v"[..])
        );
        assert_eq!(p.remove(b"test/m", b"k"), OK);
        assert!(STORE.lock().unwrap().is_empty());
    }
}

#[test]
fn only_the_nothing_to_layer_answer_is_ok_and_every_other_refusal_is_the_modules() {
    use dkrt_sdk::proto::E_STATE;
    let (_g, mut p) = fresh();
    unsafe {
        p.set(1, &TABLE);
        assert_eq!(p.put(b"test/m", b"k", &[0u8; 101]), E_SET_FULL);
        for e in [E_SET_FULL, E_SET_KEY, E_SET_VALUE, E_STATE] {
            *PUT_ANSWER.lock().unwrap() = Some(e);
            assert_eq!(p.put(b"test/m", b"k", b"v"), e);
            *REMOVE_ANSWER.lock().unwrap() = Some(e);
            assert_eq!(p.remove(b"test/m", b"k"), e);
        }
        // the provider has nothing to layer now: the record alone holds the change
        *PUT_ANSWER.lock().unwrap() = Some(E_SET_OFF);
        assert_eq!(p.put(b"test/m", b"k", b"v"), OK);
        *REMOVE_ANSWER.lock().unwrap() = Some(E_SET_OFF);
        assert_eq!(p.remove(b"test/m", b"k"), OK);
    }
}

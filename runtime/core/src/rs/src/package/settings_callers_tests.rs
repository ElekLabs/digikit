//! Where each caller of the settings saves, as it is: the record's bytes, the calls the settings overlay gets and when the record counts as changed. The module calls, the
//! workbench edits and the services' own keys must keep these results whatever owner sits between the caller and the record (docs/plans/extensible-architecture.md, PR 2b).
use crate::package::core_api::{CoreApi, REAL_CORE};
use crate::package::entry;
use crate::settings::{self, tests as fake};
use crate::store_tests::Fixture;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_refusal::Refusal;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_NOKEY, E_SET_OFF};
use dkrt_sdk::settings as set;
use std::vec::Vec;

/// The record a fresh area takes when the given entries are put in this order, sealed as `snapshot` seals it.
fn expected(entries: &[(&[u8], &[u8])], seq: u32) -> Vec<u8> {
    let mut a = std::vec![0u8; set::AREA];
    set::init(&mut a, 0);
    for (k, v) in entries {
        set::put(&mut a, k, v).unwrap();
    }
    set::seal(&mut a, seq);
    a[..set::used(&a)].to_vec()
}

/// The record's bytes now (`None` while nothing is held), and whether it waits for the write.
unsafe fn held() -> (Option<Vec<u8>>, bool, u32) {
    let dirty = settings::DKRT_SET.dirty != 0;
    match settings::snapshot() {
        Some((_, _, seq, bytes)) => (Some(bytes.to_vec()), dirty, seq),
        None => (None, dirty, 0),
    }
}

/// UI-loop passes that make the 2 s on the host, which has no block counter (`DELAY_PASSES` of `settings.rs`).
const DELAY: u32 = 240;

unsafe fn ticks(passes: u32) {
    for _ in 0..passes {
        settings::tick();
    }
}

/// The record changed in this pass: the write is due the delay after it.
unsafe fn changed_now() -> bool {
    settings::DKRT_SET.dirty != 0 && settings::DKRT_SET.changed_pass == settings::DKRT_SET.passes
}

/// Nothing waits for the write, and the clock has moved on: a later `changed_now` is a change made after this.
unsafe fn clean() {
    settings::DKRT_SET.dirty = 0;
    ticks(1);
}

const KEY: *const u8 = b"k\0".as_ptr();

const LFO: Owner = Owner::service(b"lfo");

#[test]
fn a_module_write_without_a_project_changes_the_record_and_marks_it_changed() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        fake::setup(false);
        assert_eq!(held().0, None);
        assert_eq!(entry::module_put(1, KEY, b"v1".as_ptr(), 2), 0);
        let (bytes, dirty, seq) = held();
        assert_eq!(bytes, Some(expected(&[(b"test/m/k", b"v1")], seq)));
        assert!(
            dirty && changed_now(),
            "a change marks the record for the write"
        );
        // the value the record holds changes nothing and does not touch the timing
        clean();
        assert_eq!(entry::module_put(1, KEY, b"v1".as_ptr(), 2), 0);
        assert!(!changed_now() && held().1 == false);
        assert_eq!(entry::module_put(1, KEY, b"v2".as_ptr(), 2), 0);
        let (bytes, dirty, seq) = held();
        assert_eq!(
            bytes,
            Some(expected(&[(b"test/m/k", b"v1"), (b"test/m/k", b"v2")], seq))
        );
        assert!(dirty);
        assert_eq!(fake::overlay_calls(), Vec::<std::string::String>::new());
        clean();
        assert_eq!(entry::module_remove(1, KEY), 0);
        let (bytes, dirty, seq) = held();
        assert_eq!(bytes, Some(expected(&[], seq)));
        assert!(dirty && changed_now());
        clean();
        assert_eq!(
            entry::module_remove(1, KEY),
            0,
            "a key that is not there is no change"
        );
        assert!(!held().1);
        fake::teardown();
    }
}

#[test]
fn a_module_write_with_a_project_layer_goes_to_the_layer_then_the_record() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        fake::setup(true);
        assert_eq!(entry::module_put(1, KEY, b"v1".as_ptr(), 2), 0);
        assert_eq!(fake::overlay_calls(), ["put test/m/k = v1"]);
        let (bytes, dirty, seq) = held();
        assert_eq!(
            bytes,
            Some(expected(&[(b"test/m/k", b"v1")], seq)),
            "the record keeps the last used value"
        );
        assert!(dirty && changed_now());
        clean();
        assert_eq!(entry::module_remove(1, KEY), 0);
        assert_eq!(
            fake::overlay_calls(),
            ["put test/m/k = v1", "remove test/m/k"]
        );
        let (bytes, dirty, seq) = held();
        assert_eq!(bytes, Some(expected(&[], seq)));
        assert!(dirty);
        fake::teardown();
    }
}

#[test]
fn a_layer_refusal_leaves_the_record_and_its_timing_and_off_counts_as_no_layer() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        fake::setup(true);
        assert_eq!(entry::module_put(1, KEY, b"old".as_ptr(), 3), 0);
        clean();
        let before = held().0;
        fake::answer_put(Some(E_SET_FULL));
        assert_eq!(entry::module_put(1, KEY, b"new".as_ptr(), 3), E_SET_FULL);
        assert_eq!((held().0, held().1), (before.clone(), false));
        fake::answer_put(Some(E_SET_OFF));
        assert_eq!(entry::module_put(1, KEY, b"new".as_ptr(), 3), 0);
        let (bytes, dirty, seq) = held();
        assert_eq!(
            bytes,
            Some(expected(
                &[(b"test/m/k", b"old"), (b"test/m/k", b"new")],
                seq
            ))
        );
        assert_ne!(bytes, before);
        assert!(dirty);
        fake::teardown();
    }
}

#[test]
fn with_the_settings_store_off_a_module_write_touches_neither_layer_nor_record() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        fake::setup(true);
        settings::DKRT_SET.off = 1;
        assert_eq!(entry::module_put(1, KEY, b"v".as_ptr(), 1), E_SET_OFF);
        assert_eq!(entry::module_remove(1, KEY), E_SET_OFF);
        assert_eq!(fake::overlay_calls(), Vec::<std::string::String>::new());
        assert!(!held().1);
        settings::DKRT_SET.off = 0;
        fake::teardown();
    }
}

#[test]
fn a_service_key_goes_to_the_record_alone_with_the_key_as_given() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        fake::setup(true);
        assert_eq!(
            REAL_CORE
                .settings_put(Scope::Device, &LFO, b"shapes", &[1, 2, 3])
                .result(),
            Ok(0)
        );
        let (bytes, dirty, seq) = held();
        assert_eq!(bytes, Some(expected(&[(b"lfo.shapes", &[1, 2, 3])], seq)));
        assert!(dirty && changed_now());
        let mut out = [0u8; 8];
        assert_eq!(
            REAL_CORE.settings_get(&LFO, b"shapes", &mut out).result(),
            Ok(3)
        );
        assert_eq!(&out[..3], &[1, 2, 3]);
        assert_eq!(
            REAL_CORE.settings_get(&LFO, b"nokey", &mut out).result(),
            Err(Refusal::Store(E_SET_NOKEY))
        );
        assert_eq!(
            fake::overlay_calls(),
            Vec::<std::string::String>::new(),
            "a service never reaches the project layer"
        );
        clean();
        assert_eq!(
            REAL_CORE
                .settings_put(Scope::Device, &LFO, b"shapes", &[1, 2, 3])
                .result(),
            Ok(0)
        );
        assert!(!held().1, "the value it holds changes nothing");
        fake::teardown();
    }
}

#[test]
fn a_module_read_takes_the_layer_first_then_the_record() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        use dkrt_sdk::proto::{E_SET_KEY, E_SET_VALUE};
        fake::setup(true);
        let handle = 1usize as *mut u8;
        let mut out = [0u8; 8];
        assert_eq!(
            entry::dk_settings_get(handle, KEY, out.as_mut_ptr(), 8),
            E_SET_NOKEY
        );
        assert_eq!(settings::put(b"test/m/k", b"rec"), 0);
        assert_eq!(entry::dk_settings_get(handle, KEY, out.as_mut_ptr(), 8), 3);
        assert_eq!(&out[..3], b"rec");
        fake::set_overlay_entry(b"test/m/k", b"proj");
        assert_eq!(entry::dk_settings_get(handle, KEY, out.as_mut_ptr(), 8), 4);
        assert_eq!(&out[..4], b"proj");
        assert_eq!(
            entry::dk_settings_get(handle, KEY, out.as_mut_ptr(), 2),
            E_SET_VALUE
        );
        assert_eq!(
            entry::dk_settings_get(2usize as *mut u8, KEY, out.as_mut_ptr(), 8),
            E_SET_KEY,
            "no module there"
        );
        assert_eq!(
            entry::dk_settings_get(handle, b"a/b\0".as_ptr(), out.as_mut_ptr(), 8),
            E_SET_KEY
        );
        assert_eq!(
            fake::overlay_calls(),
            [
                "get test/m/k",
                "get test/m/k",
                "get test/m/k",
                "get test/m/k"
            ],
            "a bad handle or key never reaches the layer"
        );
        fake::teardown();
    }
}

#[test]
fn a_change_is_written_two_seconds_after_the_last_one_and_not_before() {
    // the card of the write; holds the test lock
    let _card = Fixture::new();
    unsafe {
        *core::ptr::addr_of_mut!(settings::DKRT_SET) = settings::State::INITIAL;
        settings::load();
        fake::setup(false);
        let mut writes = settings::DKRT_SET.writes;
        let mut written_after_the_delay = |what: &str| {
            ticks(DELAY - 1);
            assert_eq!(settings::DKRT_SET.writes, writes, "{what}: before 2 s");
            ticks(1);
            writes += 1;
            assert_eq!(settings::DKRT_SET.writes, writes, "{what}: at 2 s");
        };
        assert_eq!(entry::module_put(1, KEY, b"v1".as_ptr(), 2), 0);
        ticks(DELAY / 2);
        assert_eq!(entry::module_put(1, KEY, b"v2".as_ptr(), 2), 0);
        written_after_the_delay("a module's second put starts the delay again");
        assert_eq!(entry::module_remove(1, KEY), 0);
        written_after_the_delay("a module's remove");
        assert_eq!(
            REAL_CORE
                .settings_put(Scope::Device, &LFO, b"shapes", &[1, 2, 3])
                .result(),
            Ok(0)
        );
        ticks(DELAY / 2);
        // the value the record holds does not start the delay again
        assert_eq!(
            REAL_CORE
                .settings_put(Scope::Device, &LFO, b"shapes", &[1, 2, 3])
                .result(),
            Ok(0)
        );
        ticks(DELAY - DELAY / 2 - 1);
        let before = settings::DKRT_SET.writes;
        ticks(1);
        assert_eq!(
            settings::DKRT_SET.writes,
            before + 1,
            "2 s after the service's change"
        );
        fake::teardown();
    }
}

use super::*;
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};

/// What the callback saw: the source that ran it and its arguments.
static SEEN: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" fn callback(arg: *mut u8, index: u32) {
    SEEN.store(
        u32::from(dlog::current_source()) << 16 | (arg.addr() as u32) << 8 | index,
        SeqCst,
    );
}

#[test]
fn a_loaded_module_runs_its_callback_as_the_source_and_the_source_comes_back() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::records::test_module(1).used = 1;
        SEEN.store(0, SeqCst);
        assert_eq!(REAL_CORE.current_source(), 0);
        assert_eq!(
            REAL_CORE.call_module(
                2,
                REAL_CORE.load_generation(2),
                DevAddr::of_code(callback as *const ()),
                7 as *mut u8,
                5
            ),
            dkrt_sdk::OK
        );
        assert_eq!(
            SEEN.load(SeqCst),
            2 << 16 | 7 << 8 | 5,
            "the module is the source inside its callback"
        );
        assert_eq!(
            REAL_CORE.current_source(),
            0,
            "and the earlier source is back after it"
        );
        crate::package::records::test_module(1).used = 0;
    }
}

#[test]
fn an_owner_that_is_not_loaded_is_refused_and_nothing_runs() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::records::test_module(1).used = 0;
        SEEN.store(0, SeqCst);
        assert_eq!(
            REAL_CORE.call_module(
                2,
                REAL_CORE.load_generation(2),
                DevAddr::of_code(callback as *const ()),
                core::ptr::null_mut(),
                1
            ),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(
            REAL_CORE.call_module(
                0,
                0,
                DevAddr::of_code(callback as *const ()),
                core::ptr::null_mut(),
                1
            ),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(SEEN.load(SeqCst), 0);
    }
}

#[test]
fn a_callback_of_an_earlier_file_in_a_reloaded_record_is_refused_and_nothing_runs() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::records::test_module(1).used = 1;
        let made_at = REAL_CORE.load_generation(2);
        // another file is placed in the record
        crate::package::records::bump_load_generation(1);
        SEEN.store(0, SeqCst);
        assert_eq!(
            REAL_CORE.call_module(
                2,
                made_at,
                DevAddr::of_code(callback as *const ()),
                core::ptr::null_mut(),
                1
            ),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(SEEN.load(SeqCst), 0);
        crate::package::records::test_module(1).used = 0;
    }
}

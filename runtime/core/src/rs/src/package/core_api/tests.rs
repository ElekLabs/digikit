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
            REAL_CORE.call_module(2, REAL_CORE.load_generation(2), callback, 7 as *mut u8, 5),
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
                callback,
                core::ptr::null_mut(),
                1
            ),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(
            REAL_CORE.call_module(0, 0, callback, core::ptr::null_mut(), 1),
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
            REAL_CORE.call_module(2, made_at, callback, core::ptr::null_mut(), 1),
            dkrt_sdk::E_NOT_FOUND
        );
        assert_eq!(SEEN.load(SeqCst), 0);
        crate::package::records::test_module(1).used = 0;
    }
}

/// The words and the source each page-form callback got, in call order.
static WORDS: std::sync::Mutex<Vec<(u8, [usize; 3])>> = std::sync::Mutex::new(Vec::new());

fn saw(words: [usize; 3]) {
    let source = dlog::current_source();
    WORDS.lock().unwrap().push((source, words));
}
unsafe extern "C" fn two(a: *const u8, b: *const u8) {
    saw([a.addr(), b.addr(), 0]);
}
unsafe extern "C" fn three(a: *const u8, b: *const u8, c: *const u8) {
    saw([a.addr(), b.addr(), c.addr()]);
}
/// A callback that makes another module's call.
unsafe extern "C" fn nesting(a: *const u8, b: *const u8) {
    let words = [a, b];
    let generation = REAL_CORE.load_generation(3);
    REAL_CORE.call_module_args(3, generation, two as *const (), &words);
    saw([a.addr(), b.addr(), 1]);
}

fn word(n: usize) -> *const u8 {
    core::ptr::without_provenance(n)
}

#[test]
fn a_callback_of_two_or_three_words_runs_as_its_module_and_calls_nest() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::records::test_module(1).used = 1;
        crate::package::records::test_module(2).used = 1;
        WORDS.lock().unwrap().clear();
        let made_at = REAL_CORE.load_generation(2);
        let run =
            |f: *const (), words: &[*const u8]| REAL_CORE.call_module_args(2, made_at, f, words);
        assert_eq!(
            run(three as *const (), &[word(1), word(2), word(3)]),
            dkrt_sdk::OK
        );
        assert_eq!(run(nesting as *const (), &[word(4), word(5)]), dkrt_sdk::OK);
        assert_eq!(REAL_CORE.current_source(), 0);
        assert_eq!(
            *WORDS.lock().unwrap(),
            [(2, [1, 2, 3]), (3, [4, 5, 0]), (2, [4, 5, 1])]
        );
        assert_eq!(run(two as *const (), &[word(1)]), dkrt_sdk::E_RANGE);
        // another file is placed in the record: nothing runs
        crate::package::records::bump_load_generation(1);
        WORDS.lock().unwrap().clear();
        assert_eq!(
            run(two as *const (), &[word(1), word(2)]),
            dkrt_sdk::E_NOT_FOUND
        );
        assert!(WORDS.lock().unwrap().is_empty());
        crate::package::records::test_module(1).used = 0;
        crate::package::records::test_module(2).used = 0;
    }
}

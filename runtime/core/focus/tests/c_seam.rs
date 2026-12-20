//! The `dk_focus_*` functions called from C as a module calls them, through the real header (tests/c/focus.c), over a host with a clock the test sets and a count of refusals.
use dkrt_focus::Host;
use std::sync::atomic::{AtomicU32, Ordering};

struct TestHost {
    now: AtomicU32,
    refused: AtomicU32,
}

static HOST: TestHost = TestHost {
    now: AtomicU32::new(0),
    refused: AtomicU32::new(0),
};

impl Host for TestHost {
    fn now(&self) -> u32 {
        self.now.load(Ordering::SeqCst)
    }
    fn device(&self) -> u32 {
        2
    }
    fn refused(&self, _what: &'static str, _value: u32) {
        self.refused.fetch_add(1, Ordering::SeqCst);
    }
}

dkrt_focus::c_api!(HOST, no_mangle);

#[no_mangle]
extern "C" fn test_set_now(blocks: u32) {
    HOST.now.store(blocks, Ordering::SeqCst);
}

#[no_mangle]
extern "C" fn test_refused() -> u32 {
    HOST.refused.load(Ordering::SeqCst)
}

extern "C" {
    fn focus_c_run() -> i32;
}

#[test]
fn the_header_drives_the_glue() {
    assert_eq!(
        unsafe { focus_c_run() },
        0,
        "the number of the C check that failed"
    );
}

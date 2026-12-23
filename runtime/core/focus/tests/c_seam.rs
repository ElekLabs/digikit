//! The `dk_focus_*` functions called from C as a module calls them, through the real header (tests/c/focus.c), over a host with a clock the test sets and a count of refusals.
use dkrt_focus::Host;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// The host's counters are one set: the tests that drive it from C run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

struct TestHost {
    now: AtomicU32,
    refused: AtomicU32,
    pushes: AtomicU32,
    last_count: AtomicU32,
    last_modal: AtomicU32,
}

static HOST: TestHost = TestHost {
    now: AtomicU32::new(0),
    refused: AtomicU32::new(0),
    pushes: AtomicU32::new(0),
    last_count: AtomicU32::new(0),
    last_modal: AtomicU32::new(0),
};

impl Host for TestHost {
    fn now(&self) -> u32 {
        self.now.load(Ordering::SeqCst)
    }
    fn device(&self) -> u32 {
        2
    }
    fn set_view_chords(&self, _view: *mut u8, _chords: *const u8, count: u32, modal: bool) -> i32 {
        self.pushes.fetch_add(1, Ordering::SeqCst);
        self.last_count.store(count, Ordering::SeqCst);
        self.last_modal.store(u32::from(modal), Ordering::SeqCst);
        0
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

#[no_mangle]
extern "C" fn test_chord_pushes() -> u32 {
    HOST.pushes.load(Ordering::SeqCst)
}

#[no_mangle]
extern "C" fn test_last_chord_count() -> u32 {
    HOST.last_count.load(Ordering::SeqCst)
}

#[no_mangle]
extern "C" fn test_last_chord_modal() -> u32 {
    HOST.last_modal.load(Ordering::SeqCst)
}

extern "C" {
    fn focus_c_run() -> i32;
    fn focus_c_list_run() -> i32;
    fn focus_c_panel_run() -> i32;
    fn chooser_view_c_run() -> i32;
    fn focus_chord_size() -> u32;
    fn focus_chord_sample(out: *mut u8);
}

#[test]
fn the_header_drives_the_glue() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    HOST.refused.store(0, Ordering::SeqCst);
    HOST.pushes.store(0, Ordering::SeqCst);
    assert_eq!(
        unsafe { focus_c_run() },
        0,
        "the number of the C check that failed"
    );
}

#[test]
fn the_header_drives_the_list() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    HOST.refused.store(0, Ordering::SeqCst);
    HOST.pushes.store(0, Ordering::SeqCst);
    assert_eq!(
        unsafe { focus_c_list_run() },
        0,
        "the number of the C check that failed"
    );
}

#[test]
fn the_header_drives_a_panel_and_a_scroll_page() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    HOST.refused.store(0, Ordering::SeqCst);
    HOST.pushes.store(0, Ordering::SeqCst);
    assert_eq!(
        unsafe { focus_c_panel_run() },
        0,
        "the number of the C check that failed"
    );
}

#[test]
fn the_chooser_view_keeps_the_size_rule_and_routes_the_keys() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    HOST.refused.store(0, Ordering::SeqCst);
    HOST.pushes.store(0, Ordering::SeqCst);
    assert_eq!(
        unsafe { chooser_view_c_run() },
        0,
        "the number of the C check that failed"
    );
}

/// The dkcontrols `Chord` is the C `dk_chord` of <dk/platform/ui.h>: the pool keeps a `CHORDS` list by pointer and reads it as `dk_chord`. A chord built from the roles has the bytes the header's struct has
/// for the same key, with a different value in each of the five fields.
#[test]
fn a_chord_has_the_layout_of_dk_chord() {
    use dkcontrols::{Chord, Control};
    use dkrt_sdk::input::{INPUT_FLAG_DOWN, INPUT_FLAG_TAP};
    let chord = Chord::group(
        Control::Trig(2),
        INPUT_FLAG_DOWN as u8,
        INPUT_FLAG_TAP as u8,
    );
    assert_eq!(core::mem::size_of::<Chord>() as u32, unsafe {
        focus_chord_size()
    });
    let mut c = vec![0u8; core::mem::size_of::<Chord>()];
    unsafe { focus_chord_sample(c.as_mut_ptr()) };
    let rust =
        unsafe { core::slice::from_raw_parts((&chord as *const Chord).cast::<u8>(), c.len()) };
    assert_eq!(rust, &c[..]);
}

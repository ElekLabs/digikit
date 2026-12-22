use super::*;
use crate::test_lock::LOCK;

static mut LOGGED: u32 = 0;
static mut LAST_KIND: u16 = 0;
static mut SPANS: u32 = 0;
static mut LAST_SPAN: (u32, u32, u32) = (0, 0, 0);

unsafe extern "C" fn fake_log(e: *const Ev) {
    LOGGED += 1;
    LAST_KIND = (*e).kind;
}
/// An event with the keep flag is in the small ring after the first UI frame, at any level and of any kind; one without it is not (an info-level event of an ordinary kind).
#[test]
fn the_small_ring_keeps_an_event_with_the_keep_flag() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    crate::boot::info().ui_reached = 1;
    assert!(keeps(logk::HEALTH, logk::F_KEEP));
    assert!(keeps(
        logk::MOD_LOG,
        logk::F_KEEP | (logk::L_DEBUG << logk::LEVEL_SHIFT)
    ));
    assert!(!keeps(logk::HEALTH, 0));
    crate::boot::info().ui_reached = 0;
}

unsafe extern "C" fn fake_span(s: *const Span) {
    SPANS += 1;
    LAST_SPAN = ((*s).owner, (*s).cycles, (*s).start_tick);
}

/// Holds the test lock; the channels a test set are cleared when it ends, so the next test of any file starts without an owner.
struct Fresh(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

impl Drop for Fresh {
    fn drop(&mut self) {
        unsafe { test_reset_sinks() }
    }
}

/// A clean channel table and counters; the guard serializes the tests that share the statics.
unsafe fn fresh() -> Fresh {
    let g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    test_reset_sinks();
    LOGGED = 0;
    SPANS = 0;
    Fresh(g)
}

unsafe fn set_as(idx: usize, channel: u32, f: usize) -> i32 {
    ModuleCall::run(idx, PHASE_INIT, || dk_sink_set(channel, f as *mut u8))
}

#[test]
fn set_refuse_a_second_owner_and_clear() {
    unsafe {
        let _g = fresh();
        assert_eq!(set_as(2, SINK_LOG, fake_log as *const () as usize), OK);
        assert_eq!(set_as(3, SINK_LOG, fake_span as *const () as usize), E_BUSY);
        assert_eq!(
            set_as(3, SINK_LOG, 0),
            E_BUSY,
            "another module cannot clear it either"
        );
        assert!(sink_on(SINK_LOG));
        // the other channel is free, and the owner may replace or clear its own
        assert_eq!(set_as(3, SINK_SPAN, fake_span as *const () as usize), OK);
        assert_eq!(set_as(2, SINK_LOG, fake_log as *const () as usize), OK);
        assert_eq!(set_as(2, SINK_LOG, 0), OK);
        assert!(!sink_on(SINK_LOG));
        assert_eq!(set_as(3, SINK_LOG, fake_log as *const () as usize), OK);
        assert_eq!(set_as(0, 9, fake_log as *const () as usize), E_RANGE);
        // no module code is running: no owner
        release_sinks(3);
        assert_eq!(
            dk_sink_set(SINK_LOG, fake_log as *const () as usize as *mut u8),
            E_CONTEXT
        );
    }
}

#[test]
fn freeing_a_range_drops_the_channels_that_point_into_it() {
    unsafe {
        let _g = fresh();
        let f = (fake_log as *const ()).addr();
        assert_eq!(set_as(2, SINK_LOG, f), OK);
        assert_eq!(set_as(3, SINK_SPAN, fake_span as *const () as usize), OK);
        // a range that holds only the log sink: the span sink stays
        sink_drop(f as u32, f as u32 + 1);
        assert!(!sink_on(SINK_LOG));
        assert!(sink_on(SINK_SPAN));
        // its owner can set it again: the owner slot was cleared too
        assert_eq!(set_as(3, SINK_LOG, f), OK);
    }
}

#[test]
fn log_events_reach_the_log_sink_and_the_ring_is_unchanged() {
    unsafe {
        let _g = fresh();
        let before = read_volatile(addr_of!(DKRT_LOG_COUNT));
        ev(logk::CRASH_TAIL, INFO, [0; 5]); // not kept by the ring (no error flag)
        assert_eq!(LOGGED, 0);
        assert_eq!(set_as(1, SINK_LOG, fake_log as *const () as usize), OK);
        ev(logk::SETTINGS_LOAD, INFO, [1, 2, 3, 4, 5]);
        ev(logk::CRASH_TAIL, INFO, [0; 5]);
        assert_eq!(LOGGED, 2);
        assert_eq!(LAST_KIND, logk::CRASH_TAIL);
        // the old sink still works beside the channel
        *addr_of_mut!(SINK) = (fake_log as *const ()).addr();
        ev(logk::SETTINGS_LOAD, INFO, [0; 5]);
        assert_eq!(LOGGED, 4);
        assert!(read_volatile(addr_of!(DKRT_LOG_COUNT)) >= before);
    }
}

#[test]
fn the_sink_is_cleared_after_fini_and_a_failed_init() {
    unsafe {
        let _g = fresh();
        assert_eq!(set_as(4, SINK_LOG, fake_log as *const () as usize), OK);
        assert_eq!(set_as(4, SINK_SPAN, fake_span as *const () as usize), OK);
        unsafe extern "C" fn fini(_: *const Ctx) {}
        call_fini(4, fini, core::ptr::null());
        assert!(!sink_on(SINK_LOG) && !sink_on(SINK_SPAN));
        ev(logk::SETTINGS_LOAD, INFO, [0; 5]);
        assert_eq!(LOGGED, 0);
        // another module may own it now
        assert_eq!(set_as(5, SINK_LOG, fake_log as *const () as usize), OK);
        unsafe extern "C" fn bad_init(_: *const Ctx) -> i32 {
            -1
        }
        call_init(5, bad_init, core::ptr::null());
        assert!(!sink_on(SINK_LOG));
    }
}

#[test]
fn span_without_a_sink_calls_nothing() {
    unsafe {
        let _g = fresh();
        span_emit(7, 100, 123);
        assert_eq!(SPANS, 0);
        assert_eq!(set_as(1, SINK_SPAN, fake_span as *const () as usize), OK);
        span_emit(7, 100, 123);
        assert_eq!((SPANS, LAST_SPAN), (1, (7, 100, 123)));
        assert_eq!(set_as(1, SINK_SPAN, 0), OK);
        span_emit(8, 5, 223);
        assert_eq!(SPANS, 1);
    }
}

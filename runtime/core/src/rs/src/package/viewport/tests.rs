use super::*;
use crate::dlog;
use crate::test_lock::LOCK;

static mut SEEN: [[u32; 5]; 8] = [[0; 5]; 8];
static mut SEEN_N: usize = 0;

unsafe extern "C" fn sink(e: *const dlog::Ev) {
    // only this kind: the replay of the small ring to a new sink brings the events of earlier tests
    if (*e).kind == dkrt_sdk::logk::VIEWPORT_REFUSED && SEEN_N < 8 {
        assert_ne!((*e).flags & dkrt_sdk::logk::F_ERROR, 0, "an error event");
        SEEN[SEEN_N] = (*e).a;
        SEEN_N += 1;
    }
}

#[test]
fn a_page_that_draws_with_a_bad_state_every_pass_logs_each_cause_once() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        dlog::test_reset_sinks();
        *addr_of_mut!(SAID) = ViewportFaults::new();
        dlog::dk_debug_log_sink_set(
            crate::test_lock::code_word(sink as *const ()) as *mut u8,
            core::ptr::null_mut(),
        );
        SEEN_N = 0;
        let zero = [0u32; 8];
        let input = [48_000u32, 95, 0, 48_000];
        let mut out = [0u32; 6];
        for _ in 0..5 {
            assert_eq!(
                dk_sample_viewport_sync(
                    zero.as_ptr() as *mut u8,
                    input.as_ptr() as *const u8,
                    out.as_mut_ptr() as *mut u8
                ),
                -2
            );
        }
        assert_eq!(SEEN_N, 1, "one event for five draws");
        assert_eq!(SEEN[0][..2], [2, SYNC], "the cause and the call");
        // another cause is news; the same cause from another call is not
        assert_eq!(dk_sample_viewport_init(core::ptr::null_mut()), -1);
        assert_eq!(SEEN_N, 2);
        assert_eq!(SEEN[1][..2], [1, INIT]);
        assert_eq!(dk_sample_viewport_zoom(zero.as_ptr() as *mut u8, 1), -2);
        assert_eq!(SEEN_N, 2);
        *addr_of_mut!(SAID) = ViewportFaults::new();
    }
}

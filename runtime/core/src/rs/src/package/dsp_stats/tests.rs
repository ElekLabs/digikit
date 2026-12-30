use super::*;
use crate::dlog;
use crate::test_lock::LOCK;
use dkrt_abi::link::Slot;
use dkrt_link::stats::{tag, PAGES};

unsafe fn reset() {
    LAST_CLEAR = 0;
    ARMED = false;
    crate::package::cleanup_tests::STATS_HOOK.store(0, core::sync::atomic::Ordering::SeqCst);
    dlog::test_reset_sinks();
    *crate::package::link::lk() =
        crate::package::link::Link::new(crate::package::link::DspTransport);
    *mirror() = Mirror::new();
}

unsafe fn in_module<R>(idx: usize, f: impl FnOnce() -> R) -> R {
    crate::module_call::ModuleCall::run(idx, dlog::PHASE_INIT, f)
}

unsafe extern "C" fn emit(_: *const dlog::Span) {}

#[test]
fn only_the_owner_of_the_span_channel_writes_the_control_words() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        assert_eq!(dk_dsp_stats_ctl(1, 3), E_CONTEXT, "no module code running");
        assert_eq!(
            in_module(0, || dk_dsp_stats_ctl(1, 3)),
            E_BUSY,
            "nobody owns the channel"
        );
        assert_eq!(
            in_module(1, || dlog::dk_span_sink_set(
                crate::test_lock::code_word(emit as *const ()) as *mut u8,
                1usize as *mut u8
            )),
            OK
        );
        assert_eq!(
            in_module(0, || dk_dsp_stats_ctl(1, 3)),
            E_BUSY,
            "another module owns it"
        );
        assert!(!crate::package::link::lk().dirty(Slot::new(3, 0)));
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(1, 3)), OK);
        assert!(
            crate::package::link::lk().dirty(Slot::new(3, 0))
                && crate::package::link::lk().dirty(Slot::new(3, 1))
                && crate::package::link::lk().dirty(Slot::new(3, 2))
        );
        reset();
    }
}

#[test]
fn the_mirror_reaches_the_reader_as_whole_sweeps() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        let mut out = [0u32; WINDOW_WORDS];
        assert_eq!(dk_dsp_stats_read(out.as_mut_ptr(), 100), 0);
        for p in 0..PAGES as u8 {
            assert_eq!(dkrt_dsp_stats_feed(tag(1, p), p as u32, 7), 1);
        }
        assert_eq!(
            dkrt_dsp_stats_feed(0xA5D1, 0, 0),
            0,
            "an acknowledgement is not a page"
        );
        assert_eq!(dk_dsp_stats_read(out.as_mut_ptr(), 4), 1);
        assert_eq!(&out[..4], &[0, 7, 1, 7]);
        assert_eq!(out[4], 0, "only `max` words are copied");
        let mut all = [0u32; 103];
        assert_eq!(dk_dsp_stats_read(all.as_mut_ptr(), 103), 1);
        assert_eq!(
            &all[100..],
            &[1, 0, 1],
            "sweeps, gaps and ignored records follow the window"
        );
        reset();
    }
}

#[test]
fn a_new_clear_generation_drops_the_published_sweep_and_the_counts() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        in_module(1, || {
            dlog::dk_span_sink_set(
                crate::test_lock::code_word(emit as *const ()) as *mut u8,
                1usize as *mut u8,
            )
        });
        assert_eq!(
            in_module(1, || dk_dsp_stats_ctl(1, 0)),
            OK,
            "the first start arms the mirror for generation 0"
        );
        for p in 0..PAGES as u8 {
            dkrt_dsp_stats_feed(tag(0, p), p as u32, 7);
        }
        let mut out = [0u32; 103];
        assert_eq!(dk_dsp_stats_read(out.as_mut_ptr(), 103), 1);
        assert_eq!(
            in_module(1, || dk_dsp_stats_ctl(1, 0)),
            OK,
            "the same generation keeps the sweep"
        );
        assert_eq!(dk_dsp_stats_read(out.as_mut_ptr(), 103), 1);
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(1, 1)), OK);
        assert_eq!(
            dk_dsp_stats_read(out.as_mut_ptr(), 103),
            0,
            "a new generation: no sweep until the DSP sends one"
        );
        assert_eq!(&out[100..], &[0, 0, 0]);
        reset();
    }
}

fn hook() -> usize {
    crate::package::cleanup_tests::STATS_HOOK.load(core::sync::atomic::Ordering::SeqCst)
}

#[test]
fn the_feed_is_hooked_only_while_the_counters_run_and_a_page_of_another_generation_is_ignored() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        in_module(1, || {
            dlog::dk_span_sink_set(
                crate::test_lock::code_word(emit as *const ()) as *mut u8,
                1usize as *mut u8,
            )
        });
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(1, 5)), OK);
        assert_ne!(hook(), 0, "on: dl_tick feeds the mirror");
        assert_eq!(dkrt_dsp_stats_feed(tag(5, 0), 1, 2), 1);
        assert_eq!(
            dkrt_dsp_stats_feed(tag(6, 1), 1, 2),
            0,
            "another generation: stock data that carries the magic"
        );
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(0, 5)), OK);
        assert_eq!(
            hook(),
            0,
            "off: the slot holds stock data and dl_tick does not look at it"
        );
        reset();
    }
}

#[test]
fn the_dsp_counters_stop_when_the_owner_of_the_span_channel_is_released() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        in_module(1, || {
            dlog::dk_span_sink_set(
                crate::test_lock::code_word(emit as *const ()) as *mut u8,
                1usize as *mut u8,
            )
        });
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(1, 0)), OK);
        assert_ne!(hook(), 0);
        dlog::release_sinks(1);
        assert_eq!(hook(), 0, "a module that is gone without a fini: no feed");
        assert_eq!(dlog::span_owner(), 0);
        reset();
    }
}

static mut SEEN: [(u16, u16, [u32; 5]); 8] = [(0, 0, [0; 5]); 8];
static mut SEEN_N: usize = 0;

unsafe extern "C" fn log_sink(e: *const dlog::Ev) {
    // only this kind: the replay of the small ring to a new sink brings the other events
    if (*e).kind == dkrt_sdk::logk::DSP_SWEEP && SEEN_N < 8 {
        SEEN[SEEN_N] = ((*e).kind, (*e).flags, (*e).a);
        SEEN_N += 1;
    }
}

#[test]
fn a_complete_sweep_logs_one_dsp_sweep_event_with_its_number_generation_and_blocks() {
    let _g = LOCK.lock_with_package().unwrap();
    unsafe {
        reset();
        in_module(1, || {
            dlog::dk_span_sink_set(
                crate::test_lock::code_word(emit as *const ()) as *mut u8,
                1usize as *mut u8,
            )
        });
        dlog::dk_debug_log_sink_set(
            crate::test_lock::code_word(log_sink as *const ()) as *mut u8,
            core::ptr::null_mut(),
        );
        SEEN_N = 0; // the replay of the small ring (kept before the first UI frame) brought events of earlier tests
        assert_eq!(in_module(1, || dk_dsp_stats_ctl(1, 4)), OK);
        let events = |kind| (0..SEEN_N).filter(|&i| SEEN[i].0 == kind).count();
        for p in 0..PAGES as u8 - 1 {
            dkrt_dsp_stats_feed(tag(4, p), 1234, 7);
        }
        assert_eq!(
            events(dkrt_sdk::logk::DSP_SWEEP),
            0,
            "no event before the sweep is complete"
        );
        dkrt_dsp_stats_feed(tag(4, PAGES as u8 - 1), 1, 7);
        assert_eq!(
            events(dkrt_sdk::logk::DSP_SWEEP),
            1,
            "one event when it completes"
        );
        let at = (0..SEEN_N)
            .find(|&i| SEEN[i].0 == dkrt_sdk::logk::DSP_SWEEP)
            .unwrap();
        let (_, flags, a) = SEEN[at];
        assert_eq!(
            &a[..3],
            &[1, 4, 1234],
            "sweep number, generation and the blocks of the header"
        );
        assert_eq!(
            flags >> dkrt_sdk::logk::SOURCE_SHIFT,
            2,
            "the source is the owner of the span channel (record 1 is source 2)"
        );
        // a repeated page or a page of the next sweep that is not complete adds none
        dkrt_dsp_stats_feed(tag(4, 0), 1, 7);
        assert_eq!(events(dkrt_sdk::logk::DSP_SWEEP), 1);
        dlog::dk_debug_log_sink_set(core::ptr::null_mut(), core::ptr::null_mut());
        reset();
    }
}

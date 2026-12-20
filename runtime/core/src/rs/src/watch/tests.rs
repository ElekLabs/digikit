//! Drive the same stopped-reply and reset-deadline path as the UI tick.
use super::*;
use crate::test_lock::LOCK;

fn reply(beat: u32) -> [u32; DIAG_WORDS] {
    let mut words = [0; DIAG_WORDS];
    words[0] = DIAG_MAGIC | (DIAG_WORDS as u32) << 16;
    words[DIAG_HEARTBEAT] = beat;
    words
}

// The flag and boot state are shared with diagnostics even for a local Watch.
fn with_watch(beat: u32, run: impl FnOnce(&mut Watch)) {
    let _guard = LOCK.lock().unwrap();
    let old_safe = crate::boot::info().safe;
    let old_ui = crate::boot::info().ui_reached;
    let old_stopped = unsafe { DKRT_DSP_STOPPED };
    crate::boot::info().safe = 0;
    crate::boot::info().ui_reached = 1;
    unsafe { DKRT_DSP_STOPPED = 0 };
    let mut w = Watch {
        hb: beat,
        hb_valid: true,
        seen_alive: true,
        ..INITIAL
    };
    run(&mut w);
    unsafe { DKRT_DSP_STOPPED = old_stopped };
    crate::boot::info().safe = old_safe;
    crate::boot::info().ui_reached = old_ui;
}

fn detect(w: &mut Watch) -> u32 {
    let threshold = if w.seen_alive {
        STALL_BLOCKS
    } else {
        NEVER_BLOCKS
    };
    let now = w.changed_at.wrapping_add(threshold);
    let buf = reply(w.hb);
    unsafe {
        stall_check(w, now.wrapping_sub(1), &buf);
        assert!(!dsp_stopped());
        stall_check(w, now, &buf);
    }
    assert!(dsp_stopped());
    now
}

#[test]
fn progress_between_polls_cancels_the_reset_and_a_later_stall_still_resets() {
    with_watch(8933, |w| {
        let now = detect(w);
        for offset in 1..=17 {
            assert!(!unsafe { stopped_pass(w, now + offset, &reply(8933 + offset), DIAG_WORDS) });
            assert_eq!(dsp_stopped(), offset <= 16);
        }
        assert_eq!(w.changed_at, now + 17);
        assert_eq!((w.sampling, w.hang_wait), (0, 0));
        let second = detect(w);
        for pass in 1..=HANG_WAIT_PASSES {
            let due = unsafe { stopped_pass(w, second + pass, &reply(8950), DIAG_WORDS) };
            assert_eq!(due, pass == HANG_WAIT_PASSES);
        }
    });
}

#[test]
fn recovery_on_the_last_pass_survives_heartbeat_wrap() {
    with_watch(u32::MAX - 8, |w| {
        let now = detect(w);
        for pass in 1..=HANG_WAIT_PASSES {
            let beat = if pass <= HANG_WAIT_PASSES - 3 {
                u32::MAX - 8
            } else {
                pass * 4
            };
            assert!(!unsafe { stopped_pass(w, now + pass, &reply(beat), DIAG_WORDS) });
            assert_eq!(dsp_stopped(), pass != HANG_WAIT_PASSES);
        }
        assert_eq!(w.hang_wait, 0);
    });
}

#[test]
fn stale_pairs_spikes_and_invalid_replies_do_not_delay_a_reset() {
    for pair in [[999, 1000], [1000, 1001], [1600, 1601], [1800, 1800]] {
        with_watch(1000, |w| {
            let now = detect(w);
            for pass in 1..=HANG_WAIT_PASSES {
                let (buf, n) = match pass % 5 {
                    0 => (reply(3000 + pass), 0),
                    1 => (reply(3000 + pass), 1),
                    2 => ([pass; DIAG_WORDS], DIAG_WORDS),
                    _ => (reply(pair[(pass % 2) as usize]), DIAG_WORDS),
                };
                let due = unsafe { stopped_pass(w, now + pass, &buf, n) };
                assert_eq!(due, pass == HANG_WAIT_PASSES);
                assert!(dsp_stopped());
            }
        });
    }
}

#[test]
fn safe_boot_never_arms_a_reset_and_can_report_a_resumed_dsp() {
    with_watch(500, |w| {
        w.seen_alive = false;
        crate::boot::info().safe = 1;
        let now = detect(w);
        assert_eq!(w.hang_wait, 0);
        for pass in 1..=HANG_WAIT_PASSES {
            assert!(!unsafe { stopped_pass(w, now + pass, &reply(500), DIAG_WORDS) });
        }
        for beat in [2000, 2050, 2100] {
            assert!(!unsafe { stopped_pass(w, now + beat, &reply(beat), DIAG_WORDS) });
        }
        assert!(!dsp_stopped());
        assert!(w.seen_alive);
    });
}

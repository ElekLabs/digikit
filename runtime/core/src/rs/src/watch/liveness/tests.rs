use super::*;

fn beat(v: u32) -> Option<Beat> {
    Some(Beat::new(v))
}

/// A DSP that runs: one beat a block, read every 1500 blocks from block 0 to `until` (inclusive); the watch is at `until`.
fn running_until(until: u32) -> Liveness {
    let mut l = Liveness::new();
    l.begin(0);
    let mut t = 0;
    while t <= until {
        assert_eq!(l.observe(beat(t + 100), t), Verdict::Quiet);
        t += 1500;
    }
    l
}

/// The DSP froze after the reading at 6000 (beat 6100): read until the stop is called, which is the first reading 4500 blocks on.
fn stopped() -> Liveness {
    let mut l = running_until(6000);
    assert_eq!(l.observe(beat(6100), 7500), Verdict::Quiet);
    assert_eq!(l.observe(beat(6100), 9000), Verdict::Quiet);
    assert_eq!(
        l.observe(beat(6100), 10500),
        Verdict::Stopped(Some(Beat::new(6100)))
    );
    l
}

#[test]
fn a_running_dsp_stays_quiet() {
    let mut l = running_until(30000);
    assert_eq!(l.observe(beat(31600), 31500), Verdict::Quiet);
}

#[test]
fn a_stop_is_called_after_the_stall_time_and_once() {
    let mut l = stopped();
    // already stopped: the same frozen reading says nothing more until the grace has passed
    assert_eq!(l.observe(beat(6100), 10501), Verdict::Quiet);
}

#[test]
fn a_dsp_that_resumes_inside_the_grace_is_never_called_hung() {
    let mut l = stopped();
    // a reading 1000 blocks after the stop that has moved on: running again, and no hang follows however long the clock runs
    assert_eq!(
        l.observe(beat(7500), 11500),
        Verdict::Resumed(Beat::new(7500))
    );
    assert_eq!(l.observe(beat(9000), 13000), Verdict::Quiet);
    assert_eq!(l.observe(beat(10500), 14500), Verdict::Quiet);
}

#[test]
fn a_dsp_that_stays_stopped_is_hung_once_at_the_grace_deadline() {
    let mut l = stopped();
    assert_eq!(
        l.observe(beat(6100), 11999),
        Verdict::Quiet,
        "one block short of the deadline"
    );
    assert_eq!(l.observe(beat(6100), 12000), Verdict::Hang);
    assert_eq!(
        l.observe(beat(6100), 13500),
        Verdict::Quiet,
        "reported once"
    );
}

#[test]
fn a_sampling_pass_that_sees_the_dsp_run_ends_the_stop_with_the_same_rule_as_the_poll() {
    let mut l = stopped();
    // 40 blocks later, between two polls: moved well past the reference
    assert_eq!(
        l.observe(beat(6100 + 40), 10540),
        Verdict::Resumed(Beat::new(6140))
    );
}

#[test]
fn the_other_record_of_a_stopped_dsp_is_not_running_again() {
    let mut l = stopped();
    // the records sit one block apart: the larger becomes the reference, the smaller is behind it
    assert_eq!(l.observe(beat(6101), 10600), Verdict::Quiet);
    assert_eq!(l.observe(beat(6100), 10700), Verdict::Quiet);
    assert_eq!(l.observe(beat(6101), 10800), Verdict::Quiet);
    // a real advance past the larger one is
    assert_eq!(
        l.observe(beat(6101 + 17), 10900),
        Verdict::Resumed(Beat::new(6118))
    );
}

#[test]
fn a_garbled_spike_is_never_the_reference_and_the_real_recovery_still_counts() {
    let mut l = stopped();
    assert_eq!(
        l.observe(beat(0x7000_0000), 11000),
        Verdict::Quiet,
        "further than the clock allows"
    );
    assert_eq!(
        l.observe(beat(6100 + 1400), 11500),
        Verdict::Resumed(Beat::new(7500))
    );
}

#[test]
fn a_garbled_spike_while_running_does_not_ratchet_the_reference() {
    let mut l = running_until(3000);
    assert_eq!(l.observe(beat(0x4000_0000), 3500), Verdict::Quiet);
    // the real beat goes on: still forward of the true reference, so the DSP is not judged stalled
    assert_eq!(l.observe(beat(3100 + 3000), 6000), Verdict::Quiet);
    assert_eq!(l.observe(beat(3100 + 4500), 7500), Verdict::Quiet);
}

#[test]
fn a_dsp_that_starts_again_from_zero_is_not_running_again() {
    let mut l = stopped();
    assert_eq!(l.observe(beat(0), 11000), Verdict::Quiet);
    assert_eq!(l.observe(beat(1500), 12500), Verdict::Hang);
}

#[test]
fn the_beat_counter_may_wrap_while_the_dsp_runs() {
    let mut l = Liveness::new();
    l.begin(0);
    assert_eq!(l.observe(beat(u32::MAX - 700), 0), Verdict::Quiet);
    assert_eq!(l.observe(beat(800), 1500), Verdict::Quiet);
    assert_eq!(l.observe(beat(2300), 3000), Verdict::Quiet);
    assert_eq!(
        l.observe(beat(2300), 7500),
        Verdict::Stopped(Some(Beat::new(2300)))
    );
}

#[test]
fn a_dsp_that_sends_no_reply_before_it_ever_ran_is_not_called_stopped() {
    let mut l = Liveness::new();
    l.begin(100);
    assert_eq!(l.observe(None, 30100), Verdict::Quiet);
    assert_eq!(l.observe(None, 60000), Verdict::Quiet);
}

#[test]
fn a_stop_with_no_reading_at_all_afterwards_is_hung_once_at_the_deadline() {
    let mut l = stopped();
    // the DSP sends nothing: the clock alone brings the deadline
    assert_eq!(l.elapse(11999), Verdict::Quiet);
    assert_eq!(l.elapse(12000), Verdict::Hang);
    assert_eq!(l.elapse(13500), Verdict::Quiet);
    assert_eq!(l.observe(None, 15000), Verdict::Quiet);
}

#[test]
fn a_reply_with_no_beat_is_ignored_as_no_stall_and_the_missing_reply_counts_only_when_running() {
    let mut l = running_until(3000);
    // wrong header: only the clock moves, however long
    assert_eq!(l.elapse(6000), Verdict::Quiet);
    assert_eq!(l.elapse(9000), Verdict::Quiet);
    // no reply at all counts as a beat that did not move
    assert_eq!(
        l.observe(None, 7500),
        Verdict::Stopped(Some(Beat::new(3100)))
    );
}

#[test]
fn a_dsp_with_one_beat_and_no_second_waits_twenty_seconds_too() {
    let mut l = Liveness::new();
    l.begin(0);
    assert_eq!(l.observe(beat(50), 1500), Verdict::Quiet);
    assert_eq!(l.observe(beat(50), 1500 + 29999), Verdict::Quiet);
    assert_eq!(
        l.observe(beat(50), 1500 + 30000),
        Verdict::Stopped(Some(Beat::new(50)))
    );
}

#[test]
fn a_reading_with_no_beat_counts_as_no_progress() {
    let mut l = running_until(3000);
    assert_eq!(l.observe(None, 6000), Verdict::Quiet);
    assert_eq!(
        l.observe(None, 7500),
        Verdict::Stopped(Some(Beat::new(3100)))
    );
}

#[test]
fn a_hang_that_is_not_acted_on_leaves_the_stop_and_a_later_recovery_ends_it() {
    let mut l = stopped();
    assert_eq!(l.observe(beat(6100), 12000), Verdict::Hang);
    // the reset was withheld by the caller: the stop stays, with no second hang
    assert_eq!(l.observe(beat(6100), 15000), Verdict::Quiet);
    assert_eq!(
        l.observe(beat(6100 + 4500), 15000 + 4500),
        Verdict::Resumed(Beat::new(10600))
    );
}

#[test]
fn a_healthy_beat_after_a_long_gap_with_no_readings_is_progress_not_garbled() {
    let mut l = running_until(6000);
    // nothing read for 30000 blocks (a long pass, a busy card), then a DSP that kept running: its beat is 30000 on
    assert_eq!(l.observe(beat(6100 + 30000), 36000), Verdict::Quiet);
    assert_eq!(
        l.last(),
        Some(Beat::new(36100)),
        "it counted: it is the reference"
    );
    // and a stop after it is judged from that reading
    assert_eq!(l.observe(beat(36100), 37500), Verdict::Quiet);
    assert_eq!(l.observe(beat(36100), 39000), Verdict::Quiet);
    assert_eq!(
        l.observe(beat(36100), 40500),
        Verdict::Stopped(Some(Beat::new(36100)))
    );
}

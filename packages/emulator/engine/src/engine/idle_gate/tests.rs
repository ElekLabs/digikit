use super::*;

fn quiet(seconds: f64) -> Window {
    Window {
        booted: true,
        seconds,
        peak: 0.0,
        transport_active: false,
        input_pending: false,
        input_held: false,
        cf_instructions: 0,
        cf_idle_instructions: 0,
    }
}

/// A chunk of `seconds` whose ColdFire ran `idle_percent` of its instructions in the idle loop.
fn running(seconds: f64, idle_percent: u64) -> Window {
    Window {
        cf_instructions: 100,
        cf_idle_instructions: idle_percent,
        ..quiet(seconds)
    }
}

fn on() -> IdleGate {
    let mut gate = IdleGate::default();
    gate.configure(true, Some(2.0));
    gate
}

#[test]
fn off_by_default_and_never_sleeps() {
    let mut gate = IdleGate::default();
    assert_eq!(gate.observe(quiet(100.0)), None);
    assert!(!gate.asleep());
}

#[test]
fn sleeps_after_the_hold_of_quiet() {
    let mut gate = on();
    assert_eq!(gate.observe(quiet(1.9)), None);
    assert_eq!(gate.observe(quiet(0.1)), Some(Change::Slept));
    assert!(gate.asleep());
}

#[test]
fn each_signal_alone_keeps_it_awake_and_restarts_the_hold() {
    let loud = Window {
        peak: 2.0e-6,
        ..quiet(1.0)
    };
    let playing = Window {
        transport_active: true,
        ..quiet(1.0)
    };
    let waiting = Window {
        input_pending: true,
        ..quiet(1.0)
    };
    let held = Window {
        input_held: true,
        ..quiet(1.0)
    };
    for activity in [loud, playing, waiting, held] {
        let mut gate = on();
        assert_eq!(gate.observe(quiet(1.5)), None);
        assert_eq!(gate.observe(activity), None);
        assert_eq!(gate.observe(quiet(1.5)), None, "the hold started over");
        assert_eq!(gate.observe(quiet(0.5)), Some(Change::Slept));
    }
}

#[test]
fn a_booting_guest_is_not_idle() {
    let mut gate = on();
    let booting = Window {
        booted: false,
        ..quiet(10.0)
    };
    assert_eq!(gate.observe(booting), None);
}

#[test]
fn the_silence_threshold_is_inclusive() {
    let mut gate = on();
    let at = Window {
        peak: SILENCE_PEAK,
        ..quiet(2.0)
    };
    assert_eq!(gate.observe(at), Some(Change::Slept));
}

#[test]
fn a_chunk_without_audio_adds_no_quiet_time() {
    let mut gate = on();
    for _ in 0..1000 {
        assert_eq!(gate.observe(quiet(0.0)), None);
    }
}

#[test]
fn restart_wakes_once_and_holds_again() {
    let mut gate = on();
    gate.observe(quiet(2.0));
    assert_eq!(gate.restart(), Some(Change::Woke));
    assert_eq!(gate.restart(), None, "idempotent");
    assert_eq!(gate.observe(quiet(1.9)), None);
    assert_eq!(gate.observe(quiet(0.1)), Some(Change::Slept));
}

#[test]
fn switching_off_wakes_a_sleeping_guest() {
    let mut gate = on();
    gate.observe(quiet(2.0));
    assert_eq!(gate.configure(false, None), Some(Change::Woke));
    assert_eq!(gate.observe(quiet(10.0)), None);
}

// Chunks of 0.125 s (exact in binary): the default hold of the test gate, 2 s, is 16 of them.

#[test]
fn a_firmware_at_rest_sleeps_and_a_busy_one_does_not() {
    let mut gate = on();
    for _ in 0..15 {
        assert_eq!(gate.observe(running(0.125, 45)), None);
    }
    assert_eq!(gate.observe(running(0.125, 45)), Some(Change::Slept));

    // a silent load or save: the ColdFire runs its own code, with no idle loop, for longer than the hold
    let mut gate = on();
    for _ in 0..100 {
        assert_eq!(gate.observe(running(0.125, 0)), None);
    }
    assert!(!gate.asleep());
}

#[test]
fn work_at_the_end_of_a_quiet_stretch_starts_the_hold_over() {
    let mut gate = on();
    for _ in 0..12 {
        assert_eq!(gate.observe(running(0.125, 45)), None);
    }
    assert_eq!(gate.observe(running(0.125, 10)), None);
    for _ in 0..15 {
        assert_eq!(
            gate.observe(running(0.125, 45)),
            None,
            "the hold started over"
        );
    }
    assert_eq!(gate.observe(running(0.125, 45)), Some(Change::Slept));
}

#[test]
fn the_idle_share_is_judged_over_a_window() {
    // chunks of 1/16 s that alternate all work and mostly idle: a window of two has the share at rest
    let mut gate = on();
    for i in 0..31 {
        let share = if i % 2 == 0 { 0 } else { 90 };
        assert_eq!(gate.observe(running(0.0625, share)), None);
    }
    assert_eq!(gate.observe(running(0.0625, 90)), Some(Change::Slept));
}

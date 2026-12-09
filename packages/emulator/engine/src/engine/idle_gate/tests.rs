use super::*;

fn quiet(seconds: f64) -> Window {
    Window {
        booted: true,
        seconds,
        peak: 0.0,
        transport_active: false,
        input_pending: false,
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
    for activity in [loud, playing, waiting] {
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

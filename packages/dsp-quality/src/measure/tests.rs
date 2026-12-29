use std::f64::consts::TAU;

use super::*;

const RATE: f64 = 48_000.0;
const REST: usize = 24_000;
const MOVE: usize = 96_000;
const LEN: usize = 2 * REST + MOVE;

/// Rest at both ends, motion in the middle, as a take has them.
fn faults(x: &[f32]) -> Option<MotionFaults> {
    let rest = [4800..REST, REST + MOVE + 4800..LEN];
    let motion = REST..REST + MOVE;
    motion_faults(x, &residual(x), &rest, std::slice::from_ref(&motion))
}

/// 0 before the motion, 1 after it, a straight line between.
fn ramp(n: usize) -> f64 {
    ((n as f64 - REST as f64) / MOVE as f64).clamp(0.0, 1.0)
}

/// A sine of `hz(n)` with amplitude `gain(n)`.
fn sine(hz: impl Fn(usize) -> f64, gain: impl Fn(usize) -> f64) -> Vec<f32> {
    let mut phase = 0.0;
    (0..LEN)
        .map(|n| {
            phase += TAU * hz(n) / RATE;
            (gain(n) * phase.sin()) as f32
        })
        .collect()
}

fn smooth_gain() -> Vec<f32> {
    sine(|_| 440.0, |n| 0.5 - 0.3 * ramp(n))
}

fn noise() -> impl FnMut() -> f64 {
    let mut state = 0x1234_5678_u32;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / f64::from(u32::MAX) - 0.5
    }
}

#[test]
fn a_gain_stair_stepped_at_block_boundaries_is_zipper_noise_and_clicks() {
    // 128 knob steps of 0.02 dB and more, each taken at the start of a 32-sample block
    let x = sine(
        |_| 440.0,
        |n| 0.5 - 0.3 * (ramp(n / 32 * 32) * 127.0).floor() / 127.0,
    );
    let f = faults(&x).unwrap();
    assert!(f.zipper.excess_db() > 20.0, "{f:?}");
    assert!(f.click.excess_db() > 40.0, "{f:?}");
}

#[test]
fn one_click_is_a_click_and_no_zipper_noise() {
    let mut x = smooth_gain();
    x[REST + MOVE / 3] += 0.05;
    let f = faults(&x).unwrap();
    assert!(
        f.click.moving_db > -25.0 && f.click.excess_db() > 30.0,
        "{f:?}"
    );
    assert!(f.zipper.excess_db() < 6.0, "{f:?}");
}

#[test]
fn smooth_sweeps_of_level_pitch_and_filter_are_no_fault() {
    let pitch = sine(|n| 200.0 * 2f64.powf(3.0 * ramp(n)), |_| 0.4);
    // a one-pole low-pass whose cutoff opens over a sawtooth
    let mut state = 0.0;
    let filter: Vec<f32> = (0..LEN)
        .map(|n| {
            let saw = 2.0 * (n as f64 * 110.0 / RATE).fract() - 1.0;
            let coefficient = 0.02 + 0.5 * ramp(n);
            state += coefficient * (0.3 * saw - state);
            state as f32
        })
        .collect();
    for (name, x) in [
        ("gain", smooth_gain()),
        ("pitch", pitch),
        ("filter", filter),
    ] {
        let f = faults(&x).unwrap();
        assert!(
            f.click.moving_db < -40.0 || f.click.excess_db() < 6.0,
            "{name}: {f:?}"
        );
        assert!(
            f.zipper.moving_db < -60.0 || f.zipper.excess_db() < 6.0,
            "{name}: {f:?}"
        );
    }
}

#[test]
fn a_smooth_gain_sweep_on_noise_is_no_fault() {
    let mut next = noise();
    let mut low = 0.0;
    let x: Vec<f32> = (0..LEN)
        .map(|n| {
            low += 0.2 * (next() - low);
            ((0.5 - 0.3 * ramp(n)) * low) as f32
        })
        .collect();
    let f = faults(&x).unwrap();
    assert!(f.click.excess_db() < 3.0, "{f:?}");
    assert!(f.zipper.excess_db() < 3.0, "{f:?}");
}

#[test]
fn silence_gives_no_measure() {
    assert!(faults(&vec![0.0; LEN]).is_none());
}

#[test]
fn onsets_are_cut_out_of_the_stretches() {
    let parts = without(&[0..100, 200..300], &[50..60, 90..210]);
    assert_eq!(parts, [0..50, 60..90, 210..300]);
}

#[test]
fn rest_reports_clipping_dc_and_a_tail_that_stays() {
    let sounding = vec![1.0; 4800];
    let after = vec![0.1; 48_000];
    let rest = at_rest(&sounding, &after);
    assert_eq!(rest.clipped, 4800);
    assert!(rest.dc_db > -1e-9);
    assert!((rest.tail_dbfs + 20.0).abs() < 0.1);
}

#[test]
fn a_still_render_shows_when_and_how_much_the_knob_changes() {
    let still = vec![0.5; 100];
    let mut moving = still.clone();
    moving[60..].fill(0.25);
    let motion = 50..100;
    let d = difference(&moving, &still, std::slice::from_ref(&motion));
    assert_eq!(d.first_change, Some(60));
    assert!(d.change_db > -12.0 && d.change_db < 0.0);
}

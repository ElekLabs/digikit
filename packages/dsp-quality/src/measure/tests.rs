use std::f64::consts::TAU;

use super::*;

const RATE: f64 = 48_000.0;
const REST: usize = 24_000;
const MOVE: usize = 96_000;
const LEN: usize = 2 * REST + MOVE;

/// Rest at both ends, motion in the middle, as a take has them.
fn faults(x: &[f32]) -> Option<MotionFaults> {
    let rests = [4800..REST, REST + MOVE + 4800..LEN];
    let motion = REST..REST + MOVE;
    let positions: Vec<f64> = (0..LEN / BLOCK).map(|k| ramp(k * BLOCK)).collect();
    let take = Moving {
        positions: &positions,
        rests: &rests,
        motion: std::slice::from_ref(&motion),
    };
    motion_faults(x, &residual(x), &take)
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
fn a_still_render_shows_when_and_how_much_the_knob_changes() {
    let still = vec![0.5; 100];
    let mut moving = still.clone();
    moving[60..].fill(0.25);
    let motion = 50..100;
    let d = difference(&moving, &still, std::slice::from_ref(&motion));
    assert_eq!(d.first_change, Some(60));
    assert!(d.change_db > -12.0 && d.change_db < 0.0);
}

fn clean(f: MotionFaults) -> bool {
    !(f.click.added() && f.click.moving_db > -60.0)
        && !(f.zipper.added() && f.zipper.moving_db > -60.0)
        && f.dip_db.is_none_or(|db| db > -6.0)
}

#[test]
fn a_clean_low_sine_is_no_fault() {
    let f = faults(&sine(|_| 41.2, |_| 0.4)).unwrap();
    assert!(clean(f), "{f:?}");
}

#[test]
fn a_clean_chord_is_no_fault() {
    let x: Vec<f32> = (0..LEN)
        .map(|n| {
            let tone = |hz: f64| (TAU * hz * n as f64 / RATE).sin();
            (0.1 * (tone(220.0) + tone(261.63) + tone(329.63))) as f32
        })
        .collect();
    let f = faults(&x).unwrap();
    assert!(clean(f), "{f:?}");
}

#[test]
fn one_small_step_at_a_block_boundary_is_a_click() {
    // 0.1 dB
    let at = (REST + MOVE / 2) / BLOCK * BLOCK + 7 * BLOCK;
    let x = sine(|_| 440.0, |n| if n < at { 0.4 } else { 0.4047 });
    let f = faults(&x).unwrap();
    assert!(f.click.added() && f.click.moving_db > -50.0, "{f:?}");
    assert!(!f.zipper.added(), "{f:?}");
}

#[test]
fn a_dropout_that_fades_out_and_in_is_a_dip_and_no_other_fault() {
    let gap = REST + MOVE / 2;
    let x = sine(
        |_| 440.0,
        |n| 0.4 * ((n as f64 - gap as f64).abs() / 4800.0 - 0.5).clamp(0.0, 1.0),
    );
    let f = faults(&x).unwrap();
    assert!(f.dip_db.is_some_and(|db| db < -40.0), "{f:?}");
}

#[test]
fn noise_in_a_third_of_a_sweep_is_zipper_noise() {
    let mut next = noise();
    let mut x = smooth_gain();
    for v in &mut x[REST + MOVE / 3..REST + 2 * MOVE / 3] {
        *v += (0.01 * next()) as f32;
    }
    let f = faults(&x).unwrap();
    assert!(f.zipper.excess_db() > 30.0, "{f:?}");
}

#[test]
fn a_full_scale_sine_on_one_channel_is_minus_3_lufs() {
    let tone: Vec<f32> = (0..48_000)
        .map(|n| (TAU * 997.0 * f64::from(n) / RATE).sin() as f32)
        .collect();
    let lufs = loudness(&[tone, vec![0.0; 48_000]]).unwrap();
    assert!((lufs + 3.01).abs() < 0.05, "{lufs}");
}

#[test]
fn the_true_peak_lies_between_the_samples() {
    // a quarter of the sample rate, sampled 45 degrees off its crests
    let x: Vec<f32> = (0..4800)
        .map(|n| (TAU * (f64::from(n) / 4.0 + 0.125)).sin() as f32)
        .collect();
    assert!((peak(&x) - 0.707).abs() < 0.001);
    assert!((true_peak(&x[..]) - 1.0).abs() < 0.02, "{}", true_peak(&x));
}

#[test]
fn a_spectrum_splits_harmonics_from_the_rest() {
    let tone = |parts: &[(f64, f64)]| -> Vec<f32> {
        (0..32_768)
            .map(|n| {
                parts
                    .iter()
                    .map(|(hz, a)| a * (TAU * hz * f64::from(n) / RATE).sin())
                    .sum::<f64>() as f32
            })
            .collect()
    };
    let pure = Spectrum::of(&tone(&[(997.0, 0.5)])).unwrap();
    assert!((pure.strongest() - 997.0).abs() < 0.5);
    assert!(pure.thd_n_db() < -80.0, "{}", pure.thd_n_db());
    let third = Spectrum::of(&tone(&[(997.0, 0.5), (2991.0, 0.005)])).unwrap();
    assert!((third.thd_n_db() + 40.0).abs() < 0.5);
    assert!(third.inharmonic_db(997.0) < -80.0);
    let alias = Spectrum::of(&tone(&[(997.0, 0.5), (1500.0, 0.005)])).unwrap();
    assert!((alias.inharmonic_db(997.0) + 40.0).abs() < 0.5);
}

#[test]
fn a_tail_ends_where_it_stays_under_the_floor() {
    let mut x = vec![0.1_f32; 4800];
    x.resize(48_000, 0.0);
    assert_eq!(tail_end(&x, -90.0), Some(4800));
    assert_eq!(tail_end(&x[..4800], -90.0), None);
}

#[test]
fn a_movement_is_judged_against_the_rests_beside_it_not_the_noisiest() {
    // noise at the far end of the knob must not hide a click near its start
    let mut next = noise();
    let mut x = sine(|_| 440.0, |_| 0.4);
    for v in &mut x[REST + MOVE..] {
        *v += (0.02 * next()) as f32;
    }
    x[REST + MOVE / 8] += 0.02;
    let rests = [
        4800..REST,
        REST + MOVE / 2..REST + MOVE / 2 + 9600,
        REST + MOVE + 4800..LEN,
    ];
    let positions: Vec<f64> = (0..LEN / BLOCK)
        .map(|k| match k * BLOCK {
            n if (REST + MOVE / 2..REST + MOVE / 2 + 9600).contains(&n) => 0.5,
            n => ramp(n),
        })
        .collect();
    let motion = REST..REST + MOVE / 4;
    let take = Moving {
        positions: &positions,
        rests: &rests,
        motion: std::slice::from_ref(&motion),
    };
    let f = motion_faults(&x, &residual(&x), &take).unwrap();
    assert!(f.click.excess_db() > 20.0, "{f:?}");
}

/// A 997 Hz sine on one channel of `seconds` at `lufs`, then one of `more` seconds at `then` LUFS.
fn two_parts(lufs: f64, seconds: usize, then: f64, more: usize) -> Vec<Vec<f32>> {
    let amplitude = |lufs: f64| 10f64.powf((lufs + 3.01) / 20.0);
    let tone = (0..(seconds + more) * 48_000)
        .map(|n| {
            let level = if n < seconds * 48_000 { lufs } else { then };
            (amplitude(level) * (TAU * 997.0 * n as f64 / RATE).sin()) as f32
        })
        .collect();
    vec![tone, vec![0.0; (seconds + more) * 48_000]]
}

/// What 2 s at `lufs` before a part `under` dB lower measure when the gate drops that part: 17 whole blocks of 400 ms, and the
/// three that hold 3/4, 1/2 and 1/4 of the first part.
fn gated(lufs: f64, under: f64) -> f64 {
    let low = 10f64.powf(-under / 10.0);
    let mixed: f64 = [0.75, 0.5, 0.25]
        .iter()
        .map(|part| part + (1.0 - part) * low)
        .sum();
    lufs + 10.0 * ((17.0 + mixed) / 20.0).log10()
}

#[test]
fn the_gate_at_minus_70_lufs_drops_what_is_quieter() {
    // without it the gate 10 LU under the mean would fall below -75 and keep the second part
    let found = loudness(&two_parts(-60.0, 2, -75.0, 10)).unwrap();
    assert!((found - gated(-60.0, 15.0)).abs() < 0.1, "{found}");
}

#[test]
fn the_gate_10_lu_under_the_mean_drops_a_part_20_lu_lower() {
    let found = loudness(&two_parts(-23.0, 2, -43.0, 10)).unwrap();
    assert!((found - gated(-23.0, 20.0)).abs() < 0.1, "{found}");
}

#[test]
fn a_tone_followed_by_silence_has_the_loudness_of_the_tone() {
    let found = loudness(&two_parts(-23.0, 2, -200.0, 10)).unwrap();
    assert!((found - gated(-23.0, 200.0)).abs() < 0.1, "{found}");
}

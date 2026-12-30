//! The true peak of a signal (ITU-R BS.1770 annex 2): its largest value between the samples too, by 4 times oversampling.

use std::f64::consts::PI;

use super::level::peak;

const PHASES: usize = 4;
const HALF: i64 = 16;

pub fn true_peak(x: &[f32]) -> f64 {
    // a windowed sinc for each of the positions between two samples
    let filters: Vec<Vec<f64>> = (1..PHASES)
        .map(|phase| {
            let shift = phase as f64 / PHASES as f64;
            (-HALF + 1..=HALF)
                .map(|k| {
                    let t = k as f64 - shift;
                    let window = 0.5 + 0.5 * (PI * t / HALF as f64).cos();
                    window * (PI * t).sin() / (PI * t)
                })
                .collect()
        })
        .collect();
    let at = |n: i64| usize::try_from(n).ok().and_then(|n| x.get(n)).copied();
    let mut top = peak(x);
    for n in 0..x.len() as i64 {
        for filter in &filters {
            let value: f64 = filter
                .iter()
                .zip(-HALF + 1..)
                .map(|(h, k)| h * f64::from(at(n + k).unwrap_or(0.0)))
                .sum();
            top = top.max(value.abs());
        }
    }
    top
}

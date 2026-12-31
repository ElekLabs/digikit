//! Unscaled Fourier transforms (`rustfft`) used by the rig's spectral measurements, and the Hann window.

use std::f64::consts::TAU;

pub(crate) use rustfft::num_complex::Complex64;
use rustfft::{FftDirection, FftPlanner};

pub(crate) fn hann(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            if n < 2 {
                1.0
            } else {
                0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos()
            }
        })
        .collect()
}

/// The unscaled forward transform, in place, of any length.
pub(crate) fn fft(bins: &mut [Complex64]) {
    transform(bins, FftDirection::Forward);
}

/// The unscaled inverse transform: `ifft` after `fft` multiplies by the length.
pub(crate) fn ifft(bins: &mut [Complex64]) {
    transform(bins, FftDirection::Inverse);
}

fn transform(bins: &mut [Complex64], direction: FftDirection) {
    if bins.len() > 1 {
        FftPlanner::new()
            .plan_fft(bins.len(), direction)
            .process(bins);
    }
}

/// The power of the lower half of the bins of `samples`, zero padded to `size`.
pub(crate) fn power(samples: impl Iterator<Item = f64>, size: usize) -> Vec<f64> {
    let mut bins: Vec<Complex64> = samples.map(Complex64::from).collect();
    bins.resize(size, Complex64::ZERO);
    fft(&mut bins);
    bins[..size / 2].iter().map(|bin| bin.norm_sqr()).collect()
}

pub(super) fn hann_power(samples: &[f32], size: usize) -> (Vec<f64>, f64) {
    let window = hann(samples.len());
    let norm = window.iter().map(|v| v * v).sum();
    let windowed = samples
        .iter()
        .zip(window)
        .map(|(sample, weight)| f64::from(*sample) * weight);
    (power(windowed, size), norm)
}

//! The true peak of a signal (ITU-R BS.1770 annex 2, `ebur128`): its largest value between the samples too.

use ebur128::{EbuR128, Mode};

use crate::audio::RATE;

/// Of one channel, as an amplitude; never under the largest sample.
pub fn true_peak(x: &[f32]) -> f64 {
    EbuR128::new(1, RATE, Mode::TRUE_PEAK)
        .and_then(|mut meter| {
            meter.add_frames_f32(x)?;
            meter.true_peak(0)
        })
        .expect("one channel at the rig's rate is a valid meter")
}

//! Measures of a recording: pure functions over sample arrays at 48 kHz.
//!
//! Faults of a knob movement: the tone is followed and removed by linear prediction (`residual`), so that the measures need no
//! second take and work on a recording of any target. `difference` is the extra evidence a deterministic runner can give.
//!
//! References (public): S. J. Godsill and P. J. W. Rayner, "Digital Audio Restoration", Springer 1998, chapter 5 (clicks as
//! outliers of the autoregressive prediction error); S. V. Vaseghi and P. J. W. Rayner, IEE Proceedings I, 137(1), 1990;
//! P. A. A. Esquef, M. Karjalainen and V. Valimaki, DSP 2002; J. P. Burg, "Maximum entropy spectral analysis", 1975 (the fit);
//! ITU-R BS.1770 (loudness, true peak). A level in dBFS is against an amplitude of 1.0, over 0 to 24 kHz, unweighted.

mod correlation;
mod dc;
mod difference;
mod faults;
mod level;
mod loudness;
mod residual;
mod step;
mod stretches;
mod tail;
mod tone;
mod true_peak;

pub use correlation::correlation;
pub use dc::dc;
pub use difference::{Difference, difference};
pub use faults::{BLOCK, Fault, MotionFaults, Moving, motion_faults};
pub use level::{FLOOR_DB, db, peak, rms};
pub use loudness::loudness;
pub use residual::residual;
pub use step::step;
pub use stretches::without;
pub use tail::tail_end;
pub use tone::Spectrum;
pub use true_peak::true_peak;

#[cfg(test)]
mod tests;

//! Faults of a knob movement, measured in one recording: pure functions over sample arrays.
//!
//! The tone is followed and removed by linear prediction (`residual`), so that the measures need no second take and work on a
//! recording of any target. `difference` is the extra evidence a deterministic runner can give: the same render without motion.
//!
//! References (public): S. J. Godsill and P. J. W. Rayner, "Digital Audio Restoration", Springer 1998, chapter 5 (clicks as
//! outliers of the autoregressive prediction error); S. V. Vaseghi and P. J. W. Rayner, "Detection and suppression of impulsive
//! noise in speech communication systems", IEE Proceedings I, 137(1), 1990; P. A. A. Esquef, M. Karjalainen and V. Valimaki,
//! "Detection of clicks in audio signals using warped linear prediction", DSP 2002; J. P. Burg, "Maximum entropy spectral
//! analysis", 1975 (the fit used here).

mod click;
mod difference;
mod faults;
mod level;
mod residual;
mod rest;
mod stretches;
mod zipper;

pub use difference::{Difference, difference};
pub use faults::{Fault, MotionFaults, motion_faults};
pub use level::{FLOOR_DB, db, peak, rms};
pub use residual::residual;
pub use rest::{AtRest, at_rest};
pub use stretches::without;

#[cfg(test)]
mod tests;

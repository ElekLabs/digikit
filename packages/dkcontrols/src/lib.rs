//! How a knob turns: [`TurnCurve`] (the rule from encoder counts to a step of the value, a normal and a coarse [`TurnStep`]) and [`KnobMotion`] (the per-knob state that applies it).
//! Pure `no_std`: no firmware types and no service state.
#![no_std]

mod knob_motion;
mod settle_clock;
mod turn_curve;
mod turn_step;

pub use knob_motion::KnobMotion;
pub use settle_clock::{SettleClock, SETTLE_PERIOD_MS};
pub use turn_curve::TurnCurve;
pub use turn_step::TurnStep;

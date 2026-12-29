//! The `sampler` service: a sampling profiler of the main processor on PIT1. Off until asked; while off it reads and writes nothing.
//! Start with [`sampler`]; [`capture`] is what the interrupt handler of the service file calls.
#![cfg_attr(not(test), no_std)]

pub mod bank;
pub mod capture;
pub mod chip;
pub mod idle;
pub mod period;
pub mod pit;
mod provider;
pub mod sampler;
pub mod wire;

#[cfg(test)]
mod fake;

pub use capture::{Capture, Next};
pub use chip::Chip;
pub use sampler::Sampler;

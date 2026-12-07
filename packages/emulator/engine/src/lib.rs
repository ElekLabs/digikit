//! `digi-engine`: the guest of the emulator control stack.
//!
//! - [`Engine`]: the coupled runtime, the firmware session around it, the jobs and scheduled inputs that advance it, and
//!   everything a request reads from or writes to it. It knows nothing of the control protocol, the event transport or the
//!   host's files (see `engine.rs`).
//! - [`firmware`], [`runtime_patch`]: firmware section and DSP analysis, and the patched-runtime build the engine installs.
//! - [`sharc_profile`]: the DSP execution count figures the engine reports.
//!
//! The plumbing (`digi-control`) depends on this crate, never the reverse.

mod engine;
pub mod firmware;
pub mod runtime_patch;
pub mod sharc_profile;

pub use engine::*;

//! Find, read and set any parameter by its id (docs/design/parameter-access.md). One file per noun; no state but the pending redraw, and no value is kept here.
//!
//! - `write_gate`: [`WriteGate`], may this call run, and on which track.
#![cfg_attr(not(test), no_std)]

mod write_gate;

pub use write_gate::{AdmittedTrack, Moment, WriteGate};

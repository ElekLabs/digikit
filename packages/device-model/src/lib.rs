//! The model of a device as a musician sees it (docs/design/device-model.md).
//!
//! It says what a device is: [`track`] has its tracks and their parts, [`chain`] its signal path and where digikit may take over a stage. It holds no firmware address (`ports/`
//! knows where something lies), no device name and no state, calls no firmware and does no I/O. It is `no_std` with no allocation; the
//! `std` feature adds the loaders of the device files and the renderer of the constant table.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod chain;
pub mod track;

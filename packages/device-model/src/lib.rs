//! The model of a device as a musician sees it (docs/design/device-model.md).
//!
//! It says what a device is: [`track`] has its tracks and their parts, [`chain`] its stages and where digikit may take over one,
//! `topology` (std only) the audio path through them as a graph. It holds no firmware address (`ports/`
//! knows where something lies), no device name and no state, calls no firmware and does no I/O.
//!
//! Without the `std` feature it is `no_std` with no allocation: `services/fx` runs the route decision of [`chain`] on the device so.
//! `std` adds the loaders of the device files and the renderer of the constant table, for `patchkit gen` and the emulator. Nothing on
//! a device reads [`track`]: it gets what `patchkit gen` writes from it.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod chain;
#[cfg(feature = "std")]
pub mod topology;
pub mod track;

//! The device-knobs service: the knobs of a sound track that the device itself has, as the parameter directory knows any other parameter.
//!
//! - `knob`: [`Knob`], the name of a device knob.
//! - `knob_index`: [`KnobIndex`], from a knob to the code of its stock row.
//! - `track_knobs`: [`TrackKnobs`] and [`KnobFacts`], which knobs a track has now.
//! - `label`: the name a person reads of a knob.
//! - `host`: [`Host`], the firmware as the service reads it.
//! - `device_knobs`: [`DeviceKnobs`], the service's owner and its `DeviceKnobStore` part.
#![cfg_attr(not(test), no_std)]

mod device_knobs;
mod host;
mod knob;
mod knob_index;
mod label;
mod track_knobs;
mod turn;

#[cfg(test)]
mod fake;

pub use device_knobs::DeviceKnobs;
pub use host::Host;
pub use knob::Knob;
pub use knob_index::{KnobIndex, Rows, KNOBS_MAX};
pub use label::label;
pub use track_knobs::{KnobFacts, TrackKnobs};
pub use turn::Turn;

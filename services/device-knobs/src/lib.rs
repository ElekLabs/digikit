//! The device-knobs service: the knobs of a sound track that the device itself has, as the parameter directory knows any other parameter.
//!
//! - `choice`: whether a knob is a choice and not a number.
//! - `knob`: [`Knob`], the name of a device knob.
//! - `knob_index`: [`KnobIndex`], from a knob to the code of its stock row.
//! - `track_knobs`: [`TrackKnobs`] and [`KnobFacts`], which knobs a track has now.
//! - `label`: the name a person reads of a knob.
//! - `sound_mark`: which sound a track holds, as one number.
//! - `sound_replacements`: [`SoundReplacements`], the tracks whose sound was replaced as a whole.
//! - `stock_writes`: the writes of the firmware that replace a sound, as the hooks tell them.
//! - `turn`: [`Turn`], where a turn of a knob goes now.
//! - `host`: [`Host`], the firmware as the service reads it.
//! - `device_knobs`: [`DeviceKnobs`], the service's owner and its `DeviceKnobStore` part.
#![cfg_attr(not(test), no_std)]

mod choice;
mod device_knobs;
mod host;
mod knob;
mod knob_index;
mod label;
mod sound_mark;
mod sound_replacements;
mod stock_writes;
mod track_knobs;
mod turn;

#[cfg(test)]
mod fake;

pub use device_knobs::DeviceKnobs;
pub use host::{Host, Name, SoundsInKit};
pub use knob::Knob;
pub use knob_index::{KnobIndex, Rows, KNOBS_MAX};
pub use label::label;
pub use sound_replacements::SoundReplacements;
pub use stock_writes::{kit_restored, kit_written, sound_written};
pub use track_knobs::{KnobFacts, TrackKnobs};
pub use turn::Turn;

//! The `midi` service (docs/design/service-standard.md): a control change sets a knob. The neutral crate, loaded as the service file `dks/` makes of it; it reaches the
//! runtime through `dkrt-abi` (`CoreApi`) and the firmware through [`Host`].
//!
//! One file for each concept: [`learn`] (LEARN's lifecycle), [`held_keys`] (the keys that LEARN reads), [`control_word`] (the control that the MIDI task catches), [`source`] (message in, control and value out), [`panel`] (what LEARN needs of the device's
//! front), [`mappings`] (the saved list), [`receive`] (what the MIDI task does with a message), [`route`] (control in, what to do out), [`stock_call`] (the call into the firmware and the count of
//! calls in flight), `dkrt-svc-device-knob-rows` (the stock row behind a code) and [`midi`](Midi) (the shell, its tick and the calls for others).
#![no_std]
#[cfg(test)]
extern crate std;

pub mod control_word;
pub mod held_keys;
pub mod learn;
pub mod mappings;
mod midi;
pub mod panel;
pub mod receive;
pub mod route;
pub mod source;
pub mod stock_call;

pub use dkrt_svc_device_knob_rows::{StockNames, StockRow};
pub use learn::LearnState;
pub use mappings::Mapping;
pub use midi::actions::{actions, Action};
pub use midi::bind::stock_names;
pub use midi::calls::on_ui_task;
pub use midi::fire::{run_actions, run_values};
pub use midi::list::{Row, ABSENT, UNKNOWN, WORKS};
pub use midi::{Host, Midi};

#[cfg(test)]
pub(crate) mod fake;

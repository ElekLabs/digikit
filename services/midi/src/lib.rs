//! The `midi` service (docs/design/service-standard.md): a control change sets a knob. The neutral crate, loaded as the service file `dks/` makes of it; it reaches the
//! runtime through `dkrt-abi` (`CoreApi`) and the firmware through [`Host`].
//!
//! One file for each concept: [`learn`] (LEARN's decisions), [`control_word`] (the control that the MIDI task catches), [`panel`] (what LEARN needs of the device's
//! front), [`mappings`] (the saved list), [`route`] (message in, what to do out), [`stock_call`] (the call into the firmware and the count of
//! calls in flight), [`stock_knob`] (the stock row behind a code) and [`midi`](Midi) (the shell, its tick and the calls for others).
#![no_std]
#[cfg(test)]
extern crate std;

pub mod control_word;
pub mod learn;
pub mod mappings;
mod midi;
pub mod open_page;
pub mod panel;
pub mod route;
pub mod stock_call;
mod stock_knob;

pub use mappings::Mapping;
pub use midi::calls::{on_ui_task, Row, ABSENT, ANY_SLOT, UNKNOWN, WORKS};
pub use midi::learn::LearnState;
pub use midi::names::{Names, SHORT_BYTES};
pub use midi::{Host, Midi};
pub use stock_knob::StockRow;

#[cfg(test)]
pub(crate) mod fake;

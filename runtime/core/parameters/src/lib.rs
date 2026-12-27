//! Find, read and set any parameter by its id (docs/design/parameter-access.md). One file per noun; no state but the pending redraw, and no value is kept here. The system
//! package gives it the running services, the firmware and the facts of each call (`runtime/core/src/rs/src/package/parameters/`).
//!
//! - `parameters`: [`Parameters`], one request from start to end.
//! - `stores`: [`Stores`], the running services that own values.
//! - `write_gate`: [`WriteGate`], may this call run, and on which track.
//! - `stored_value`: [`StoredValue`], one value in the firmware.
//! - `page_refresh`: [`PageRefresh`], one redraw per pass.
#![cfg_attr(not(test), no_std)]

mod page_refresh;
mod parameters;
mod stored_value;
mod stores;
mod write_gate;

pub use page_refresh::{PageRefresh, Screen};
pub use parameters::Parameters;
pub use stored_value::{ParameterFirmware, StoredValue};
pub use stores::{Store, Stores};
pub use write_gate::{AdmittedTrack, Moment, WriteGate};

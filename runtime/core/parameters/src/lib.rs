//! Find, read and set any parameter by its id (docs/design/parameter-access.md). One file per noun; no state but the pending redraw, and no value is kept here. The system
//! package gives it the running services, the firmware and the facts of each call (`runtime/core/src/rs/src/package/parameters/`).
//!
//! - `parameters`: [`Parameters`], one request from start to end.
//! - `device`: [`Device`], what a request is carried out on.
//! - `declarations`: [`Declarations`], which parameters the loaded modules have.
//! - `stores`: [`Stores`], the running services that own values.
//! - `located`: [`Located`], who answers for an id: a module's declaration, or the store of the device's knobs.
//! - `write_gate`: [`WriteGate`], may this call run, and on which track.
//! - `stored_value`: [`StoredValue`], one value in the firmware.
//! - `page_refresh`: [`PageRefresh`], one redraw per pass.
#![cfg_attr(not(test), no_std)]

mod choice;
mod declarations;
mod device;
mod located;
mod page_refresh;
mod parameters;
mod stored_value;
mod stores;
mod write_gate;

pub use declarations::{locate, Declarations, Found};
pub use device::Device;
pub use located::Located;
pub use page_refresh::{PageRefresh, Screen};
pub use parameters::Parameters;
pub use stored_value::{ParameterFirmware, StoredValue, Write};
pub use stores::Stores;
pub use write_gate::{AdmittedTrack, Moment, WriteGate};

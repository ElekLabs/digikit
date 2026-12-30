//! patchkit-firmware: The firmware image and its facts: container, device data, boot ROM, flash RPC, port files of the stock images, and `Error`.
//! One of the concept crates `patchkit` is split into (docs/plans/patchkit-split.md).

#[macro_use]
pub mod error;
pub mod aplib;
pub mod boot_fill;
pub mod bootrom;
pub mod chain_numbers;
pub mod devdata;
pub mod dsp;
pub mod firmware;
pub mod flash_rpc;
pub mod interrupt_source;
pub mod port;
pub mod syx;
pub mod test_input;
pub use dkpatchrecord::record;
pub use error::{Error, Result};

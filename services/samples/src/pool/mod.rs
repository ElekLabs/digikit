//! Which samples are loaded and where they are read: the pool table, the two backings, the adapter and what a call names.
mod adapter;
pub mod answer;
pub(crate) mod backing;
pub mod ddr;
pub mod entry;
pub(crate) mod store_pool;
pub mod table;
pub(crate) mod tracks;
pub(crate) mod window_source;
pub(crate) mod window_target;

pub use adapter::*;

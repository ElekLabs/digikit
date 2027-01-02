//! Which samples are loaded and where they are read. For its callers the pool is a repository of samples; what holds their data is one of
//! three storages behind one port (`storage.rs`): the stock pool (`stock_pool.rs`), the pool over sound memory (`memory_storage/`) or a
//! SampleStore (`store_pool.rs`).
pub mod answer;
pub(crate) mod any_storage;
pub mod entry;
pub mod file_storage;
pub mod memory_storage;
mod stock_pool;
pub(crate) mod storage;
pub(crate) mod store_pool;
pub mod table;
pub(crate) mod tracks;
pub(crate) mod window_source;
pub(crate) mod window_target;

pub use stock_pool::*;

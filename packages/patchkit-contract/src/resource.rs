//! A resource of a service: its one declaration (`[[service.resource]]`), where its limit comes from, the numbers of a device that resolve it and the
//! constants generated from it. Reading (`declaration`, `limit`), deciding (`limit`, `device_limits`) and writing (`constants`) are apart.

mod aggregate;
mod chain_place;
pub mod constants;
mod declaration;
mod device_limits;
mod image_tables;
mod image_tables_file;
mod limit;
mod limit_kind;

pub use aggregate::Aggregate;
pub use chain_place::ChainPlace;
pub use declaration::{CORE_RESOURCES, Resource};
pub use device_limits::DeviceLimits;
pub use image_tables::IMAGE_TABLES;
pub(crate) use image_tables_file::image_tables_file;
pub use limit::{Limit, Source};
pub use limit_kind::LimitKind;

#[cfg(test)]
mod tests;

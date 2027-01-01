//! The sample backing that owns a DDR range of the DSP and fills it from the card over link port 0 (docs/design/dn2-sample-pool.md):
//! `ddr_pool` the owner, `allocator` its pages, `job` and `transfer` one load on the worker task, `page_link`, `wire` and `lp0` the link,
//! `chunks` where a sample's pages are, `overview` and `window` its peaks, `loaded` what the windows read. The DSP end is
//! `dks/dsp/pool-dn2.s`.
pub mod allocator;
pub mod chunks;
pub mod ddr_pool;
#[cfg(test)]
mod fakes;
pub mod job;
pub mod loaded;
pub mod lp0;
pub mod overview;
pub mod page_link;
pub mod transfer;
pub mod window;
pub mod wire;

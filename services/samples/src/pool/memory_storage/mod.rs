//! The sample pool over sound memory (`dkrt_sound_memory`), the Digitone II's storage (docs/design/dn2-sample-pool.md): `memory_pool` the
//! owner of the loads, `catalogue` which file lies in which region and who uses it, `planes` how a sample lies in its region, `source`
//! the bytes of a load, `overview` and `window` its peaks, `loaded` what the windows read.
mod catalogue;
#[cfg(test)]
mod fakes;
mod loaded;
mod memory_pool;
mod overview;
mod planes;
mod source;
mod window;

pub use loaded::LoadedFiles;
pub use memory_pool::{MemoryPool, LOADED, QUEUED, REQUESTS};
pub use overview::EntryOverviews;
pub use source::SampleSource;
pub use window::{window_step, Window};

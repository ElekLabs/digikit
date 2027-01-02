//! `samples` service: per-track stereo samples, the sample-pool calls and the peak windows (docs/plans/runtime-slimming.md, RS-S). A crate of its own, linked into the
//! service file `services/samples.dks` (`dks/`), never into the runtime. It reaches the core only through `dkrt-abi`: `CoreApi` (interface C: the link, the DSP loader
//! state, the job queue, the log, `module_of`, `storage_stat`, `storage_stat_head`, `irq_mask`, `device_id` and `info`). Every function that needs the core takes it by
//! reference (`core: &C`, `C: CoreApi`): the service file passes its `ImportCore` and a host test a `FakeCore`.
//!
//! Owner objects, each with private state:
//! - [`samples::Samples`]: the owner of the service, one instance in the file's cell. It holds the three below and implements `Provider` (start), `DspPart` (the track-table
//!   record of a module's DSP section) and `Ticker` (one step of every track).
//! - `pool::tracks::Tracks`: the clients' tracks. The state machine of a track is `dkrt_sdk::sample_tracks`; `tracks` binds it to a file storage and to the table writes. The
//!   tables `DKRT_SMP_RECORDS` and `DKRT_SMP_CONTROL` stay named statics, because device tests read them by symbol; `Tracks::reserve` is their only writer.
//! - `writes::Writes`: the table writes over the DSP link (close, publish), one in flight at a time.
//! - `pool::any_storage::AnyStorage`: which storage holds the sample data, chosen at start, one of three behind `pool::storage::Storage`: the stock pool (`pool::StockPool`) and the pool over
//!   sound memory (`pool::memory_storage::MemoryPool`, over the crate `dkrt-sound-memory`), both under the tracks (`pool::file_storage::FileStorage`), or a platform host's SampleStore
//!   (`pool::store_pool::StorePool`).
//! - `peak_windows::PeakWindows`: the peak windows, run on the job queue.
//!
//! Folders, each importing only the ones after it: `samples` (the owner), `peak_windows` (the waveform a page asks for), `pool` (which samples are loaded and where they are read), then
//! `writes`, `extrema`, `files` and `pool_size`; `dsp` uses `pool`.
//!
//! Modules: `files` (the sample root of the device and the identity of a file), [`dsp`] (check and claim of the track-table record of a DSP section). The C entry points
//! (`dk_sample_pool_*` and the two pool event slots) are in `dks/src/exports.rs`.
#![no_std]
#[cfg(test)]
extern crate std;
pub mod dsp;
pub mod events;
mod extrema;
mod files;
pub mod gen_resources;
pub mod peak_windows;
pub mod pool;
mod pool_size;
pub mod samples;
pub mod service_file;
mod writes;

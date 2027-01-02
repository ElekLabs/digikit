//! `Storage`: what the owner (`Samples`) asks of whatever holds the sample data, whichever of the three it is (`any_storage.rs`): the stock
//! pool, the pool over sound memory (both `Tracked`) or a platform host's SampleStore (`store_pool.rs`).
mod store;
mod tracked;

use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Counted, Overviews};
use crate::pool::table::PoolCell;
use crate::pool::tracks::Tracks;
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use dkrt_abi::core_api::CoreApi;

pub(crate) use tracked::Tracked;

/// The answer of `peaks`.
pub(crate) enum Peaks {
    Answered(i32),
    /// The storage has no overview of this entry yet: one is to be counted from its card file.
    Uncounted,
}

pub(crate) trait Storage {
    /// Can it take a load at all?
    fn present(&self) -> bool;

    /// Is a load, a clear or a lease outstanding? Then the service cannot be taken down.
    fn busy(&self, tracks: &Tracks) -> bool;

    /// `dk_sample_pool_open`.
    fn open<C: CoreApi>(&mut self, core: &C, table: &PoolCell, tracks: &Tracks) -> i32;

    /// `dk_sample_pool_free`: the largest run a load could be given now, in mono frames, or a negative code (`E_BUSY`: call again).
    fn free<C: CoreApi>(&mut self, core: &C, table: &PoolCell, tracks: &Tracks, handle: u32)
        -> i32;

    /// `dk_sample_pool_peaks`.
    fn peaks<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        overviews: &Overviews,
        entry: Entry,
        answer: Answer,
    ) -> Peaks;

    /// What the call of a module resolves to (the client, the entry's handle, its card file and the source that reads it), or the error of the call:
    /// a handle that is no client, an entry that is not READY or not the one of `token`.
    fn window_target<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        entry: Entry,
    ) -> Result<Target, i32>;

    /// The source that reads the windows (the one a queued window starts with).
    fn window_source(&self) -> Option<WindowSource>;

    /// Does entry `index` of `client` still hold the load of `token`? A window of an entry that was reloaded, cleared or unloaded is dropped.
    fn window_alive<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        client: usize,
        index: u32,
        token: u32,
    ) -> bool;

    /// An overview counted by a job becomes the one shown. Only a storage that answers `Peaks::Uncounted` asks for one: a storage that
    /// counts each overview while it loads has no use for it.
    fn take_overview(&self, _overviews: &mut Overviews, _counted: Counted<'_>) {}

    /// The module with consumer id `consumer` is detached: the client slot it had, whose peak window the caller stops. A storage that
    /// holds by module record gives back in `release`: it has no slot here.
    fn detach<C: CoreApi>(&mut self, _core: &C, _table: &PoolCell, _consumer: u8) -> Option<usize> {
        None
    }

    /// Give back what module record `module` holds. `stop_window(client)` is called for each client given back. A storage that holds
    /// by consumer gives back in `detach`.
    fn release<C: CoreApi>(
        &mut self,
        _core: &C,
        _table: &PoolCell,
        _tracks: &mut Tracks,
        _module: usize,
        _stop_window: impl FnMut(usize),
    ) {
    }

    /// The storage lost every sample. A storage that never reports a loss has nothing to do.
    fn lost<C: CoreApi>(&mut self, _core: &C, _table: &PoolCell, _tracks: &mut Tracks) {}

    /// One step, in the early phase of the UI pass.
    fn tick<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &mut Tracks,
        overviews: &mut Overviews,
    );
}

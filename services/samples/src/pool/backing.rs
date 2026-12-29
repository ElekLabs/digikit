//! `Backing`: what holds the PCM of the module pools, chosen once at `start`.
//! - `Card`: the standard backing, the SHARC service's: the tracks (`tracks.rs`) over the sample-pool adapter (`adapter.rs`), which `Samples` owns beside it.
//! - `Store`: a platform host's SampleStore (`store_pool.rs`), which keeps the PCM itself.
//!
//! `Samples` calls one method for each moment the backings differ in, and holds no test of which backing it has.

use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Counted, Overviews, StorePool};
use crate::pool::table::PoolCell;
use crate::pool::tracks::Tracks;
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use crate::pool::Pool;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::service::tick_phase;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::E_CONTRACT;

// One backing lives in the owner for the life of the service; there is no allocator to box the store.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Backing {
    Card,
    Store(StorePool),
}

impl Backing {
    /// The SampleStore the image's `dsp_host` offers (with the file reader), if it offers one; else the standard backing. The choice follows the part, not the kind of the host.
    pub(crate) fn choose<C: CoreApi>(core: &C) -> Backing {
        match StorePool::from_info(core) {
            Some(pool) => Backing::Store(pool),
            None => Backing::Card,
        }
    }

    /// Does the backing keep the PCM itself (so no adapter has to be there)?
    pub(crate) fn is_store(&self) -> bool {
        matches!(self, Backing::Store(_))
    }

    /// Is a load, a clear or a lease of this backing outstanding? Then the service cannot be taken down: its adapter or its store is
    /// still served by the tick, and an adapter writes into the tracks.
    pub(crate) fn busy(&self, tracks: &Tracks) -> bool {
        match self {
            Backing::Card => tracks.loading(),
            Backing::Store(store) => store.busy(),
        }
    }

    /// `dk_sample_pool_open`.
    pub(crate) fn open_first<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
    ) -> i32 {
        match self {
            Backing::Card => tracks.open_first(core),
            Backing::Store(pool) => pool.open(core, table),
        }
    }

    /// `dk_sample_pool_peaks`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn peaks<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        pool: &Pool,
        overviews: &Overviews,
        entry: Entry,
        answer: Answer,
    ) -> i32 {
        let (handle, index, token) = (entry.handle(), entry.index(), entry.token());
        match self {
            Backing::Card => tracks.peaks(pool, entry, answer),
            Backing::Store(_) => match table.with(core, |t| t.peak_info(handle, index, token)) {
                Ok(c) => StorePool::peaks(overviews, c, entry, answer),
                Err(error) => error,
            },
        }
    }

    /// `dk_sample_pool_free`: the largest run a load could be given now, in mono frames, or a negative code (`E_BUSY`: the store has not answered, call again).
    pub(crate) fn free<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        pool: &Pool,
        handle: u32,
    ) -> i32 {
        match self {
            Backing::Card => tracks.free(pool, handle),
            Backing::Store(store) => match table.with(core, |t| t.client(handle)) {
                Ok(_) => store.free(),
                Err(error) => error,
            },
        }
    }

    /// `dk_sample_pool_peaks_window`: what the call of a module resolves to (the client, the entry's handle, its card file and the source that reads it), or the error of the call:
    /// a handle that is no client, an entry that is not READY or not the one of `token`.
    pub(crate) fn window_target<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        pool: &Pool,
        entry: Entry,
    ) -> Result<Target, i32> {
        let (handle, index, token) = (entry.handle(), entry.index(), entry.token());
        let mut path = [0u8; PATH + 1];
        match self {
            Backing::Card => {
                let client = tracks.client(handle)?;
                let source = WindowSource::of_pool(pool).ok_or(E_CONTRACT)?;
                let handle = tracks.core().peak_handle(client, index as usize, token)?;
                let stored = tracks.core().path(client, index as usize)?;
                path[..stored.len()].copy_from_slice(stored);
                Ok(Target {
                    client,
                    handle,
                    path,
                    stamp: 0,
                    source,
                })
            }
            Backing::Store(store) => {
                let (client, info, stamp) =
                    table.with(core, |t| t.window_entry(handle, index, token, &mut path))?;
                Ok(Target {
                    client,
                    handle: Handle {
                        id: 0,
                        token,
                        base_l: 0,
                        base_r: 0,
                        frames: info.frames,
                        rate: info.rate,
                        channels: info.channels,
                    },
                    path,
                    stamp,
                    source: WindowSource::of_store(store),
                })
            }
        }
    }

    /// An overview counted by a job (`Counted`): it becomes the overview shown.
    pub(crate) fn take_overview(&self, overviews: &mut Overviews, counted: Counted<'_>) {
        if let Backing::Store(_) = self {
            overviews.fill(
                counted.client,
                counted.index,
                counted.token,
                counted.frames,
                counted.width,
                counted.pairs,
            );
        }
    }

    /// The source that reads the windows of this backing (the one a queued window starts with); `None` without a backing adapter.
    pub(crate) fn window_source(&self, pool: &Pool) -> Option<WindowSource> {
        match self {
            Backing::Card => WindowSource::of_pool(pool),
            Backing::Store(store) => Some(WindowSource::of_store(store)),
        }
    }

    /// Does entry `index` of `client` still hold the load of `token`? A window of an entry that was reloaded, cleared or unloaded is dropped.
    pub(crate) fn window_alive<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        tracks: &Tracks,
        client: usize,
        index: u32,
        token: u32,
    ) -> bool {
        match self {
            Backing::Card => tracks
                .core()
                .peak_handle(client, index as usize, token)
                .is_ok(),
            Backing::Store(_) => table.with(core, |t| {
                t.peak_info(client as u32 + 1, index, token).is_ok()
            }),
        }
    }

    /// The module with consumer id `consumer` is detached from the service: a store's pool closes. The answer is the client slot it had, whose peak window the caller stops.
    pub(crate) fn detach<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        consumer: u8,
    ) -> Option<usize> {
        match self {
            Backing::Card => None,
            Backing::Store(pool) => pool.release(core, table, consumer),
        }
    }

    /// Give back what module record `module` holds: its tracks and pool references. `stop_window(client)` is called for each client given back, to stop its peak window.
    pub(crate) fn release<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &mut Tracks,
        pool: &Pool,
        module: usize,
        stop_window: impl FnMut(usize),
    ) {
        match self {
            // a store's module is given back by `detach`
            Backing::Store(_) => {}
            Backing::Card => {
                // the window of each client is stopped in the walk of its teardown, before its slot is free (as the old `remove` did)
                tracks.release(core, pool, module, stop_window);
                tracks.mirror(core, table);
            }
        }
    }

    /// One step of the pools, in the early phase of the UI pass.
    pub(crate) fn tick<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &mut Tracks,
        pool: &Pool,
        overviews: &mut Overviews,
        phase: u32,
    ) {
        if phase != tick_phase::EARLY {
            return;
        }
        match self {
            Backing::Store(store) => store.tick(core, table, overviews),
            Backing::Card => {
                if pool.present() {
                    // the requests of the calls of a module first, then one step of every track, then what a call reads is the new state
                    tracks.intake(core, table);
                    tracks.tick(core, pool);
                    tracks.mirror(core, table);
                }
            }
        }
    }
}

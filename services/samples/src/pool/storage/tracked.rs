//! `Tracked`: a file storage under the tracks (`tracks.rs`), which hold what each entry of a module plays and publish it to the DSP.
use super::{Peaks, Storage};
use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::file_storage::StepStorage;
use crate::pool::store_pool::{Counted, Overviews};
use crate::pool::table::PoolCell;
use crate::pool::tracks::Tracks;
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::sample_tracks::PATH;
use dkrt_sdk::E_CONTRACT;

pub(crate) struct Tracked<F>(pub(crate) F);

impl<F: StepStorage> Storage for Tracked<F> {
    fn present(&self) -> bool {
        self.0.present()
    }

    fn busy(&self, tracks: &Tracks) -> bool {
        tracks.loading()
    }

    fn open<C: CoreApi>(&mut self, core: &C, _: &PoolCell, tracks: &Tracks) -> i32 {
        tracks.open_first(core)
    }

    fn free<C: CoreApi>(&mut self, _: &C, _: &PoolCell, tracks: &Tracks, handle: u32) -> i32 {
        tracks.free(&mut self.0, handle)
    }

    fn peaks<C: CoreApi>(
        &mut self,
        _: &C,
        _: &PoolCell,
        tracks: &Tracks,
        _: &Overviews,
        entry: Entry,
        answer: Answer,
    ) -> Peaks {
        Peaks::Answered(tracks.peaks(&mut self.0, entry, answer))
    }

    fn window_target<C: CoreApi>(
        &self,
        _: &C,
        _: &PoolCell,
        tracks: &Tracks,
        entry: Entry,
    ) -> Result<Target, i32> {
        let client = tracks.client(entry.handle())?;
        let source = self.window_source().ok_or(E_CONTRACT)?;
        let index = entry.index() as usize;
        let handle = tracks.core().peak_handle(client, index, entry.token())?;
        let mut path = [0u8; PATH + 1];
        let stored = tracks.core().path(client, index)?;
        path[..stored.len()].copy_from_slice(stored);
        Ok(Target {
            client,
            handle,
            path,
            stamp: 0,
            source,
        })
    }

    fn window_source(&self) -> Option<WindowSource> {
        self.0.window_step().map(WindowSource::Step)
    }

    fn window_alive<C: CoreApi>(
        &self,
        _: &C,
        _: &PoolCell,
        tracks: &Tracks,
        client: usize,
        index: u32,
        token: u32,
    ) -> bool {
        tracks
            .core()
            .peak_handle(client, index as usize, token)
            .is_ok()
    }

    fn take_overview(&self, _: &mut Overviews, _: Counted<'_>) {}

    fn detach<C: CoreApi>(&mut self, _: &C, _: &PoolCell, _: u8) -> Option<usize> {
        None
    }

    fn release<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &mut Tracks,
        module: usize,
        stop_window: impl FnMut(usize),
    ) {
        // the window of each client is stopped in the walk of its teardown, before its slot is free
        tracks.release(core, &mut self.0, module, stop_window);
        tracks.mirror(core, table);
    }

    fn lost<C: CoreApi>(&mut self, core: &C, table: &PoolCell, tracks: &mut Tracks) {
        // the calls of a module that came before the loss are applied first, as they were when they changed the machine at once
        tracks.intake(core, table);
        tracks.pool_lost(core, &mut self.0);
        tracks.mirror(core, table);
    }

    fn tick<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        tracks: &mut Tracks,
        _: &mut Overviews,
    ) {
        if !self.0.present() {
            return;
        }
        while let Some(done) = self.0.step(core) {
            tracks.pool_done(done.req, done.result);
        }
        // the requests of the calls of a module first, then one step of every track, then what a call reads is the new state
        tracks.intake(core, table);
        tracks.tick(core, &mut self.0);
        tracks.mirror(core, table);
    }
}

//! The SampleStore as a `Storage`: the host keeps the PCM and the entries of each module, so no tracks are involved.
use super::{Peaks, Storage};
use crate::pool::answer::Answer;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Counted, Overviews, StorePool};
use crate::pool::table::PoolCell;
use crate::pool::tracks::Tracks;
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::E_CHANGED;

impl Storage for StorePool {
    fn present(&self) -> bool {
        true
    }

    fn busy(&self, _: &Tracks) -> bool {
        StorePool::busy(self)
    }

    fn open<C: CoreApi>(&mut self, core: &C, table: &PoolCell, _: &Tracks) -> i32 {
        StorePool::open(self, core, table)
    }

    fn free<C: CoreApi>(&mut self, core: &C, table: &PoolCell, _: &Tracks, handle: u32) -> i32 {
        match table.with(core, |t| t.client(handle)) {
            Ok(_) => StorePool::free(self),
            Err(error) => error,
        }
    }

    fn peaks<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        _: &Tracks,
        overviews: &Overviews,
        entry: Entry,
        answer: Answer,
    ) -> Peaks {
        let (handle, index, token) = (entry.handle(), entry.index(), entry.token());
        match table.with(core, |t| t.peak_info(handle, index, token)) {
            Ok(client) => match StorePool::peaks(overviews, client, entry, answer) {
                E_CHANGED => Peaks::Uncounted,
                answered => Peaks::Answered(answered),
            },
            Err(error) => Peaks::Answered(error),
        }
    }

    fn window_target<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        _: &Tracks,
        entry: Entry,
    ) -> Result<Target, i32> {
        let (handle, index, token) = (entry.handle(), entry.index(), entry.token());
        let mut path = [0u8; PATH + 1];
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
            source: WindowSource::of_store(self),
        })
    }

    fn window_source(&self) -> Option<WindowSource> {
        Some(WindowSource::of_store(self))
    }

    fn window_alive<C: CoreApi>(
        &self,
        core: &C,
        table: &PoolCell,
        _: &Tracks,
        client: usize,
        index: u32,
        token: u32,
    ) -> bool {
        table.with(core, |t| {
            t.peak_info(client as u32 + 1, index, token).is_ok()
        })
    }

    fn take_overview(&self, overviews: &mut Overviews, counted: Counted<'_>) {
        overviews.fill(
            counted.client,
            counted.index,
            counted.token,
            counted.frames,
            counted.width,
            counted.pairs,
        );
    }

    fn detach<C: CoreApi>(&mut self, core: &C, table: &PoolCell, consumer: u8) -> Option<usize> {
        StorePool::release(self, core, table, consumer)
    }

    // a store's module is given back by `detach`
    fn release<C: CoreApi>(
        &mut self,
        _: &C,
        _: &PoolCell,
        _: &mut Tracks,
        _: usize,
        _: impl FnMut(usize),
    ) {
    }

    // a store reports no loss: its epoch tells it (`StorePool::tick`)
    fn lost<C: CoreApi>(&mut self, _: &C, _: &PoolCell, _: &mut Tracks) {}

    fn tick<C: CoreApi>(
        &mut self,
        core: &C,
        table: &PoolCell,
        _: &mut Tracks,
        overviews: &mut Overviews,
    ) {
        StorePool::tick(self, core, table, overviews)
    }
}

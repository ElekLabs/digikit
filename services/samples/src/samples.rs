//! `Samples`: the owner object of the service. It holds all state: the tracks of the clients (`Tracks`, with the table writes), the sample-pool adapter (`Pool`) and the peak
//! windows (`PeakWindows`). The file's cell holds the one instance (`Provider::start_in` makes it in the file's `init`); the C entry points a module calls and the two pool
//! event slots reach it with `DK_SVC_OWNER.with(...)`.
//!
//! It implements `Provider` (start), `DspPart` (the track-table record of a module's DSP section: `check_sections`, `admit`, `claim`, `loaded`, `release`) and `Ticker` (one
//! step of every track in the early phase of the UI pass). It owns no record kind of the `register` section.
mod reentry;

use crate::dsp;
use crate::peak_windows::job_link::{JobFile, JobLink};
use crate::peak_windows::window_ask::WindowAsk;
use crate::peak_windows::PeakWindows;
use crate::pool::answer::Answer;
use crate::pool::backing::Backing;
use crate::pool::entry::Entry;
use crate::pool::store_pool::{Overviews, StorePool};
use crate::pool::table::{PoolCell, PoolTable, POOL_TABLE};
use crate::pool::tracks::Tracks;
use crate::pool::Pool;
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{DspSec, Job};
use dkrt_abi::provider::{DspPart, Provider, Status, Ticker};
use dkrt_abi::service::{tick_phase, Claim};
use dkrt_abi::store_reader::StoreReader;
use dkrt_sdk::sample_store::SampleStore;
use dkrt_sdk::E_CHANGED;

/// `F` is the service file, which gives the peak windows its job cells and end routine at the start (`JobFile`); a test that makes the owner with `new` passes them itself.
pub struct Samples<F = ()> {
    tracks: Tracks,
    pool: Pool,
    backing: Backing,
    /// The overviews of the store backing's entries (empty and unused on the standard backing).
    overviews: Overviews,
    peaks: PeakWindows,
    /// The pool table (`table.rs`): a cell outside this object, shared with the exports that answer at once. The owner meets it in short sections.
    table: &'static PoolCell,
    file: PhantomData<fn() -> F>,
}

impl<F> Samples<F> {
    /// A service over the backing `pool` (`Pool::none()`: no adapter, so every `sample_pool_add` refuses) and the pool table `table`. `Provider::start_in` empties the table and tells
    /// it whether an adapter is installed; this constructor leaves the table as it is.
    pub fn new(pool: Pool, table: &'static PoolCell, jobs: JobLink) -> Self {
        Samples {
            tracks: Tracks::new(),
            pool,
            backing: Backing::Card,
            overviews: Overviews::new(),
            peaks: PeakWindows::new(jobs),
            table,
            file: PhantomData,
        }
    }

    /// A service over a SampleStore, the backing of a device with a peer core, and the pool table `table` (left as it is, as by `new`). `Provider::start_in` finds the
    /// store in the image instead; a host test gives its own here, because a host image has no table of function addresses a 64-bit build could read.
    pub fn on_store(
        store: SampleStore,
        reader: StoreReader,
        table: &'static PoolCell,
        jobs: JobLink,
    ) -> Self {
        let mut samples = Self::new(Pool::none(), table, jobs);
        samples.backing = Backing::Store(StorePool::new(store, reader));
        samples
    }

    /// Does module record `rec` hold a track table?
    pub fn has_table(&self, rec: usize) -> bool {
        self.tracks.has(rec)
    }

    /// Is the table of module record `rec` live (its DSP image is in, so its writes may go out)?
    pub fn table_is_live(&self, rec: usize) -> bool {
        self.tracks.is_live(rec)
    }

    /// The handle of the calling module's table with local id `local_id` (`E_NOT_FOUND` without one).
    pub fn tracks<C: CoreApi>(&self, core: &C, local_id: u32) -> i32 {
        self.tracks.tracks(core, local_id)
    }

    /// `dk_sample_pool_open`: the handle of the calling module's table with the lowest local id.
    pub fn open_first<C: CoreApi>(&mut self, core: &C) -> i32 {
        self.backing.open_first(core, self.table, &self.tracks)
    }

    /// `dk_sample_pool_free`: the largest run a load could be given now, in mono frames, or a negative code.
    pub fn free<C: CoreApi>(&self, core: &C, handle: u32) -> i32 {
        self.backing
            .free(core, self.table, &self.tracks, &self.pool, handle)
    }

    /// `dk_sample_pool_peaks`. A store backing whose overview is another entry's starts the job that counts it (the answer is `E_CHANGED`, "not ready": the view asks again).
    pub fn peaks<C: CoreApi>(&mut self, core: &C, entry: Entry, answer: Answer) -> i32 {
        let r = self.backing.peaks(
            core,
            self.table,
            &self.tracks,
            &self.pool,
            &self.overviews,
            entry,
            answer,
        );
        if r == E_CHANGED && self.backing.is_store() {
            // an entry that is not READY with the token has no target: nothing to count
            if let Ok(target) =
                self.backing
                    .window_target(core, self.table, &self.tracks, &self.pool, entry)
            {
                self.peaks.overview(core, target, entry);
            }
        }
        r
    }

    /// `dk_sample_pool_peaks_window`.
    pub fn peaks_window<C: CoreApi>(&mut self, core: &C, ask: WindowAsk, answer: Answer) -> i32 {
        let target =
            self.backing
                .window_target(core, self.table, &self.tracks, &self.pool, ask.entry());
        self.peaks.window(core, target, &ask, answer)
    }

    /// `dk_sample_stock_open`: 0 when the adapter can name and describe each track's slot, else `E_CONTRACT`.
    pub fn stock_open(&self) -> i32 {
        if self.pool.stock_present() {
            0
        } else {
            dkrt_sdk::E_CONTRACT
        }
    }

    /// `dk_sample_stock_info`: the `dk_sample_info` (frames, rate, channels, token) of the sample `track`'s own slot selects, written to `out`.
    ///
    /// # Safety
    /// `out` is null or writable for 16 bytes; the adapter's calls.
    pub unsafe fn stock_info(&self, track: u32, out: *mut u8) -> i32 {
        if out.is_null() || (out as usize & 3) != 0 {
            return dkrt_sdk::E_CONTRACT;
        }
        match crate::peak_windows::stock::stock_handle(&self.pool, track) {
            Ok(h) => {
                let o = out as *mut u32;
                core::ptr::write_volatile(o, h.frames);
                core::ptr::write_volatile(o.add(1), h.rate);
                core::ptr::write_volatile(o.add(2), h.channels);
                core::ptr::write_volatile(o.add(3), h.token);
                0
            }
            Err(e) => e,
        }
    }

    /// `dk_sample_stock_peaks_window`: min/max columns of a frame range of the sample `track`'s own slot selects (`token` from `stock_info`).
    ///
    /// # Safety
    /// `out` is null or writable for `capacity` bytes.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn stock_peaks_window<C: CoreApi>(
        &mut self,
        core: &C,
        track: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
        out: *mut u8,
        capacity: u32,
    ) -> i32 {
        self.peaks.stock_window(
            core, &self.pool, track, token, first, frames, columns, out, capacity,
        )
    }

    /// The pool event `pool_done` (applied by `Reentry::apply`, after the call it arrived in): load `req` finished (`result` 0, E_POOL, E_READ or E_FORMAT).
    pub(crate) fn pool_done(&mut self, req: u32, result: i32) {
        self.tracks.pool_done(req, result);
    }

    /// The pool event `PeakDone` (applied by `Reentry::apply`): a peak-window job ended; its window takes the result or starts the newer request.
    pub(crate) fn peak_done<C: CoreApi>(&mut self, core: &C) {
        let source = self.backing.window_source(&self.pool);
        self.peaks.finish(
            core,
            source,
            |client, index, token| {
                client as u32 == crate::peak_windows::stock::STOCK_CLIENT
                    || self.backing
                        .window_alive(core, self.table, &self.tracks, client, index, token)
            },
            |counted| self.backing.take_overview(&mut self.overviews, counted),
        );
    }

    /// The pool event `pool_lost` (applied by `Reentry::apply`): the backing was lost, all handles are invalid.
    pub(crate) fn pool_lost<C: CoreApi>(&mut self, core: &C) {
        // the calls of a module that came before the loss are applied first, as they were when they changed the machine at once
        self.tracks.intake(core, self.table);
        self.tracks.pool_lost(core, &self.pool);
        self.tracks.mirror(core, self.table);
    }
}

impl<C: CoreApi, F: JobFile> Provider<C> for Samples<F> {
    /// Discover the backing and initialize the tracks in place, without copying 35 kB through the stack.
    fn start_in(core: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status> {
        let p = slot.as_mut_ptr();
        // SAFETY: each field is written whole through its own pointer; the three `init` calls work on `MaybeUninit` views of the fields
        unsafe {
            Tracks::init(&mut *(addr_of_mut!((*p).tracks) as *mut MaybeUninit<Tracks>));
            PeakWindows::init(
                &mut *(addr_of_mut!((*p).peaks) as *mut MaybeUninit<PeakWindows>),
                F::job_link(),
            );
            let pool = Pool::from_info(core);
            Overviews::init(&mut *(addr_of_mut!((*p).overviews) as *mut MaybeUninit<Overviews>));
            addr_of_mut!((*p).pool).write(pool);
            addr_of_mut!((*p).table).write(&POOL_TABLE);
            addr_of_mut!((*p).backing).write(Backing::Card);
            (*p).start_backing(core)?;
        }
        Ok(())
    }
    /// `E_BUSY` while a load, a clear, a lease or a peak job is outstanding: each ends in a tick or writes into the service, so it
    /// stays until then (the live job asks again).
    fn can_stop(&self, _core: &C) -> Result<(), Status> {
        if self.backing.busy(&self.tracks) || self.peaks.running() {
            return Err(dkrt_sdk::E_BUSY);
        }
        Ok(())
    }
    /// Yes, also while a load is outstanding: `detach` of the module is what cancels its loads, and the service stays up.
    fn can_detach(&self, _core: &C) -> Result<(), Status> {
        Ok(())
    }
    fn detach(&mut self, core: &C, consumer: dkrt_abi::provider::ConsumerId) {
        if let Some(client) = self.backing.detach(core, self.table, consumer.get()) {
            self.peaks.reset(core, client);
        }
    }
}

impl<C: CoreApi, F> DspPart<C> for Samples<F> {
    fn check_sections(&mut self, _core: &C, sec: &DspSec, _job: &mut Job) -> Result<(), Status> {
        // SAFETY: the section was bounds-checked by the loader before its parts run
        unsafe { dsp::check_sections(sec) }
    }

    fn admit(&mut self, _core: &C, job: &Job) -> Result<(), Status> {
        // SAFETY: `job.bank` is null or points at the record the section check accepted
        unsafe { dsp::admit(&self.tracks, job) }
    }

    fn claim(&mut self, core: &C, c: &mut Claim) {
        // SAFETY: as `admit`
        unsafe { dsp::claim(core, self.table, &mut self.tracks, c) }
    }

    /// Give back the client slots of the module: its tracks are unbound, the pool references released and its peak window stopped.
    fn release(&mut self, core: &C, module: usize) {
        self.backing.release(
            core,
            self.table,
            &mut self.tracks,
            &self.pool,
            module,
            |client| self.peaks.reset(core, client),
        );
    }

    /// Every row of the module is in the DSP: queued table writes may go out.
    fn loaded(&mut self, _core: &C, module: usize) {
        self.tracks.ready(module);
    }
}

impl<F> Samples<F> {
    fn start_backing<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        self.backing = Backing::choose(core);
        let backed = self.backing.is_store() || self.pool.present();
        PoolTable::reset(self.table, core, backed);
        // The SHARC service declares adapter slots, so admission already
        // checks its backing. The store variant has no slots to check.
        if !backed
            && dkrt_abi::dsp_kind::DspKind::of(core.device_id())
                == dkrt_abi::dsp_kind::DspKind::Peer
        {
            return Err(dkrt_sdk::E_CONTRACT);
        }
        Ok(())
    }

    /// The adapter's `dkpool_tick` of one pass, over `pool`: in the early phase only. The adapter delivers completions and finds a stock reset here, before the tracks step. It fires
    /// `pool_done` and `pool_lost`, which reach the owner as events (`samples/reentry.rs`).
    pub fn pre_tick_with(pool: &Pool, phase: u32) {
        if phase == tick_phase::EARLY {
            // SAFETY: the adapter's call
            unsafe { pool.tick() };
        }
    }
}

impl<C: CoreApi, F: JobFile> Ticker<C> for Samples<F> {
    /// The adapter's tick runs before the owner is entered (the table's tick function calls this first, outside the guard), so its events run at once, with the owner idle, and apply
    /// before the writes pump and the track step of this pass, as before the owner had a guard. The adapter comes from the image's table (`sample_pool_info`), as at `start`.
    fn pre_tick(core: &C, phase: u32) {
        // SAFETY: the table of the image holds the addresses of the adapter's functions
        Self::pre_tick_with(&unsafe { Pool::from_info(core) }, phase)
    }

    fn tick(&mut self, core: &C, phase: u32) {
        self.backing.tick(
            core,
            self.table,
            &mut self.tracks,
            &self.pool,
            &mut self.overviews,
            phase,
        );
    }
}

#[cfg(test)]
mod tests;

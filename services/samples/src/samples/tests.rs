use super::*;
use crate::events::PoolEvent;
use crate::extrema::tests::brute;
use crate::peak_windows::job_link::JobLink;
use crate::peak_windows::{PeakJob, PeakJobs};
use crate::pool::answer::Answer;
use crate::pool::file_storage::NoMemory;
use crate::pool::store_pool::tests::{add_file, know_no_owner, leases, native, rig, Rig, HOST};
use crate::pool::table::{pool_clear, pool_status, PoolTable};
use crate::pool::window_source::WindowSource;
use crate::pool::window_target::Target;
use crate::pool::WindowStepFn;
use crate::service_file::ServiceFile;
use dkrt_abi::provider::ConsumerId;
use dkrt_sdk::sample_tracks::{Handle, PATH, READY};
use dkrt_sdk::{E_BUSY, E_LOST};
use dkrt_test_support::{FakeCore, ServiceCall};
use std::boxed::Box;
use std::cell::RefCell;
use std::vec::Vec;

fn table() -> &'static PoolCell {
    Box::leak(Box::new(PoolCell::new(PoolTable::new())))
}

/// The file of the tests: jobs of its own, whose ends `done` keeps for the test.
struct TestFile;

impl ServiceFile for TestFile {
    type Memory = NoMemory;

    fn memory<C: dkrt_abi::core_api::CoreApi>(_: &C) -> Result<Option<NoMemory>, i32> {
        Ok(None)
    }

    fn job_link() -> JobLink {
        JobLink::new(Box::leak(Box::new(PeakJobs::new())), done)
    }
}

type Sut = Samples<TestFile>;

/// The stock storage over the calls `fns`.
fn stock(fns: Option<crate::pool::PoolFns>) -> AnyStorage<NoMemory> {
    AnyStorage::Stock(Tracked(StockPool::new(fns)))
}

/// An owner over the file storage.
fn samples(t: &'static PoolCell) -> Sut {
    Sut::new(StockPool::none(), t, TestFile::job_link())
}

#[test]
fn an_image_without_a_dsp_needs_the_peer_and_reader_tables() {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::ALL
        .iter()
        .find(|p| dkrt_abi::dsp_kind::DspKind::of(p.id) == dkrt_abi::dsp_kind::DspKind::Peer)
        .unwrap()
        .id;
    let mut owner = samples(table());
    assert_eq!(owner.start_storage(&core), Err(dkrt_sdk::E_CONTRACT));
}

/// Ask the window of `client` over a made-up entry, so that its job is the one in flight.
fn ask_window(
    s: &mut Sut,
    core: &FakeCore,
    client: usize,
    step: WindowStepFn,
    frames: u32,
    out: &mut [i16; 8],
) -> i32 {
    let target = Target {
        client,
        handle: Handle {
            id: 1,
            token: 1,
            base_l: 0x1000,
            base_r: 0x2000,
            frames: 1000,
            rate: 48000,
            channels: 2,
        },
        path: [0; PATH + 1],
        stamp: 0,
        source: WindowSource::Step(step),
    };
    let ask = WindowAsk::new(Entry::new(client as u32 + 1, 0, 1), 0, frames, 4);
    // SAFETY: the buffer is a local of the caller
    let answer = unsafe { Answer::new(out.as_mut_ptr().cast(), 16) };
    s.peaks.window(core, Ok(target), &ask, answer)
}

unsafe extern "C" fn one_column(
    _: *const Handle,
    _: *const u8,
    _: u32,
    _: u32,
    _: u32,
    _: *mut i16,
    _: *mut u32,
) -> i32 {
    0
}

/// Release module record 4 of `s` while the window of `client` is in flight: was that job stopped?
fn release_stops_the_window_of(client: usize, s: &mut Sut, core: &FakeCore) -> bool {
    let mut out = [0i16; 8];
    assert_eq!(ask_window(s, core, client, one_column, 1000, &mut out), 0);
    DspPart::<FakeCore>::release(s, core, 4);
    // SAFETY: the job's cells are the owner's own
    unsafe {
        core.job_pump();
        core.job_pump();
    }
    for event in ENDED.with(|e| e.borrow_mut().drain(..).collect::<Vec<_>>()) {
        assert_eq!(event, PoolEvent::PeakDone);
        // the file storage has no track of the made-up entry, so the entry is kept alive here
        s.peaks.finish(core, None, |_, _, _| true, |_| {});
    }
    // a stopped job leaves no columns: the same question starts another
    ask_window(s, core, client, one_column, 1000, &mut out) == 0
}

#[test]
fn a_release_stops_the_peak_window_of_the_freed_client_only() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(samples(t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    assert!(s.tracks.reserve(&core, t, 5, 1, 0x3000, 0x4000));
    assert!(
        release_stops_the_window_of(0, &mut s, &core),
        "the window of the freed client is stopped"
    );
    // the one window is the other module's: it keeps it
    let core = FakeCore::new();
    let mut s = Box::new(samples(t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    assert!(s.tracks.reserve(&core, t, 5, 1, 0x3000, 0x4000));
    assert!(
        !release_stops_the_window_of(1, &mut s, &core),
        "the other module keeps its window"
    );
}

#[test]
fn a_release_stops_the_window_of_every_client_slot_of_the_module() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(samples(t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    assert!(s.tracks.reserve(&core, t, 4, 2, 0x3000, 0x4000));
    assert!(
        release_stops_the_window_of(1, &mut s, &core),
        "the window of the second slot is stopped"
    );
}

unsafe extern "C" fn never_ends(
    _: *const Handle,
    _: *const u8,
    _: u32,
    _: u32,
    _: u32,
    _: *mut i16,
    _: *mut u32,
) -> i32 {
    1
}

/// As above for the file storage: the job runs and a newer question waits when the module's table is released.
#[test]
fn a_release_while_the_job_runs_stops_it_and_starts_no_other() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(samples(t));
    s.storage = stock(Some(crate::pool::PoolFns {
        window_step: never_ends,
        ..crate::pool::refusing()
    }));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    let mut out = [0i16; 8];
    assert_eq!(ask_window(&mut s, &core, 0, never_ends, 1000, &mut out), 0);
    // SAFETY: the job's cells are the owner's own
    unsafe { core.job_pump() };
    assert_eq!(ask_window(&mut s, &core, 0, never_ends, 500, &mut out), 0);
    assert_eq!(core.jobs_queued(), 1, "the first job runs");
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    // SAFETY: as above
    unsafe { core.job_pump() };
    for event in ENDED.with(|e| e.borrow_mut().drain(..).collect::<Vec<_>>()) {
        assert_eq!(event, PoolEvent::PeakDone);
        s.peak_done(&core);
    }
    assert_eq!(
        core.jobs_queued(),
        0,
        "stopped, and no job for the newer question"
    );
}

/// Was a job told to cancel?
fn told_to_cancel(core: &FakeCore) -> bool {
    core.calls()
        .iter()
        .any(|c| matches!(c, ServiceCall::JobCancel { .. }))
}

/// One question and no newer one: the module's table is released while its job runs.
#[test]
fn a_release_cancels_the_running_job_and_the_next_module_of_the_slot_gets_none_of_it() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(samples(t));
    s.storage = stock(Some(crate::pool::PoolFns {
        window_step: never_ends,
        ..crate::pool::refusing()
    }));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    let mut out = [0i16; 8];
    assert_eq!(ask_window(&mut s, &core, 0, never_ends, 1000, &mut out), 0);
    // SAFETY: the job's cells are the owner's own
    unsafe { core.job_pump() };
    assert_eq!(core.jobs_queued(), 1, "the job runs");
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    assert!(told_to_cancel(&core));
    // SAFETY: as above
    unsafe { core.job_pump() };
    assert_eq!(core.jobs_queued(), 0, "the job has ended");
    for event in ENDED.with(|e| e.borrow_mut().drain(..).collect::<Vec<_>>()) {
        assert_eq!(event, PoolEvent::PeakDone);
        s.peak_done(&core);
    }
    // the next module takes the slot and asks the same question: it starts a job of its own
    assert!(s.tracks.reserve(&core, t, 5, 1, 0x1000, 0x2000));
    assert_eq!(ask_window(&mut s, &core, 0, never_ends, 1000, &mut out), 0);
    assert_eq!(core.jobs_queued(), 1);
}

// ---- the peak windows on a SampleStore -------------------------------------------------------------------------------------

std::thread_local! {
    /// The `PeakDone` events the job-end entry made, for the test to apply as the owner would.
    static ENDED: RefCell<Vec<PoolEvent>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn done(ctx: *mut u8, status: i32) {
    PeakJob::end(ctx, status);
    ENDED.with(|e| e.borrow_mut().push(PoolEvent::PeakDone));
}

/// A service over a store with `files` loaded into entries 0, 1, ... of the module with consumer id 5.
struct Store {
    core: FakeCore,
    s: Box<Sut>,
    handle: u32,
    tokens: Vec<u32>,
}

fn store(files: &[(&str, u32, u32)]) -> Store {
    ENDED.with(|e| e.borrow_mut().clear());
    let mut r = rig(224, 0);
    for &(name, frames, channels) in files {
        add_file(name, frames, channels);
    }
    let handle = r.open(5);
    for (i, &(name, ..)) in files.iter().enumerate() {
        r.set(handle, i as u32, name);
    }
    r.run(400);
    let tokens = (0..files.len() as u32)
        .map(|i| r.token(handle, i))
        .collect();
    let Rig {
        core,
        table,
        pool,
        overviews,
    } = r;
    let mut s = Box::new(samples(table));
    s.storage = AnyStorage::Store(pool);
    // what the loads fed
    s.overviews = *overviews;
    Store {
        core,
        s,
        handle,
        tokens,
    }
}

impl Store {
    /// One call of `dk_sample_pool_peaks_window`: the answer and the columns it copied.
    fn window(
        &mut self,
        index: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
    ) -> (i32, Vec<[i16; 2]>) {
        let mut out = std::vec![[0i16; 2]; columns as usize];
        let ask = WindowAsk::new(
            Entry::new(self.handle, index, token),
            first,
            frames,
            columns,
        );
        // SAFETY: the buffer is a local
        let answer = unsafe { Answer::new(out.as_mut_ptr().cast(), columns * 4) };
        let rc = self.s.peaks_window(&self.core, ask, answer);
        (rc, out)
    }

    /// One call of `dk_sample_pool_peaks`: the answer and the bins it copied.
    fn overview(&mut self, index: u32, token: u32) -> (i32, Vec<[i16; 2]>) {
        let mut out = std::vec![[0i16; 2]; 512];
        let entry = Entry::new(self.handle, index, token);
        // SAFETY: the buffer is a local
        let answer = unsafe { Answer::new(out.as_mut_ptr().cast(), 2048) };
        let rc = self.s.peaks(&self.core, entry, answer);
        out.truncate(rc.max(0) as usize);
        (rc, out)
    }

    /// Pump until the overview is there; the steps taken.
    fn until_overview(&mut self, index: u32, token: u32) -> (Vec<[i16; 2]>, u32) {
        for steps in 0..400 {
            let (rc, bins) = self.overview(index, token);
            if rc > 0 {
                return (bins, steps);
            }
            assert_eq!(rc, dkrt_sdk::E_CHANGED, "not ready is E_CHANGED");
            self.pump();
        }
        panic!("the overview never came");
    }

    /// One pass of the job task and the events the ends of jobs made, applied as the owner does.
    fn pump(&mut self) {
        unsafe { self.core.job_pump() };
        let events: Vec<PoolEvent> = ENDED.with(|e| e.borrow_mut().drain(..).collect());
        for event in events {
            assert_eq!(event, PoolEvent::PeakDone);
            self.s.peak_done(&self.core);
        }
    }

    /// Pump until the call answers something but 0 (pending); the steps taken.
    fn until_answered(
        &mut self,
        index: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
    ) -> (i32, Vec<[i16; 2]>, u32) {
        for steps in 0..200 {
            let (rc, out) = self.window(index, token, first, frames, columns);
            if rc != 0 {
                return (rc, out, steps);
            }
            self.pump();
        }
        panic!("the window never answered");
    }

    /// One UI pass of the owner's storage (a request of a module, a clear or a reload takes effect).
    fn tick(&mut self, times: u32) {
        for _ in 0..times {
            self.s
                .tick(&self.core, dkrt_abi::service::tick_phase::EARLY);
        }
    }
}

fn pcm_of(frames: u32, channels: u32, first: u32, count: u32) -> Vec<u8> {
    let stride = 2 * channels as usize;
    let at = 64 + first as usize * stride;
    native(frames, channels)[at..at + count as usize * stride].to_vec()
}

#[test]
fn a_store_entry_gets_its_window_from_the_worker_task_in_steps() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let (rc, columns, steps) = f.until_answered(0, f.tokens[0], 8000, 8000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(8000, 95, 2, &pcm_of(40000, 2, 8000, 8000)));
    assert!(steps >= 1);
    // a whole file of 160 kB takes three steps of at most 64 kB
    let reads_before = HOST.with(|h| h.borrow().reads.len());
    let (rc, columns, steps) = f.until_answered(0, f.tokens[0], 0, 40000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(40000, 95, 2, &pcm_of(40000, 2, 0, 40000)));
    assert!(
        steps >= 4,
        "three steps of at most 64 kB, then the end of the job: {steps}"
    );
    assert!(HOST.with(|h| h.borrow().reads.len()) > reads_before);
}

#[test]
fn a_newer_request_cancels_the_window_in_flight_and_only_the_newer_is_shown() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    assert_eq!(f.window(0, f.tokens[0], 0, 40000, 95).0, 0);
    f.pump();
    // zoomed again before the first window ended: the old job is cancelled, never shown
    assert_eq!(f.window(0, f.tokens[0], 1000, 5000, 95).0, 0);
    let (rc, columns, _) = f.until_answered(0, f.tokens[0], 1000, 5000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(5000, 95, 2, &pcm_of(40000, 2, 1000, 5000)));
    assert_eq!(f.core.jobs_queued(), 0, "no job of the old window is left");
}

#[test]
fn a_reloaded_entry_never_shows_the_columns_of_the_old_file() {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 30000, 2)]);
    let old = f.tokens[0];
    assert_eq!(f.window(0, old, 0, 40000, 95).0, 0);
    f.pump();
    // the entry is loaded again with another file (a new token) while the window is in flight
    let path = b"b.nat\0";
    assert_eq!(
        unsafe { crate::pool::table::pool_set(f.s.table, &f.core, f.handle, 0, path.as_ptr()) },
        0
    );
    f.tick(400);
    let new = {
        let mut out = [0u8; 16];
        assert_eq!(
            unsafe {
                crate::pool::table::pool_info(f.s.table, &f.core, f.handle, 0, out.as_mut_ptr())
            },
            0
        );
        u32::from_be_bytes([out[12], out[13], out[14], out[15]])
    };
    assert_ne!(new, old);
    for _ in 0..20 {
        f.pump();
    }
    assert_eq!(
        f.window(0, old, 0, 40000, 95).0,
        dkrt_sdk::E_CHANGED,
        "the old token has no window"
    );
    let (rc, columns, _) = f.until_answered(0, new, 0, 30000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(30000, 95, 2, &pcm_of(30000, 2, 0, 30000)));
}

#[test]
fn clearing_the_entry_drops_the_window_in_flight() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    f.pump();
    assert_eq!(pool_clear(f.s.table, &f.core, f.handle, 0), 0);
    f.tick(10);
    for _ in 0..20 {
        f.pump();
    }
    let (rc, _) = f.window(0, token, 0, 40000, 95);
    assert!(rc < 0, "an entry that holds no sample has no window: {rc}");
    assert_eq!(f.core.jobs_queued(), 0);
}

/// The module leaves while its job runs and a newer question waits: the job is stopped at its next pass, and nothing starts after it.
#[test]
fn a_module_that_leaves_stops_its_window_and_the_slot_gives_none_to_the_next() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    f.pump();
    assert_eq!(f.window(0, token, 0, 20000, 95).0, 0);
    assert_eq!(f.core.jobs_queued(), 1, "the first job runs");
    Provider::detach(&mut *f.s, &f.core, dkrt_abi::provider::ConsumerId::new(5));
    f.pump();
    assert_eq!(
        f.core.jobs_queued(),
        0,
        "stopped, and no job for the newer question"
    );
    let (rc, _) = f.window(0, token, 0, 40000, 95);
    assert!(rc < 0, "the module's pool is closed: {rc}");
}

/// One question and no newer one: the module leaves while its job runs.
#[test]
fn a_detach_cancels_the_running_job_and_the_next_module_of_the_slot_gets_none_of_it() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    assert_eq!(f.window(0, f.tokens[0], 0, 40000, 95).0, 0);
    f.pump();
    assert_eq!(f.core.jobs_queued(), 1, "the job runs");
    Provider::detach(&mut *f.s, &f.core, dkrt_abi::provider::ConsumerId::new(5));
    assert!(told_to_cancel(&f.core));
    f.pump();
    assert_eq!(f.core.jobs_queued(), 0, "the job has ended");
    // the store clears the entries of the module that left, then the next module takes its slot
    f.tick(10);
    f.core.source.set(6);
    let handle = f.s.open_first(&f.core);
    assert_eq!(handle, f.handle as i32, "the same client slot");
    let path = b"a.nat\0";
    assert_eq!(
        // SAFETY: NUL-terminated
        unsafe { crate::pool::table::pool_set(f.s.table, &f.core, f.handle, 0, path.as_ptr()) },
        0
    );
    f.tick(400);
    let mut info = [0u8; 16];
    assert_eq!(
        // SAFETY: 16 bytes
        unsafe {
            crate::pool::table::pool_info(f.s.table, &f.core, f.handle, 0, info.as_mut_ptr())
        },
        0
    );
    let token = u32::from_be_bytes([info[12], info[13], info[14], info[15]]);
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0, "not the old columns");
    assert_eq!(f.core.jobs_queued(), 1, "a job of its own");
}

#[test]
fn a_read_error_is_the_answer_until_the_request_changes() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    HOST.with(|h| h.borrow_mut().fail_from_sector = Some(100));
    let (rc, _, _) = f.until_answered(0, token, 0, 40000, 95);
    assert_eq!(rc, dkrt_sdk::E_READ);
    let reads = HOST.with(|h| h.borrow().reads.len());
    assert_eq!(f.window(0, token, 0, 40000, 95).0, dkrt_sdk::E_READ);
    assert_eq!(
        HOST.with(|h| h.borrow().reads.len()),
        reads,
        "a failed window is not tried again"
    );
    // another window of the same sample is a new request and reads again
    HOST.with(|h| h.borrow_mut().fail_from_sector = None);
    let (rc, columns, _) = f.until_answered(0, token, 0, 20000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(20000, 95, 2, &pcm_of(40000, 2, 0, 20000)));
}

/// The overview the way a load feeds it: bins of `ceil(frames / 512)` frames, both channels, zero included.
fn bins_of(frames: u32, channels: u32) -> Vec<[i16; 2]> {
    let width = frames.div_ceil(512) as usize;
    let mut bins = std::vec![[0i16; 2]; (frames as usize).div_ceil(width)];
    for (f, frame) in pcm_of(frames, channels, 0, frames)
        .chunks_exact(2 * channels as usize)
        .enumerate()
    {
        for v in frame.as_chunks::<2>().0 {
            crate::extrema::widen(&mut bins[f / width], i16::from_be_bytes(*v));
        }
    }
    bins
}

#[test]
fn the_overview_of_another_entry_is_counted_by_the_worker_task_from_its_file() {
    let mut f = store(&[("a.nat", 20000, 2), ("b.nat", 700, 1)]);
    // entry 1 was loaded last: its overview is there at once
    let (rc, bins) = f.overview(1, f.tokens[1]);
    assert_eq!((rc, bins), (350, bins_of(700, 1)));
    // entry 0 is not: not ready, the job runs in steps in the worker task, no store call of the UI task
    let reads = HOST.with(|h| h.borrow().reads.len());
    assert_eq!(f.overview(0, f.tokens[0]).0, dkrt_sdk::E_CHANGED);
    assert_eq!(
        HOST.with(|h| h.borrow().reads.len()),
        reads,
        "asking reads nothing"
    );
    let (bins, steps) = f.until_overview(0, f.tokens[0]);
    assert_eq!(bins, bins_of(20000, 2));
    assert!(steps >= 2, "{steps}");
    // the overview is now entry 0's; entry 1 asks again and is counted again
    assert_eq!(f.overview(1, f.tokens[1]).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.until_overview(1, f.tokens[1]).0, bins_of(700, 1));
    // a stale token is refused and nothing is counted
    assert_eq!(f.overview(0, 99).0, dkrt_sdk::E_CHANGED);
    assert_eq!(f.core.jobs_queued(), 0);
}

#[test]
fn a_window_waits_for_the_overview_in_flight_and_is_then_counted() {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1)]);
    let token = f.tokens[0];
    assert_eq!(f.overview(0, token).0, dkrt_sdk::E_CHANGED);
    f.pump();
    // a window is asked while the overview job runs: it does not cancel it
    assert_eq!(f.window(0, token, 0, 5000, 95).0, 0);
    let (bins, _) = f.until_overview(0, token);
    assert_eq!(bins, bins_of(40000, 2));
    let (rc, columns, _) = f.until_answered(0, token, 0, 5000, 95);
    assert_eq!(rc, 95);
    assert_eq!(columns, brute(5000, 95, 2, &pcm_of(40000, 2, 0, 5000)));
}

#[test]
fn an_overview_asked_while_a_window_runs_waits_and_is_not_asked_for_again_once_in() {
    let mut f = store(&[("a.nat", 40000, 2), ("b.nat", 700, 1)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 5000, 95).0, 0);
    // the view asks for both on every draw until each is in
    for _ in 0..400 {
        let (rc, _) = f.window(0, token, 0, 5000, 95);
        let (oc, _) = f.overview(0, token);
        if rc > 0 && oc > 0 {
            break;
        }
        f.pump();
    }
    assert!(f.overview(0, token).0 > 0);
    assert_eq!(f.core.jobs_queued(), 0, "nothing keeps counting");
    let reads = HOST.with(|h| h.borrow().reads.len());
    assert!(f.overview(0, token).0 > 0);
    assert_eq!(HOST.with(|h| h.borrow().reads.len()), reads);
}

#[test]
fn a_file_replaced_by_another_of_the_same_length_gives_no_columns() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    // the file at the path is another one now (another content hash), of the same length
    HOST.with(|h| h.borrow_mut().hash = 0xdead_beef);
    let (rc, _, _) = f.until_answered(0, token, 0, 40000, 95);
    assert_eq!(rc, dkrt_sdk::E_CHANGED);
}

#[test]
fn a_load_makes_progress_while_a_window_is_counted() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    add_file("b.nat", 30000, 2);
    assert_eq!(
        unsafe {
            crate::pool::table::pool_add(f.s.table, &f.core, f.handle, c"b.nat".as_ptr().cast())
        },
        1
    );
    let mut answered = None;
    for _ in 0..600 {
        let (rc, _) = f.window(0, token, 0, 40000, 95);
        if rc > 0 && answered.is_none() {
            answered = Some(());
        }
        f.pump();
        f.tick(1);
        if answered.is_some()
            && pool_status(f.s.table, &f.core, f.handle, 1) == dkrt_sdk::sample_tracks::READY
        {
            return;
        }
    }
    panic!("the load or the window did not finish");
}

// ---- the order in which a call is refused -----------------------------------------------------------------------------------------

/// Where the columns of a refused call would go.
#[derive(Clone, Copy)]
enum Out {
    Null,
    Odd,
    Good,
}

/// Each row has more than one thing wrong: the answer says which one is checked first.
#[test]
fn a_window_call_checks_the_entry_then_the_arguments_then_the_range() {
    let mut f = store(&[("a.nat", 1000, 2)]);
    let (h, t) = (f.handle, f.tokens[0]);
    let mut buf = [0i16; 400];
    let mut ask = |s: &mut Store, handle, token, first, frames, columns, out, capacity| {
        let p = buf.as_mut_ptr().cast::<u8>();
        let p = match out {
            Out::Null => core::ptr::null_mut(),
            Out::Odd => unsafe { p.add(1) },
            Out::Good => p,
        };
        let entry = Entry::new(handle, 0, token);
        s.refusal(WindowAsk::new(entry, first, frames, columns), p, capacity)
    };
    use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE};
    let rows = [
        (
            "handle before buffer",
            9,
            t,
            0,
            10,
            4,
            Out::Null,
            0,
            E_NOT_FOUND,
        ),
        (
            "token before columns",
            h,
            t + 1,
            0,
            10,
            0,
            Out::Good,
            16,
            E_CHANGED,
        ),
        (
            "columns 0 before range",
            h,
            t,
            999,
            10,
            0,
            Out::Good,
            16,
            E_CONTRACT,
        ),
        (
            "columns 129 before range",
            h,
            t,
            999,
            10,
            129,
            Out::Good,
            800,
            E_CONTRACT,
        ),
        (
            "no frames before range",
            h,
            t,
            2000,
            0,
            4,
            Out::Good,
            16,
            E_CONTRACT,
        ),
        (
            "null before range",
            h,
            t,
            999,
            10,
            4,
            Out::Null,
            16,
            E_CONTRACT,
        ),
        (
            "odd before range",
            h,
            t,
            999,
            10,
            4,
            Out::Odd,
            16,
            E_CONTRACT,
        ),
        (
            "short before range",
            h,
            t,
            999,
            10,
            4,
            Out::Good,
            15,
            E_CONTRACT,
        ),
        ("range", h, t, 999, 10, 4, Out::Good, 16, E_RANGE),
        ("accepted", h, t, 990, 10, 4, Out::Good, 16, 0),
    ];
    for (name, handle, token, first, frames, columns, out, capacity, want) in rows {
        let got = ask(&mut f, handle, token, first, frames, columns, out, capacity);
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn an_overview_call_checks_the_entry_then_whether_it_is_counted_then_the_buffer() {
    use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
    let mut f = store(&[("a.nat", 1000, 2), ("b.nat", 1000, 2)]);
    let (h, t) = (f.handle, f.tokens[0]);
    let null = core::ptr::null_mut();
    assert_eq!(
        f.refusal_overview(9, 0, t, null, 0),
        E_NOT_FOUND,
        "handle first"
    );
    assert_eq!(
        f.refusal_overview(h, 0, t + 1, null, 0),
        E_CHANGED,
        "then the token"
    );
    assert_eq!(
        f.refusal_overview(h, 0, t, null, 0),
        E_CHANGED,
        "not counted before the buffer"
    );
    f.until_overview(0, t);
    assert_eq!(f.refusal_overview(h, 0, t, null, 2048), E_CONTRACT, "null");
    let mut buf = [0i16; 1024];
    let p = buf.as_mut_ptr().cast::<u8>();
    assert_eq!(f.refusal_overview(h, 0, t, p, 3), E_CONTRACT, "short");
    // the store's copy is by bytes: an odd address is taken
    assert!(f.refusal_overview(h, 0, t, unsafe { p.add(1) }, 2000) > 0);
}

/// On the file storage: the handle before the adapter, and both before the buffer.
#[test]
fn a_file_storage_checks_the_handle_then_the_adapter_or_the_buffer() {
    use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(samples(t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    let mut store = Store {
        core,
        s,
        handle: 1,
        tokens: Vec::new(),
    };
    let null = core::ptr::null_mut();
    let ask = |handle| WindowAsk::new(Entry::new(handle, 0, 1), 0, 10, 0);
    assert_eq!(store.refusal(ask(9), null, 0), E_NOT_FOUND);
    assert_eq!(store.refusal(ask(1), null, 0), E_CONTRACT, "no adapter");
    assert_eq!(store.refusal_overview(9, 0, 1, null, 0), E_NOT_FOUND);
    assert_eq!(store.refusal_overview(1, 0, 1, null, 0), E_CONTRACT);
    store.s.storage = stock(Some(crate::pool::refusing()));
    // with an adapter the empty entry is named before the columns
    assert_eq!(store.refusal(ask(1), null, 0), E_NOT_FOUND);
}

impl Store {
    fn refusal(&mut self, ask: WindowAsk, out: *mut u8, capacity: u32) -> i32 {
        // SAFETY: the caller gives null or a buffer of that size
        let answer = unsafe { Answer::new(out, capacity) };
        self.s.peaks_window(&self.core, ask, answer)
    }

    fn refusal_overview(
        &mut self,
        handle: u32,
        index: u32,
        token: u32,
        out: *mut u8,
        capacity: u32,
    ) -> i32 {
        // SAFETY: as above
        let answer = unsafe { Answer::new(out, capacity) };
        self.s
            .peaks(&self.core, Entry::new(handle, index, token), answer)
    }
}

// ---- work in flight keeps the service ---------------------------------------------------------------------------------------------

std::thread_local! {
    /// What a late adapter holds of its one load: where it will write, and the request.
    static LATE: core::cell::Cell<(*mut Handle, u32)> = const { core::cell::Cell::new((core::ptr::null_mut(), 0)) };
}

/// An adapter that only queues: the worker of a device writes `out` later.
unsafe extern "C" fn late_load(
    req: u32,
    _: *const dkrt_sdk::sample_tracks::FileId,
    _: *const u8,
    out: *mut Handle,
) -> i32 {
    LATE.with(|l| l.set((out, req)));
    1
}
unsafe extern "C" fn good(_: *const Handle) -> i32 {
    0
}
unsafe extern "C" fn room() -> u32 {
    1 << 20
}

/// The worker ends: it writes the handle it was given. The request it answers.
fn finish_late() -> u32 {
    let (out, req) = LATE.with(|l| l.get());
    // SAFETY: the owner stays while the load is outstanding, which the test asserts before this
    unsafe {
        *out = Handle {
            id: 1,
            token: 1,
            base_l: 0x1000,
            base_r: 0,
            frames: 100,
            rate: 48000,
            channels: 1,
        }
    };
    req
}

fn can_stop(s: &Sut, core: &FakeCore) -> Result<(), i32> {
    Provider::<FakeCore>::can_stop(s, core)
}

#[test]
fn the_service_stays_while_the_adapter_may_still_write_and_is_usable_after() {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::DT2.id;
    let file = native(100, 1);
    core.host
        .storage
        .add_file(dkrt_sdk::files::SAMPLES, b"SND/A", &file, 0, [0; 32]);
    let t = table();
    PoolTable::reset(t, &core, true);
    let mut s = Box::new(samples(t));
    s.storage = stock(Some(crate::pool::PoolFns {
        load: late_load,
        check: good,
        free_frames: room,
        ..crate::pool::refusing()
    }));
    let load = |s: &mut Sut, core: &FakeCore, module: usize| {
        LATE.with(|l| l.set((core::ptr::null_mut(), 0)));
        assert!(s.tracks.reserve(core, t, module, 1, 0x1000, 0x2000));
        // SAFETY: NUL-terminated
        unsafe { crate::pool::table::pool_set(t, core, 1, 0, c"SND/A".as_ptr().cast()) };
        for _ in 0..10 {
            Ticker::<FakeCore>::tick(s, core, tick_phase::EARLY);
        }
        assert!(!LATE.with(|l| l.get()).0.is_null(), "the load is queued");
    };
    assert_eq!(can_stop(&s, &core), Ok(()));
    load(&mut s, &core, 4);
    assert_eq!(can_stop(&s, &core), Err(E_BUSY));
    // a module may go all the same: its detach is what cancels the load
    assert_eq!(Provider::<FakeCore>::can_detach(&*s, &core), Ok(()));
    // the module goes: the load is only told to cancel
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    assert_eq!(can_stop(&s, &core), Err(E_BUSY));
    // a reset of the stock pool drops the entry, not the adapter's pointer to it
    s.pool_lost(&core);
    assert_eq!(can_stop(&s, &core), Err(E_BUSY));
    let req = finish_late();
    s.pool_done(req, E_LOST);
    Ticker::<FakeCore>::tick(&mut *s, &core, tick_phase::EARLY);
    assert_eq!(can_stop(&s, &core), Ok(()), "it may leave now");
    // or it stays in use: the next module loads and is served
    load(&mut s, &core, 5);
    let req = finish_late();
    s.pool_done(req, 0);
    // its DSP image is in, so the table writes go out
    DspPart::<FakeCore>::loaded(&mut *s, &core, 5);
    for _ in 0..50 {
        Ticker::<FakeCore>::tick(&mut *s, &core, tick_phase::EARLY);
        // SAFETY: the fake's link over its own memory
        unsafe { core.link.borrow_mut().pump() };
    }
    assert_eq!(pool_status(t, &core, 1, 0), READY);
    assert_eq!(can_stop(&s, &core), Ok(()));
}

#[test]
fn a_store_load_keeps_the_service_until_its_lease_and_entries_are_given_back() {
    let mut r = rig(224, 0);
    add_file("A", 1000, 1);
    know_no_owner();
    let handle = r.open(5);
    r.set(handle, 0, "A");
    r.run(3);
    assert_eq!(leases(), 1, "the load holds its file");
    let Rig {
        core, table, pool, ..
    } = r;
    let mut s = Box::new(samples(table));
    s.storage = AnyStorage::Store(pool);
    assert_eq!(can_stop(&s, &core), Err(E_BUSY));
    Provider::<FakeCore>::detach(&mut *s, &core, ConsumerId::new(5));
    for _ in 0..5 {
        Ticker::<FakeCore>::tick(&mut *s, &core, tick_phase::EARLY);
    }
    assert_eq!(leases(), 0);
    assert_eq!(can_stop(&s, &core), Ok(()));
}

use super::*;
use crate::events::PoolEvent;
use crate::extrema::tests::brute;
use crate::store_pool::tests::{add_file, native, rig, Rig, HOST};
use crate::table::{pool_clear, PoolTable};
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::cell::RefCell;
use std::vec::Vec;

fn table() -> &'static PoolCell {
    Box::leak(Box::new(PoolCell::new(PoolTable::new())))
}

#[test]
fn an_image_without_a_dsp_needs_the_peer_and_reader_tables() {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::ALL
        .iter()
        .find(|p| dkrt_abi::dsp_kind::DspKind::of(p.id) == dkrt_abi::dsp_kind::DspKind::Peer)
        .unwrap()
        .id;
    let mut owner = Samples::new(Pool::none(), table());
    assert_eq!(owner.start_backing(&core), Err(dkrt_sdk::E_CONTRACT));
}

#[test]
fn a_release_stops_the_peak_window_of_the_freed_client_only() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(Samples::new(Pool::none(), t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    assert!(s.tracks.reserve(&core, t, 5, 1, 0x3000, 0x4000));
    s.peaks.set_pending(0);
    s.peaks.set_pending(1);
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    assert!(
        s.peaks.abandoned(0),
        "the window of the freed client is stopped"
    );
    assert!(!s.peaks.abandoned(1), "the other module keeps its window");
}

#[test]
fn a_release_stops_the_window_of_every_client_slot_of_the_module() {
    let core = FakeCore::new();
    let t = table();
    let mut s = Box::new(Samples::new(Pool::none(), t));
    assert!(s.tracks.reserve(&core, t, 4, 1, 0x1000, 0x2000));
    assert!(s.tracks.reserve(&core, t, 4, 2, 0x3000, 0x4000));
    s.peaks.set_pending(0);
    s.peaks.set_pending(1);
    DspPart::<FakeCore>::release(&mut *s, &core, 4);
    assert!(s.peaks.abandoned(0) && s.peaks.abandoned(1));
}

// ---- the peak windows of a SampleStore backing -------------------------------------------------------------------------------------

std::thread_local! {
    /// The `PeakDone` events the job-end entry made, for the test to apply as the owner would.
    static ENDED: RefCell<Vec<PoolEvent>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn done(ctx: *mut u8, status: i32) {
    let event = crate::peakwin::PeakJob::end(ctx, status);
    ENDED.with(|e| e.borrow_mut().push(event));
}

/// A service over a store with `files` loaded into entries 0, 1, ... of the module with consumer id 5.
struct Store {
    core: FakeCore,
    s: Box<Samples>,
    jobs: Box<PeakJobs>,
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
        core, table, pool, ..
    } = r;
    Store {
        core,
        s: Box::new(Samples::with_store(pool, table)),
        jobs: Box::new(PeakJobs::new()),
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
        let rc = unsafe {
            self.s.peaks_window(
                &self.core,
                &self.jobs,
                done,
                self.handle,
                index,
                token,
                first,
                frames,
                columns,
                out.as_mut_ptr().cast(),
                columns * 4,
            )
        };
        (rc, out)
    }

    /// One pass of the job task and the events the ends of jobs made, applied as the owner does.
    fn pump(&mut self) {
        unsafe { self.core.job_pump() };
        let events: Vec<PoolEvent> = ENDED.with(|e| e.borrow_mut().drain(..).collect());
        for event in events {
            let PoolEvent::PeakDone { job } = event else {
                panic!("a peak-window end is a PeakDone");
            };
            self.s.peak_done(&self.core, unsafe { &*job });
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

    /// One UI pass of the owner's backing (a request of a module, a clear or a reload takes effect).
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
        unsafe { crate::table::pool_set(f.s.table, &f.core, f.handle, 0, path.as_ptr()) },
        0
    );
    f.tick(400);
    let new = {
        let mut out = [0u8; 16];
        assert_eq!(
            unsafe { crate::table::pool_info(f.s.table, &f.core, f.handle, 0, out.as_mut_ptr()) },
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

#[test]
fn a_module_that_leaves_stops_its_window_and_the_slot_gives_none_to_the_next() {
    let mut f = store(&[("a.nat", 40000, 2)]);
    let token = f.tokens[0];
    assert_eq!(f.window(0, token, 0, 40000, 95).0, 0);
    f.pump();
    f.s.backing.detach(&f.core, f.s.table, &mut f.s.peaks, 5);
    assert!(
        f.s.peaks.abandoned(f.handle as usize - 1),
        "the window of the freed client is stopped"
    );
    for _ in 0..20 {
        f.pump();
    }
    assert!(!f.s.peaks.abandoned(f.handle as usize - 1));
    assert_eq!(f.core.jobs_queued(), 0);
    let (rc, _) = f.window(0, token, 0, 40000, 95);
    assert!(rc < 0, "the module's pool is closed: {rc}");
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

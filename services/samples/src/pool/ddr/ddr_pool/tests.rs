use super::*;
use crate::pool::ddr::fakes::{self, FakeDsp};
use crate::pool::ddr::window::{window_step, Window};
use dkrt_abi::store_reader::Run;
use dkrt_sdk::E_CHANGED;
use dkrt_test_support::FakeCore;
use std::boxed::Box;

const BASE: u32 = 0x8053_1000;

struct Rig {
    core: FakeCore,
    dsp: FakeDsp,
    pool: DdrPool<FakeDsp>,
    loaded: &'static LoadedFiles,
}

fn rig() -> Rig {
    let job: &'static TransferJob<FakeDsp> = Box::leak(Box::new(TransferJob::new()));
    let loaded: &'static LoadedFiles = Box::leak(Box::new(LoadedFiles::new()));
    let dsp = FakeDsp::armed();
    job.connect(dsp.clone());
    Rig {
        core: FakeCore::new(),
        dsp,
        pool: DdrPool::new(BASE, fakes::PAGES * 4096, fakes::reader(), job, loaded).unwrap(),
        loaded,
    }
}

fn id(seed: u8) -> FileId {
    FileId {
        size: 100,
        flags: ID_HASH_VALID,
        hash_kind: 1,
        hash: [seed; 32],
        ..FileId::empty()
    }
}

impl Rig {
    fn load(&mut self, req: u32, seed: u8, path: &'static CStr) -> (i32, Box<Handle>) {
        let mut out = Box::new(Handle::default());
        // SAFETY: the box outlives the request
        let r = unsafe { self.pool.load(req, &id(seed), path, &mut *out) };
        (r, out)
    }

    /// UI passes and worker steps until `n` loads are reported.
    fn run(&mut self, n: usize) -> std::vec::Vec<Done> {
        let mut out = std::vec![];
        for _ in 0..20 {
            while let Some(done) = self.pool.tick(&self.core) {
                out.push(done);
            }
            if out.len() >= n {
                break;
            }
            // SAFETY: the jobs of this core are the pool's
            unsafe { self.core.job_pump() };
        }
        out
    }
}

fn done(req: u32, result: i32) -> Done {
    Done { req, result }
}

#[test]
fn a_load_is_queued_sent_and_reported_once_with_its_handle() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let (code, out) = r.load(1, 1, c"a");
    assert_eq!((code, fakes::leases()), (QUEUED, 1));
    assert_eq!(r.run(1), [done(1, 0)]);
    assert_eq!(fakes::leases(), 0);
    assert_eq!(
        (out.base_l, out.base_r, out.frames, out.channels),
        (0x1014_c400, 0x1014_cc00, 3000, 2)
    );
    assert_eq!(r.pool.check(&out), 0);
    assert_eq!(r.dsp.receiver().count, 4);
    assert_eq!(r.pool.tick(&r.core), None);
}

#[test]
fn loads_run_one_at_a_time_in_order_of_arrival() {
    for name in ["a", "b", "c"] {
        fakes::put(name, fakes::file(2, 100, 1));
    }
    let mut r = rig();
    let outs = [r.load(1, 1, c"a"), r.load(2, 2, c"b"), r.load(3, 3, c"c")];
    assert_eq!(r.run(3), [done(1, 0), done(2, 0), done(3, 0)]);
    assert_eq!(
        r.dsp.receiver().tags,
        [0xd010_0000, 0xd020_0001, 0xd030_0002]
    );
    drop(outs);
}

#[test]
fn an_equal_file_is_loaded_at_once_with_no_page_ready_or_cached() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let (_, first) = r.load(1, 1, c"a");
    r.run(1);
    let (code, second) = r.load(2, 1, c"a");
    assert_eq!((code, second.base_l), (LOADED, first.base_l));
    r.pool.release(&first);
    assert_eq!(r.pool.check(&second), 0);
    r.pool.release(&second);
    assert_eq!(r.pool.check(&second), E_LOST);
    let (code, third) = r.load(3, 1, c"a");
    assert_eq!((code, r.pool.check(&third)), (LOADED, 0));
    assert_eq!(r.dsp.receiver().count, 4, "nothing was sent again");
}

#[test]
fn a_load_that_does_not_start_leaves_no_lease_and_no_block() {
    let mut r = rig();
    let all = r.pool.free_frames();
    assert_eq!(r.load(1, 1, c"nothing").0, E_NOT_FOUND);
    let mut bad = fakes::file(1, 100, 1);
    bad[1] = 2;
    fakes::put("bad", bad);
    assert_eq!(r.load(2, 2, c"bad").0, E_FORMAT);
    fakes::put("huge", fakes::file(1, fakes::PAGES * 2048 + 1, 1));
    assert_eq!(r.load(3, 3, c"huge").0, E_POOL);
    assert_eq!((fakes::leases(), r.pool.free_frames()), (0, all));
}

#[test]
fn a_failed_load_frees_its_block_and_the_next_one_works() {
    fakes::put("a", fakes::file(1, 3000, 2));
    fakes::put("b", fakes::file(2, 3000, 2));
    let mut r = rig();
    let all = r.pool.free_frames();
    r.dsp.receiver().reject = true;
    let _a = r.load(1, 1, c"a");
    assert_eq!(r.run(1), [done(1, E_FORMAT)]);
    assert_eq!((fakes::leases(), r.pool.free_frames()), (0, all));
    let _b = r.load(2, 2, c"b");
    assert_eq!(r.run(1), [done(2, 0)]);
    fakes::fail_read(fakes::reads() + 2); // its header, then its PCM
    let _c = r.load(3, 1, c"a");
    assert_eq!(r.run(1), [done(3, E_READ)]);
}

#[test]
fn a_dead_receiver_fails_that_load_and_refuses_the_later_ones() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    r.dsp.receiver().status = 3;
    let _a = r.load(1, 1, c"a");
    assert_eq!(r.run(1), [done(1, E_READ)]);
    assert_eq!(r.load(2, 2, c"a").0, E_READ);
}

#[test]
fn a_cancelled_load_is_reported_lost_before_or_after_it_started() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let all = r.pool.free_frames();
    let _a = r.load(1, 1, c"a");
    let _b = r.load(2, 2, c"a");
    r.pool.cancel(2); // not started
    assert_eq!(r.pool.tick(&r.core), None, "load 1 starts");
    r.pool.cancel(1); // its job has not run yet
    assert_eq!(r.run(2), [done(1, E_LOST), done(2, E_LOST)]);
    assert_eq!((fakes::leases(), r.pool.free_frames()), (0, all));
    assert_eq!(r.dsp.receiver().tags, [0u32; 0]);
}

#[test]
fn the_overview_has_the_extremes_of_both_channels_with_zero_in() {
    fakes::put("a", fakes::file(1, 1024, 2));
    let mut r = rig();
    let (_, out) = r.load(1, 1, c"a");
    r.run(1);
    let mut bytes = [0u8; 2048];
    assert_eq!(r.pool.peaks(&out, &mut bytes), 512);
    let column = |c: u32| {
        let frames = (2 * c..2 * c + 2).flat_map(|i| [0, 1].map(|ch| fakes::sample(1, i, ch)));
        frames.fold((0, 0), |(lo, hi): (i16, i16), v| (lo.min(v), hi.max(v)))
    };
    for c in [0, 1, 511] {
        let at = 4 * c as usize;
        let pair = (
            i16::from_ne_bytes([bytes[at], bytes[at + 1]]),
            i16::from_ne_bytes([bytes[at + 2], bytes[at + 3]]),
        );
        assert_eq!(pair, column(c));
    }
    assert_eq!(r.pool.peaks(&out, &mut bytes[..8]), E_CONTRACT);
}

#[test]
fn a_window_reads_the_file_the_block_came_from_and_refuses_another() {
    fakes::put("a", fakes::file(1, 40_000, 2));
    let mut r = rig();
    let (_, out) = r.load(1, 1, c"a");
    r.run(1);
    let mut pairs = [[0i16; 2]; 4];
    let mut cursor = 100;
    let mut run = Box::new(Run::zeroed());
    let files = fakes::reader();
    let mut step = |pairs: &mut [[i16; 2]], cursor: &mut u32| {
        let window = Window {
            first: 100,
            frames: 39_000,
            out: pairs,
            cursor,
        };
        window_step(&files, r.loaded, &out, c"a", window, &mut run)
    };
    // 16,384 stereo frames a step
    assert_eq!(
        [step(&mut pairs, &mut cursor), step(&mut pairs, &mut cursor)],
        [1, 1]
    );
    assert_eq!((step(&mut pairs, &mut cursor), cursor), (0, 39_100));
    let first = (100..100 + 9750).flat_map(|i| [0, 1].map(|c| fakes::sample(1, i, c)));
    assert_eq!(
        pairs[0],
        first.fold([0, 0], |p: [i16; 2], v| [p[0].min(v), p[1].max(v)])
    );
    fakes::put("a", fakes::file(1, 41_000, 2));
    cursor = 100;
    assert_eq!(step(&mut pairs, &mut cursor), E_CHANGED);
    assert_eq!(fakes::leases(), 0);
}

/// One window of `handle` over its first 1000 frames through `path`: the code of its only step.
fn window_of(r: &Rig, handle: &Handle, path: &CStr) -> i32 {
    let mut pairs = [[0i16; 2]; 4];
    let mut cursor = 0;
    let mut run = Box::new(Run::zeroed());
    let window = Window {
        first: 0,
        frames: 1000,
        out: &mut pairs,
        cursor: &mut cursor,
    };
    window_step(&fakes::reader(), r.loaded, handle, path, window, &mut run)
}

#[test]
fn a_cached_sample_that_is_selected_again_still_draws_its_windows() {
    fakes::put("a", fakes::file(1, 3000, 2));
    fakes::put("b", fakes::file(2, 3000, 2));
    let mut r = rig();
    let (_, first) = r.load(1, 1, c"a");
    r.run(1);
    r.pool.release(&first);
    let (_, b) = r.load(2, 2, c"b");
    r.run(1);
    r.pool.release(&b);
    let (code, again) = r.load(3, 1, c"a");
    assert_eq!(code, LOADED);
    assert_ne!(again.token, first.token);
    assert_eq!(window_of(&r, &again, c"a"), 0);
}

#[test]
fn a_window_of_an_equal_file_at_another_place_is_drawn() {
    fakes::put("a", fakes::file(1, 3000, 2));
    fakes::put("copy", fakes::file(1, 3000, 2));
    let mut r = rig();
    let (_, _first) = r.load(1, 1, c"a");
    r.run(1);
    let (code, copy) = r.load(2, 1, c"copy");
    assert_eq!(code, LOADED);
    assert_eq!(window_of(&r, &copy, c"copy"), 0);
}

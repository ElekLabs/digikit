use super::*;
use crate::pool::memory_storage::fakes;
use crate::pool::memory_storage::window::{window_step, Window};
use dkrt_abi::store_reader::Run;
use dkrt_sdk::sample_tracks::ID_HASH_VALID;
use dkrt_sdk::E_CHANGED;
use dkrt_sound_memory::FakeMemory;
use dkrt_test_support::FakeCore;
use std::boxed::Box;

/// Pages of the fake memory.
const PAGES: u32 = 256;

struct Rig {
    core: FakeCore,
    memory: FakeMemory<SampleSource>,
    pool: MemoryPool<FakeMemory<SampleSource>>,
    loaded: &'static LoadedFiles,
}

fn rig_of(pages: u32) -> Rig {
    let loaded: &'static LoadedFiles = Box::leak(Box::new(LoadedFiles::new()));
    let overviews: &'static EntryOverviews = Box::leak(Box::new(EntryOverviews::new()));
    let memory = FakeMemory::new(pages);
    Rig {
        core: FakeCore::new(),
        memory: memory.clone(),
        pool: MemoryPool::new(memory, fakes::reader(), loaded, overviews),
        loaded,
    }
}

fn rig() -> Rig {
    rig_of(PAGES)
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

    /// UI passes, each fill ending with `fault`, until no load is left: the loads reported.
    fn run_with(&mut self, fault: Option<Fault>) -> std::vec::Vec<Done> {
        let mut out = std::vec![];
        for _ in 0..20 {
            while let Some(done) = self.pool.tick(&self.core) {
                out.push(done);
            }
            self.memory.finish(fault);
        }
        out
    }

    fn run(&mut self) -> std::vec::Vec<Done> {
        self.run_with(None)
    }
}

fn done(req: u32, result: i32) -> Done {
    Done { req, result }
}

#[test]
fn a_load_is_queued_filled_and_reported_once_with_its_handle() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let (code, out) = r.load(1, 1, c"a");
    assert_eq!((code, fakes::leases()), (QUEUED, 1));
    assert_eq!(r.run(), [done(1, 0)]);
    assert_eq!(fakes::leases(), 0);
    assert_eq!(
        (out.base_l, out.base_r, out.frames, out.channels),
        (0x1014_c400, 0x1014_cc00, 3000, 2)
    );
    assert_eq!(r.pool.check(&out), 0);
    assert_eq!(r.pool.tick(&r.core), None);
}

#[test]
fn loads_are_reported_in_order_of_arrival() {
    for name in ["a", "b", "c"] {
        fakes::put(name, fakes::file(2, 100, 1));
    }
    let mut r = rig();
    let outs = [r.load(1, 1, c"a"), r.load(2, 2, c"b"), r.load(3, 3, c"c")];
    assert_eq!(r.run(), [done(1, 0), done(2, 0), done(3, 0)]);
    drop(outs);
}

#[test]
fn an_equal_file_is_loaded_at_once_with_no_region_ready_or_cached() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let (_, first) = r.load(1, 1, c"a");
    r.run();
    let (code, second) = r.load(2, 1, c"a");
    assert_eq!((code, second.base_l), (LOADED, first.base_l));
    r.pool.release(&first);
    assert_eq!(r.pool.check(&second), 0);
    r.pool.release(&second);
    assert_eq!(r.pool.check(&second), E_LOST);
    let (code, third) = r.load(3, 1, c"a");
    assert_eq!((code, r.pool.check(&third)), (LOADED, 0));
    assert_eq!(r.memory.held(), 1, "nothing was reserved again");
}

#[test]
fn a_load_that_does_not_start_leaves_no_lease_and_no_region() {
    let mut r = rig();
    assert_eq!(r.load(1, 1, c"nothing").0, E_NOT_FOUND);
    let mut bad = fakes::file(1, 100, 1);
    bad[1] = 2;
    fakes::put("bad", bad);
    assert_eq!(r.load(2, 2, c"bad").0, E_FORMAT);
    fakes::put("huge", fakes::file(1, PAGES * 2048 + 1, 1));
    assert_eq!(r.load(3, 3, c"huge").0, E_POOL);
    assert_eq!((fakes::leases(), r.memory.held()), (0, 0));
}

#[test]
fn a_full_memory_drops_cached_samples_the_first_released_first() {
    for name in ["a", "b", "c"] {
        fakes::put(name, fakes::file(1, 4 * 2048, 1));
    }
    let mut r = rig_of(8);
    let (_, a) = r.load(1, 1, c"a");
    let (_, b) = r.load(2, 2, c"b");
    r.run();
    assert_eq!(r.load(3, 3, c"c").0, E_POOL, "both are in use");
    assert_eq!(r.pool.free_frames(), 0);
    r.pool.release(&b);
    r.pool.release(&a);
    assert_eq!(r.pool.free_frames(), 8 * 2048);
    let (code, _c) = r.load(4, 3, c"c");
    assert_eq!(code, QUEUED);
    assert_eq!(
        r.load(5, 1, c"a").0,
        LOADED,
        "a was released after b, and stays"
    );
}

#[test]
fn a_failed_fill_frees_its_region_and_the_next_one_works() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let _a = r.load(1, 1, c"a");
    assert_eq!(r.run_with(Some(Fault::Rejected)), [done(1, E_FORMAT)]);
    assert_eq!((fakes::leases(), r.memory.held()), (0, 0));
    let _b = r.load(2, 2, c"a");
    assert_eq!(r.run_with(Some(Fault::Read)), [done(2, E_READ)]);
    let _c = r.load(3, 3, c"a");
    assert_eq!(r.run(), [done(3, 0)]);
}

#[test]
fn a_dead_receiver_fails_that_load_and_refuses_the_later_ones() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let _a = r.load(1, 1, c"a");
    assert_eq!(r.pool.tick(&r.core), None);
    assert!(r.memory.die());
    assert_eq!(r.pool.tick(&r.core), Some(done(1, E_READ)));
    assert_eq!(r.load(2, 2, c"a").0, E_READ);
}

#[test]
fn a_cancelled_load_is_reported_lost_before_or_after_its_fill_started() {
    fakes::put("a", fakes::file(1, 3000, 2));
    let mut r = rig();
    let _a = r.load(1, 1, c"a");
    let _b = r.load(2, 2, c"a");
    r.pool.cancel(2); // waiting
    assert_eq!(r.pool.tick(&r.core), Some(done(2, E_LOST)));
    r.pool.cancel(1); // filling
    assert_eq!(fakes::leases(), 1, "the memory still reads the file");
    assert_eq!(r.run(), [done(1, E_LOST)]);
    assert_eq!((fakes::leases(), r.memory.held()), (0, 0));
}

#[test]
fn the_overview_has_the_extremes_of_both_channels_with_zero_in() {
    fakes::put("a", fakes::file(1, 1024, 2));
    let mut r = rig();
    let (_, out) = r.load(1, 1, c"a");
    r.run();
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
fn a_window_reads_the_file_the_entry_came_from_and_refuses_another() {
    fakes::put("a", fakes::file(1, 40_000, 2));
    let mut r = rig();
    let (_, out) = r.load(1, 1, c"a");
    r.run();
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
    r.run();
    r.pool.release(&first);
    let (_, b) = r.load(2, 2, c"b");
    r.run();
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
    r.run();
    let (code, copy) = r.load(2, 1, c"copy");
    assert_eq!(code, LOADED);
    assert_eq!(window_of(&r, &copy, c"copy"), 0);
}

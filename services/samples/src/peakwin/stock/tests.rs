use super::super::tests::{test_done, test_hook, ENDED, HOOK_END};
use super::*;
use crate::events::PoolEvent;
use crate::pool::{refusing, Pool, PoolFns};
use crate::tracks::TrackCore;
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::vec::Vec;

/// Track 0's Sound points at slot 0x05; the slot holds a 1000-frame stereo load with token `SLOT_TOKEN`, or nothing while `EMPTY` is set.
const SLOT: u32 = 0x05;
const SLOT_TOKEN: u32 = 0x31;
std::thread_local! {
    static EMPTY: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

unsafe extern "C" fn track_slot(track: u32) -> i32 {
    if track == 0 {
        SLOT as i32
    } else {
        E_NOT_FOUND
    }
}

unsafe extern "C" fn describe_slot(slot: u32, out: *mut Handle) -> i32 {
    if slot != SLOT || EMPTY.with(|e| e.get()) {
        return E_NOT_FOUND;
    }
    *out = Handle {
        id: SLOT,
        token: SLOT_TOKEN,
        base_l: 0x1000,
        base_r: 0x2000,
        frames: 1000,
        rate: 48000,
        channels: 2,
    };
    0
}

fn pool(stock: bool) -> Pool {
    let mut fns = refusing();
    fns.window_step = Some(test_hook);
    if stock {
        fns.describe_slot = Some(describe_slot);
        fns.track_slot = Some(track_slot);
    }
    Pool::new(Some::<PoolFns>(fns))
}

struct Fixture {
    core: FakeCore,
    pool: Pool,
    pw: Box<PeakWindows>,
    jobs: Box<PeakJobs>,
}

fn fixture(stock: bool) -> Fixture {
    EMPTY.with(|e| e.set(false));
    HOOK_END.with(|e| e.set(0));
    ENDED.with(|e| e.borrow_mut().clear());
    Fixture {
        core: FakeCore::new(),
        pool: pool(stock),
        pw: Box::new(PeakWindows::new()),
        jobs: Box::new(PeakJobs::new()),
    }
}

impl Fixture {
    fn window(&mut self, track: u32, token: u32, out: &mut [u8; 16]) -> i32 {
        // SAFETY: `out` holds the 4 columns asked for; the adapter is the test's
        unsafe {
            self.pw.stock_window(
                &self.core,
                &self.jobs,
                test_done,
                &self.pool,
                track,
                token,
                0,
                1000,
                4,
                out.as_mut_ptr(),
                16,
            )
        }
    }

    /// The job task runs, then the ends are applied as the owner does.
    fn run(&mut self) {
        // SAFETY: the test's jobs are the cells of this fixture (the step that ends it, then the pass that calls its end)
        unsafe {
            self.core.job_pump();
            self.core.job_pump();
        }
        let events: Vec<PoolEvent> = ENDED.with(|e| e.borrow_mut().drain(..).collect());
        let tracks = Box::new(TrackCore::zeroed());
        for event in events {
            let PoolEvent::PeakDone { job } = event else {
                panic!("a peak-window end is a PeakDone");
            };
            // SAFETY: the pointer is a cell of this fixture
            self.pw.finish(&self.core, &tracks, unsafe { &*job }, Some(test_hook));
        }
    }
}

#[test]
fn the_window_of_a_track_slot_is_read_with_an_empty_path_and_copied_when_ready() {
    let mut f = fixture(true);
    let mut out = [0u8; 16];
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), 0);
    // the job carries no path (the adapter reads the slot's file by its key) and the slot with its token in the handle
    // SAFETY: the job has not run: the test reads the cell it wrote
    let (path0, id, token) = unsafe {
        let d = &*f.jobs.stock.data.get();
        (d.path[0], d.handle.id, d.handle.token)
    };
    assert_eq!((path0, id, token), (0, SLOT, SLOT_TOKEN));
    f.run();
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), 4);
    assert_eq!(&out[..2], &(-5i16).to_ne_bytes());
    assert_eq!(&out[2..4], &7i16.to_ne_bytes());
}

#[test]
fn another_token_an_empty_slot_or_no_stock_calls_are_refused() {
    let mut f = fixture(true);
    let mut out = [0u8; 16];
    assert_eq!(f.window(0, SLOT_TOKEN + 2, &mut out), E_NOT_FOUND);
    assert_eq!(f.window(1, SLOT_TOKEN, &mut out), E_NOT_FOUND);
    EMPTY.with(|e| e.set(true));
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), E_NOT_FOUND);
    let mut g = fixture(false);
    assert_eq!(g.window(0, SLOT_TOKEN, &mut out), E_CONTRACT);
}

#[test]
fn a_failed_read_is_kept_until_the_key_changes() {
    let mut f = fixture(true);
    HOOK_END.with(|e| e.set(-12));
    let mut out = [0u8; 16];
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), 0);
    f.run();
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), -12);
}

#[test]
fn the_stock_window_leaves_the_client_windows_alone() {
    let mut f = fixture(true);
    let mut out = [0u8; 16];
    f.window(0, SLOT_TOKEN, &mut out);
    f.run();
    assert!(f.pw.win.iter().all(|w| w.state == State::Idle));
    assert_eq!(f.pw.stock.state, State::Ready);
}

use super::super::PeakWindows;
use super::{stock_handle, STOCK_CLIENT};
use crate::events::PoolEvent;
use crate::peak_windows::job_link::JobLink;
use crate::peak_windows::{PeakJob, PeakJobs};
use crate::pool::window_source::WindowSource;
use crate::pool::{refusing, Pool, PoolFns};
use dkrt_sdk::sample_tracks::Handle;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND};
use dkrt_test_support::FakeCore;
use std::boxed::Box;
use std::cell::{Cell, RefCell};
use std::vec::Vec;

/// Track 0's Sound points at slot 0x05; the slot holds a 1000-frame stereo load with token `SLOT_TOKEN`, or nothing while `EMPTY` is set.
const SLOT: u32 = 0x05;
const SLOT_TOKEN: u32 = 0x31;
std::thread_local! {
    static EMPTY: Cell<bool> = const { Cell::new(false) };
    /// The `PeakDone` events the job-end entry made, for the test to apply as the owner would.
    static ENDED: RefCell<Vec<PoolEvent>> = const { RefCell::new(Vec::new()) };
    /// The test adapter: it fills two values and ends with `HOOK_END`.
    static HOOK_END: Cell<i32> = const { Cell::new(0) };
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

unsafe extern "C" fn test_hook(
    _h: *const Handle,
    _path: *const u8,
    first: u32,
    frames: u32,
    _columns: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    *out = -5;
    *out.add(1) = 7;
    *cursor = first + frames;
    HOOK_END.with(|e| e.get())
}

/// The job-end entry of the tests: the cell takes the end, and the event waits for the test to apply it.
unsafe extern "C" fn test_done(ctx: *mut u8, status: i32) {
    PeakJob::end(ctx, status);
    ENDED.with(|e| e.borrow_mut().push(PoolEvent::PeakDone));
}

fn pool(stock: bool) -> Pool {
    let mut fns = refusing();
    fns.window_step = test_hook;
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
}

fn fixture(stock: bool) -> Fixture {
    EMPTY.with(|e| e.set(false));
    HOOK_END.with(|e| e.set(0));
    ENDED.with(|e| e.borrow_mut().clear());
    let jobs: &'static PeakJobs = Box::leak(Box::new(PeakJobs::new()));
    Fixture {
        core: FakeCore::new(),
        pool: pool(stock),
        pw: Box::new(PeakWindows::new(JobLink::new(jobs, test_done))),
    }
}

impl Fixture {
    fn window(&mut self, track: u32, token: u32, out: &mut [u8; 16]) -> i32 {
        // SAFETY: `out` holds the 4 columns asked for; the adapter is the test's
        unsafe {
            self.pw.stock_window(
                &self.core,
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

    /// The job task runs, then the end is applied as the owner does.
    fn run(&mut self) {
        // SAFETY: the test's jobs are the cells of this fixture (the step that ends it, then the pass that calls its end)
        unsafe {
            self.core.job_pump();
            self.core.job_pump();
        }
        let events: Vec<PoolEvent> = ENDED.with(|e| e.borrow_mut().drain(..).collect());
        for _event in events {
            // SAFETY: the source is the test's; every entry is alive; no overview is delivered
            self.pw.finish(
                &self.core,
                Some(WindowSource::Adapter(test_hook)),
                |_, _, _| true,
                |_| {},
            );
        }
    }
}

#[test]
fn the_window_of_a_track_slot_is_read_with_an_empty_path_and_copied_when_ready() {
    let mut f = fixture(true);
    let mut out = [0u8; 16];
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), 0);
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
    // a failure other than E_BUSY (-12), which main treats as "store busy, ask again": -13 is kept as Failed
    HOOK_END.with(|e| e.set(-13));
    let mut out = [0u8; 16];
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), 0);
    f.run();
    assert_eq!(f.window(0, SLOT_TOKEN, &mut out), -13);
}

#[test]
fn the_stock_handle_comes_from_the_track_slot_and_describe_slot() {
    let f = fixture(true);
    // SAFETY: the adapter's calls
    let h = unsafe { stock_handle(&f.pool, 0) }.unwrap();
    assert_eq!((h.id, h.token, h.frames), (SLOT, SLOT_TOKEN, 1000));
    // track 1 has no stock slot (track_slot answers E_NOT_FOUND)
    assert!(unsafe { stock_handle(&f.pool, 1) }.is_err());
    // the stock client number is reserved (no client has it)
    assert_eq!(STOCK_CLIENT, 0x7fff_ffff);
}
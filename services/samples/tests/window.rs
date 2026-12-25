//! The waveform of an entry through the service file, from the call of a module to the columns: add an entry, ask for a window, run its job, take the columns, unload the
//! module and ask again. Once on the card backing, over a made-up sample-pool adapter, and once on a store backing, over a made-up SampleStore. The exports, the owner, the
//! tracks or the pools, the table writes and the job are the real ones; the runtime behind the imports is a `FakeCore`.
use dkrt_abi::dsp::Job;
use dkrt_abi::profiles::{DT2, ST};
use dkrt_abi::provider::{ConsumerId, DspPart, Provider, Ticker};
use dkrt_abi::service::{tick_phase, Claim};
use dkrt_sdk::sample_tracks::{FileId, Handle, READY};
use dkrt_sdk::{E_NOT_FOUND, OK};
use dkrt_svc_rt::ImportCore;
use dkrt_svc_samples::peak_windows::job_link::JobFile;
use dkrt_svc_samples::pool::table::{PoolTable, POOL_TABLE};
use dkrt_svc_samples::pool::{self, Pool};
use dkrt_test_support::address_map::AddressMap;
use dkrt_test_support::FakeCore;
use std::sync::atomic::Ordering::SeqCst;

// the service file's source, as the ColdFire build has it
#[path = "../dks/src/lib.rs"]
pub mod file;
use file::exports::{
    dk_sample_pool_add, dk_sample_pool_info, dk_sample_pool_open, dk_sample_pool_peaks_window,
    dk_sample_pool_status, File,
};
pub use file::{exports, redraw, Owner, DK_SVC_OWNER};

// the core imports (`dkc_*`) of the service file, as host functions (this test links no runtime)
#[path = "../../../runtime/core/test-support/stubs/core_imports.rs"]
mod stubs;

#[path = "support/store.rs"]
mod store;

/// The module that asks: record 4, so consumer id and `module_of` 5.
const RECORD: usize = 4;
const MODULE: u32 = RECORD as u32 + 1;
const FRAMES: u32 = 1000;

/// The sample: a ramp through zero, so the four columns of the whole file differ.
fn ramp() -> Vec<i16> {
    (0..FRAMES as i32).map(|i| (i - 500) as i16).collect()
}
/// Its four columns: each holds its extrema and zero.
const COLUMNS: [i16; 8] = [-500, 0, -250, 0, 0, 249, 0, 499];

/// The adapter's window step, for the ramp above (the made-up DSP memory has no PCM to read).
unsafe extern "C" fn window_step(
    _: *const Handle,
    _: *const u8,
    first: u32,
    frames: u32,
    columns: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    assert_eq!((first, frames, columns), (0, FRAMES, 4));
    for (i, value) in COLUMNS.iter().enumerate() {
        *out.add(i) = *value;
    }
    *cursor = first + frames;
    0
}

/// The adapter's load: done at once.
unsafe extern "C" fn load(_: u32, _: *const FileId, _: *const u8, out: *mut Handle) -> i32 {
    *out = Handle {
        id: 1,
        token: 7,
        base_l: 0x1000,
        base_r: 0x2000,
        frames: FRAMES,
        rate: 48000,
        channels: 1,
    };
    0
}
unsafe extern "C" fn check(_: *const Handle) -> i32 {
    0
}

unsafe extern "C" fn free_frames() -> u32 {
    1 << 20
}

/// Put `owner` in the file's cell, as `init` would (a host image names no adapter and no store).
fn serve(owner: Owner) {
    DK_SVC_OWNER
        .start(|slot| {
            slot.write(owner);
            Ok(())
        })
        .expect("start");
}

fn tick() {
    DK_SVC_OWNER
        .with(|s| Ticker::<ImportCore>::tick(s, &ImportCore, tick_phase::EARLY))
        .expect("the owner is live");
}

/// What the module does: open its pool, add the file and wait until it is READY. The handle and the token of the entry.
fn add_an_entry(core: &FakeCore) -> (*mut u8, u32) {
    let mut handle: *mut u8 = core::ptr::null_mut();
    // SAFETY: `handle` is writable; the path is NUL-terminated; the info buffer holds its 16 bytes
    unsafe {
        assert_eq!(
            dk_sample_pool_open(core::ptr::null_mut(), &mut handle),
            OK,
            "open"
        );
        assert_eq!(dk_sample_pool_add(handle, c"SND/A".as_ptr().cast()), 0);
        for _ in 0..50 {
            tick();
            core.link.borrow_mut().pump();
        }
        assert_eq!(dk_sample_pool_status(handle, 0), READY);
        let mut info = [0u8; 16];
        assert_eq!(dk_sample_pool_info(handle, 0, info.as_mut_ptr()), OK);
        (
            handle,
            u32::from_be_bytes([info[12], info[13], info[14], info[15]]),
        )
    }
}

/// One call of the window of the whole file in four columns.
fn ask(handle: *mut u8, token: u32, out: &mut [i16; 8]) -> i32 {
    // SAFETY: `out` holds its 16 bytes
    unsafe {
        dk_sample_pool_peaks_window(handle, 0, token, 0, FRAMES, 4, out.as_mut_ptr().cast(), 16)
    }
}

/// One pass of the file's own tick: how often it asked for a draw, which it does with the owner free.
fn redraws() -> u32 {
    // a second of block time since the call before
    static BLOCKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mut calls = 0;
    redraw::tick_with(BLOCKS.fetch_add(1500, SeqCst) + 1500, || {
        assert_eq!(DK_SVC_OWNER.with(|_| ()), Some(()), "the owner is free");
        calls += 1;
    });
    calls
}

/// Ask, run the job and take the columns.
fn columns(core: &FakeCore, handle: *mut u8, token: u32) -> [i16; 8] {
    let mut out = [0i16; 8];
    redraws(); // what the load changed
    assert_eq!(ask(handle, token, &mut out), 0, "pending");
    assert_eq!(core.jobs_queued(), 1);
    assert_eq!(redraws(), 0, "no draw for a pending window");
    for _ in 0..50 {
        // SAFETY: the job's cell is the file's static
        unsafe { core.job_pump() };
        if core.jobs_queued() == 0 {
            break;
        }
    }
    assert_eq!(redraws(), 1, "the window is there: draw again");
    assert_eq!(redraws(), 0, "once");
    assert_eq!(ask(handle, token, &mut out), 4);
    assert_eq!(redraws(), 0, "a ready window changes nothing");
    out
}

#[test]
fn a_window_of_the_card_backing_from_the_call_to_the_columns() {
    let _t = dkrt_test_support::contract::locked();
    let core = FakeCore::on_device(DT2.id);
    core.host.storage.add_file(
        dkrt_sdk::files::SAMPLES,
        b"SND/A",
        &store::native(&ramp()),
        0,
        [0; 32],
    );
    let _core = stubs::answer_with(&core);
    stubs::DEVICE.store(DT2.id, SeqCst);
    stubs::RUNNING.store(MODULE, SeqCst);
    let map = AddressMap::new();
    let _space = map.install();
    let adapter = pool::PoolFns {
        load,
        check,
        free_frames,
        window_step,
        ..pool::refusing()
    };
    PoolTable::reset(&POOL_TABLE, &ImportCore, true);
    serve(Owner::new(
        Pool::new(Some(adapter)),
        &POOL_TABLE,
        File::job_link(),
    ));
    // the loader gives the module its track table, and its DSP image is in
    let mut bank = [0u8; 32];
    for (i, w) in [2u32, 1, 0x100, 0x200].iter().enumerate() {
        bank[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    let mut job = Job::empty();
    job.bank = bank.as_ptr();
    let mut claim = Claim {
        rec: RECORD,
        job: &job,
        base: 0x1000,
        byte_shift: 0,
        state_at: 0,
    };
    DK_SVC_OWNER
        .with(|s| {
            DspPart::<ImportCore>::claim(s, &ImportCore, &mut claim);
            DspPart::<ImportCore>::loaded(s, &ImportCore, RECORD);
        })
        .expect("the owner is live");

    let (handle, token) = add_an_entry(&core);
    assert_eq!(columns(&core, handle, token), COLUMNS);

    DK_SVC_OWNER
        .with(|s| DspPart::<ImportCore>::release(s, &ImportCore, RECORD))
        .expect("the owner is live");
    assert_eq!(
        ask(handle, token, &mut [0; 8]),
        E_NOT_FOUND,
        "the module has no client any more"
    );
    assert_eq!(core.jobs_queued(), 0);
    file::dk_svc_stop();
    stubs::DEVICE.store(0, SeqCst);
    stubs::RUNNING.store(0, SeqCst);
}

#[test]
fn a_window_of_a_store_backing_from_the_call_to_the_columns() {
    let _t = dkrt_test_support::contract::locked();
    let core = FakeCore::on_device(ST.id);
    let _core = stubs::answer_with(&core);
    stubs::DEVICE.store(ST.id, SeqCst);
    stubs::RUNNING.store(MODULE, SeqCst);
    let map = AddressMap::new();
    let _space = map.install();
    let (sample_store, reader) = store::store();
    store::add_file("SND/A", &ramp());
    PoolTable::reset(&POOL_TABLE, &ImportCore, true);
    serve(Owner::on_store(
        sample_store,
        reader,
        &POOL_TABLE,
        File::job_link(),
    ));

    let (handle, token) = add_an_entry(&core);
    assert_eq!(columns(&core, handle, token), COLUMNS);

    DK_SVC_OWNER
        .with(|s| Provider::<ImportCore>::detach(s, &ImportCore, ConsumerId::new(MODULE as u8)))
        .expect("the owner is live");
    assert_eq!(
        ask(handle, token, &mut [0; 8]),
        E_NOT_FOUND,
        "the module's pool is closed"
    );
    assert_eq!(core.jobs_queued(), 0);
    file::dk_svc_stop();
    stubs::DEVICE.store(0, SeqCst);
    stubs::RUNNING.store(0, SeqCst);
}

//! The sample pool over the file's sound memory (`sound.rs`), as the owner takes it (`FileStorage`): its statics and the step of a peak
//! window on the worker task.
use crate::sound::{self, Sound};
use core::cell::UnsafeCell;
use core::ffi::CStr;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::store_reader::{Run, StoreReader};
use dkrt_sdk::sample_tracks::{FileId, Handle};
use dkrt_svc_samples::pool::file_storage::{Done, FileStorage, StepStorage};
use dkrt_svc_samples::pool::memory_storage::{
    window_step, EntryOverviews, LoadedFiles, MemoryPool, SampleSource, Window,
};
use dkrt_svc_samples::pool::WindowStepFn;

type Pool = MemoryPool<Sound>;

/// All zero bytes at the start (`.bss`): `pool` and `files` are written by `connect`, which then sets `connected`.
struct State {
    connected: UnsafeCell<bool>,
    pool: UnsafeCell<MaybeUninit<Pool>>,
    files: UnsafeCell<MaybeUninit<StoreReader>>,
    run: UnsafeCell<Run>,
}

// `pool` is the UI task's and `run` the worker task's; `connected` and `files` are written once, before the first window.
unsafe impl Sync for State {}

static STATE: State = State {
    connected: UnsafeCell::new(false),
    pool: UnsafeCell::new(MaybeUninit::uninit()),
    files: UnsafeCell::new(MaybeUninit::uninit()),
    run: UnsafeCell::new(Run::zeroed()),
};
static LOADED: LoadedFiles = LoadedFiles::new();
static OVERVIEWS: EntryOverviews = EntryOverviews::new();

/// The pool over the sound memory of this image; `None` on an image without the flashed part or the store reader. Connecting again
/// changes nothing.
pub fn connect<C: CoreApi>(core: &C) -> Result<Option<DspMemoryPool>, i32> {
    if !connected() {
        let Some(memory) = sound::connect(core)? else {
            return Ok(None);
        };
        // SAFETY: the image's table, when present, has the reader's layout
        let Some(files) = (unsafe { StoreReader::from_info(core) }) else {
            return Ok(None);
        };
        // SAFETY: UI task only, and nothing reads the cells before `connected`
        unsafe {
            Pool::init_in(&mut *STATE.pool.get(), memory, files, &LOADED, &OVERVIEWS);
            (*STATE.files.get()).write(files);
            write_volatile(STATE.connected.get(), true);
        }
    }
    Ok(Some(DspMemoryPool))
}

fn connected() -> bool {
    // SAFETY: one byte, set once
    unsafe { read_volatile(STATE.connected.get()) }
}

/// The pool in the file's statics, as the owner holds it: it is made by `connect` only, so the pool is there.
pub struct DspMemoryPool;

/// `f` over the pool.
fn with<R>(f: impl FnOnce(&mut Pool) -> R) -> R {
    // SAFETY: written before a `DspMemoryPool` exists; the calls come from the UI task, one at a time: the pool calls out to nothing
    // that calls back
    f(unsafe { (*STATE.pool.get()).assume_init_mut() })
}

impl FileStorage for DspMemoryPool {
    fn present(&self) -> bool {
        true
    }

    unsafe fn load(
        &mut self,
        req: u32,
        id: *const FileId,
        path: *const u8,
        out: *mut Handle,
    ) -> i32 {
        if id.is_null() || path.is_null() || out.is_null() {
            return dkrt_sdk::E_CONTRACT;
        }
        with(|p| p.load(req, &*id, CStr::from_ptr(path.cast()), out))
    }

    unsafe fn release(&mut self, h: *const Handle) {
        with(|p| p.release(&*h))
    }

    unsafe fn check(&mut self, h: *const Handle) -> i32 {
        with(|p| p.check(&*h))
    }

    unsafe fn free_frames(&mut self) -> u32 {
        with(|p| p.free_frames())
    }

    unsafe fn cancel(&mut self, req: u32) {
        with(|p| p.cancel(req))
    }

    fn peaks_present(&self) -> bool {
        true
    }

    unsafe fn peaks(&mut self, h: *const Handle, out: *mut u8, capacity: u32) -> i32 {
        if out.is_null() {
            return dkrt_sdk::E_CONTRACT;
        }
        let out = core::slice::from_raw_parts_mut(out, capacity as usize);
        with(|p| p.peaks(&*h, out))
    }

    fn window_step(&self) -> Option<WindowStepFn> {
        Some(window)
    }
}

impl StepStorage for DspMemoryPool {
    fn step<C: CoreApi>(&mut self, core: &C) -> Option<Done> {
        with(|p| p.tick(core))
    }
}

/// The worker task's step of a window: it does not enter the pool.
unsafe extern "C" fn window(
    h: *const Handle,
    path: *const u8,
    first: u32,
    frames: u32,
    columns: u32,
    out: *mut i16,
    cursor: *mut u32,
) -> i32 {
    if !connected() {
        return dkrt_sdk::E_LOST;
    }
    let files = (*STATE.files.get()).assume_init();
    if path.is_null() || out.is_null() || cursor.is_null() {
        return dkrt_sdk::E_CONTRACT;
    }
    let window = Window {
        first,
        frames,
        out: core::slice::from_raw_parts_mut(out.cast::<[i16; 2]>(), columns as usize),
        cursor: &mut *cursor,
    };
    window_step(
        &files,
        &LOADED,
        &*h,
        CStr::from_ptr(path.cast()),
        window,
        &mut *STATE.run.get(),
    )
}

//! The sound memory in the service file: its statics, the hardware it runs on, and the pool over it (`FileStorage`). It is there when
//! the image has the flashed memory port (`memory_port_info`): the DSP boot window and the port block that the page receiver needs.
use core::cell::UnsafeCell;
use core::ffi::CStr;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::store_reader::{Run, StoreReader};
use dkrt_sdk::reply;
use dkrt_sdk::sample_tracks::{FileId, Handle};
use dkrt_sound_memory::{send_frame, FillJob, Link, Lp0Port, SoundMemory};
use dkrt_svc_samples::pool::file_storage::{Done, FileStorage, StepStorage};
use dkrt_svc_samples::pool::memory_storage::{
    window_step, EntryOverviews, LoadedFiles, MemoryPool, SampleSource, Window,
};
use dkrt_svc_samples::pool::WindowStepFn;

/// `memory_port_info` of the flashed part: magic `DKMP`, version, the physical base and the bytes of the DDR range.
const PORT_INFO: &[u8] = b"memory_port_info";
const PORT_MAGIC: u32 = 0x444b_4d50;
const PORT_VERSION: u32 = 1;

#[cfg(target_arch = "m68k")]
extern "C" {
    /// The literal of the block handler's first `pea`: the address of the copy of the DSP's reply record.
    static memory_reply_lit: u32;
    fn memory_stock_sleep(us: u32);
    fn dk_time_blocks() -> u32;
}

/// The link port and the reply copy of a running unit. A host build has neither: it reads nothing and sends nothing.
struct Board;

impl Lp0Port for Board {
    fn command(&mut self, value: u16) {
        port_write(0x8c00_000a, value);
    }
    fn status(&mut self) -> u16 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the status half of the port; no other code writes it (finding 92)
        return unsafe { read_volatile(0x8c00_0002 as *const u16) };
        #[cfg(not(target_arch = "m68k"))]
        0
    }
    fn data(&mut self, value: u16) {
        port_write(0x8c00_0002, value);
    }
}

fn port_write(address: u32, value: u16) {
    #[cfg(target_arch = "m68k")]
    // SAFETY: a half of the port; no other code writes it (finding 92)
    unsafe {
        write_volatile(address as *mut u16, value)
    }
    #[cfg(not(target_arch = "m68k"))]
    let _ = (address, value);
}

impl Link for Board {
    fn blocks(&self) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: an SDK call
        return unsafe { dk_time_blocks() };
        #[cfg(not(target_arch = "m68k"))]
        0
    }
    fn reply(&self) -> [u32; 4] {
        // a copy that the interrupt rewrites under the reader fails the acknowledgement's checksum
        core::array::from_fn(|j| {
            u32::from_le_bytes(core::array::from_fn(|i| {
                record_byte(reply::byte_of(reply::MEMORY_ACK + j, i))
            }))
        })
    }
    fn send(&mut self, tag: u32, page: &[u8]) -> bool {
        send_frame(self, tag, page)
    }
    fn sleep(&mut self) {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock sleep, in task context
        unsafe {
            memory_stock_sleep(100)
        }
    }
}

fn record_byte(at: usize) -> u8 {
    #[cfg(target_arch = "m68k")]
    // SAFETY: a byte of the record copy the literal names
    return unsafe { read_volatile((memory_reply_lit as *const u8).add(at)) };
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = at;
        0
    }
}

type Pool = MemoryPool<SoundMemory<Board, SampleSource>>;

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
static JOB: FillJob<Board, SampleSource> = FillJob::new();
static LOADED: LoadedFiles = LoadedFiles::new();
static OVERVIEWS: EntryOverviews = EntryOverviews::new();

/// The pool over the sound memory of this image; `None` on an image without the flashed part. Connecting again changes nothing.
pub fn connect<C: CoreApi>(core: &C) -> Option<DspMemoryPool> {
    if !connected() {
        let (base, bytes) = port_info(core)?;
        // SAFETY: the image's table, when present, has the reader's layout
        let files = unsafe { StoreReader::from_info(core) }?;
        JOB.connect(Board);
        // SAFETY: UI task only, and nothing reads the cells before `connected`
        unsafe {
            let memory = |out: &mut _| SoundMemory::init_in(out, base, bytes, &JOB);
            if !Pool::init_in(&mut *STATE.pool.get(), memory, files, &LOADED, &OVERVIEWS) {
                return None;
            }
            (*STATE.files.get()).write(files);
            write_volatile(STATE.connected.get(), true);
        }
    }
    Some(DspMemoryPool)
}

fn port_info<C: CoreApi>(core: &C) -> Option<(u32, u32)> {
    // SAFETY: four words of the image's table, checked by magic and version
    unsafe {
        let t = core.info(dkheader::name_hash_bytes(PORT_INFO));
        if t.is_null() || t.read() != PORT_MAGIC || t.add(1).read() != PORT_VERSION {
            return None;
        }
        Some((t.add(2).read(), t.add(3).read()))
    }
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

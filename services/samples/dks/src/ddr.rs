//! The DDR pool in the service file: its statics, the hardware it runs on, and the calls of `dkrt_pool.h` it answers (the same table
//! shape as the stock adapter's, so the tracks do not know which backing they use). It is there when the image has the flashed part of the
//! pool (`sample_port_info`): the DSP boot window and the port block that the receiver needs.
use core::cell::UnsafeCell;
use core::ffi::CStr;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::store_reader::{Run, StoreReader};
use dkrt_sdk::reply;
use dkrt_sdk::sample_tracks::{FileId, Handle};
use dkrt_svc_samples::events::PoolEvent;
use dkrt_svc_samples::pool::ddr::ddr_pool::DdrPool;
use dkrt_svc_samples::pool::ddr::job::TransferJob;
use dkrt_svc_samples::pool::ddr::loaded::LoadedFiles;
use dkrt_svc_samples::pool::ddr::lp0::{send_frame, Lp0Port};
use dkrt_svc_samples::pool::ddr::transfer::Dsp;
use dkrt_svc_samples::pool::ddr::window::{window_step, Window};
use dkrt_svc_samples::pool::PoolFns;

/// `sample_port_info` of the flashed part: magic `DKSO`, version, the physical base and the bytes of the DDR range.
const PORT_INFO: &[u8] = b"sample_port_info";
const PORT_MAGIC: u32 = 0x444b_534f;
const PORT_VERSION: u32 = 1;

#[cfg(target_arch = "m68k")]
extern "C" {
    /// The literal of the block handler's first `pea`: the address of the copy of the DSP's reply record.
    static sp_rec_lit: u32;
    fn sp_stock_sleep(us: u32);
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

impl Dsp for Board {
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
                record_byte(reply::byte_of(reply::POOL + j, i))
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
            sp_stock_sleep(100)
        }
    }
}

fn record_byte(at: usize) -> u8 {
    #[cfg(target_arch = "m68k")]
    // SAFETY: a byte of the record copy the literal names
    return unsafe { read_volatile((sp_rec_lit as *const u8).add(at)) };
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = at;
        0
    }
}

/// All zero bytes at the start (`.bss`): `pool` and `files` are written by `connect`, which then sets `connected`.
struct State {
    connected: UnsafeCell<bool>,
    pool: UnsafeCell<MaybeUninit<DdrPool<Board>>>,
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
static JOB: TransferJob<Board> = TransferJob::new();
static LOADED: LoadedFiles = LoadedFiles::new();

/// The backing's calls, once connected; `None` on an image without the flashed part. Connecting again changes nothing.
pub fn connect<C: CoreApi>(core: &C) -> Option<PoolFns> {
    if !connected() {
        let (base, bytes) = port_info(core)?;
        // SAFETY: the image's table, when present, has the reader's layout
        let files = unsafe { StoreReader::from_info(core) }?;
        JOB.connect(Board);
        let pool = DdrPool::new(base, bytes, files, &JOB, &LOADED)?;
        // SAFETY: UI task only, and nothing reads the cells before `connected`
        unsafe {
            (*STATE.pool.get()).write(pool);
            (*STATE.files.get()).write(files);
            write_volatile(STATE.connected.get(), true);
        }
    }
    Some(PoolFns {
        load,
        release,
        check,
        free_frames,
        tick,
        cancel: Some(cancel),
        peaks: Some(peaks),
        window_step: window,
    })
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

/// `f` over the pool; `none` before `connect`.
fn with<R>(none: R, f: impl FnOnce(&mut DdrPool<Board>) -> R) -> R {
    if !connected() {
        return none;
    }
    // SAFETY: written before `connected`; the calls come from the UI task, one at a time: the pool calls out to nothing that calls back
    f(unsafe { (*STATE.pool.get()).assume_init_mut() })
}

unsafe extern "C" fn load(req: u32, id: *const FileId, path: *const u8, out: *mut Handle) -> i32 {
    if id.is_null() || path.is_null() || out.is_null() {
        return dkrt_sdk::E_CONTRACT;
    }
    with(dkrt_sdk::E_CONTRACT, |p| {
        p.load(req, &*id, CStr::from_ptr(path.cast()), out)
    })
}

unsafe extern "C" fn release(h: *const Handle) {
    with((), |p| p.release(&*h))
}

unsafe extern "C" fn check(h: *const Handle) -> i32 {
    with(dkrt_sdk::E_LOST, |p| p.check(&*h))
}

unsafe extern "C" fn free_frames() -> u32 {
    with(0, |p| p.free_frames())
}

/// Each finished load goes to the owner as its event, outside the pool: the owner may call the pool again.
unsafe extern "C" fn tick() {
    while let Some(done) = with(None, |p| p.tick(&crate::exports::CORE)) {
        let _ = crate::DK_SVC_OWNER.post(PoolEvent::Done {
            req: done.req,
            result: done.result,
        });
    }
}

unsafe extern "C" fn cancel(req: u32) {
    with((), |p| p.cancel(req))
}

unsafe extern "C" fn peaks(h: *const Handle, out: *mut u8, capacity: u32) -> i32 {
    if out.is_null() {
        return dkrt_sdk::E_CONTRACT;
    }
    let out = core::slice::from_raw_parts_mut(out, capacity as usize);
    with(dkrt_sdk::E_LOST, |p| p.peaks(&*h, out))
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

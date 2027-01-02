//! The sound memory of the service file: the one instance of the device's DDR range and its one allocator. It is there when the image
//! has the flashed memory port (`memory_port_info`): the DSP boot window and the port block that the page receiver needs. `Sound` is the
//! way to it: the pool takes it, and a second user would take it beside the pool (docs/design/dn2-sample-pool.md section 9.7).
use crate::board::Board;
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::ptr::{read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_sound_memory::{
    FillJob, Memory, PortInfo, Refused, Region, SoundMemory, State, PORT_INFO_NAME,
};
use dkrt_svc_samples::pool::memory_storage::SampleSource;

/// All zero bytes at the start (`.bss`): `memory` is written by `connect`, which then sets `connected`.
struct Cell {
    connected: UnsafeCell<bool>,
    memory: UnsafeCell<MaybeUninit<SoundMemory<Board, SampleSource>>>,
}

// `memory` is the UI task's; `connected` is written once, by the UI task.
unsafe impl Sync for Cell {}

static CELL: Cell = Cell {
    connected: UnsafeCell::new(false),
    memory: UnsafeCell::new(MaybeUninit::uninit()),
};
static JOB: FillJob<Board, SampleSource> = FillJob::new();

/// The sound memory of this image; `None` on an image without the flashed part. The error is a flashed part that this file cannot work
/// with (`PortInfo::read`). Connecting again changes nothing.
pub fn connect<C: CoreApi>(core: &C) -> Result<Option<Sound>, i32> {
    // SAFETY: one byte, set once
    if unsafe { read_volatile(CELL.connected.get()) } {
        return Ok(Some(Sound));
    }
    // SAFETY: an info call of the core
    let table = unsafe { core.info(dkheader::name_hash_bytes(PORT_INFO_NAME)) };
    if table.is_null() {
        return Ok(None);
    }
    // SAFETY: a word of the image's table; `read` asks for no word past the size that the table states
    let port = PortInfo::read(|i| unsafe { table.add(i).read() })?;
    JOB.connect(Board);
    // SAFETY: UI task only, and nothing reads the cell before `connected`
    unsafe {
        if !SoundMemory::init_in(&mut *CELL.memory.get(), port.base, port.bytes, &JOB) {
            return Ok(None);
        }
        write_volatile(CELL.connected.get(), true);
    }
    Ok(Some(Sound))
}

/// The sound memory of the file, as a user holds it: it is made by `connect` only, so the memory is there.
pub struct Sound;

/// `f` over the memory.
fn with<R>(f: impl FnOnce(&mut SoundMemory<Board, SampleSource>) -> R) -> R {
    // SAFETY: written before a `Sound` exists; the calls come from the UI task, one at a time: the memory calls out to nothing that
    // calls back
    f(unsafe { (*CELL.memory.get()).assume_init_mut() })
}

impl Memory for Sound {
    type Source = SampleSource;

    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
        with(|m| m.reserve(bytes))
    }

    fn fill(&mut self, region: Region, source: SampleSource) -> Result<(), Refused> {
        with(|m| m.fill(region, source))
    }

    fn state(&self, region: Region) -> State {
        with(|m| m.state(region))
    }

    fn release(&mut self, region: Region) {
        with(|m| m.release(region))
    }

    fn room(&self, also: &[Region]) -> u32 {
        with(|m| m.room(also))
    }

    fn tick<C: CoreApi>(&mut self, core: &C) {
        with(|m| m.tick(core))
    }
}

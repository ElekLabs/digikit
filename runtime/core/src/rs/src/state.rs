//! The runtime's state: sizes, the arena and staging buffers, `State` (one object a host can peek), the other `DKRT_*` statics that the
//! host tools read, and the runtime's own log ring.

use crate::platform::st;
use crate::{arena, dlog};
use dkrt_abi::module::ModuleEntry;
use dkrt_sdk::*;

pub use dkrt_abi::runtime_state::{LogEntry, State, LOG_ENTRIES, STATE_MAGIC};
pub use dkrt_abi::REC_CEIL;
/// Records of the loader: the module records (`DKRT_INDEX`, `REC_CEIL`) and the records of provider files, after them (`loader/records.rs`).
pub use dkrt_abi::REC_MAX;
/// Arena bytes. The block the boot claims from the firmware's heap (`memory`); the claim zeroes it.
pub use dkrt_sdk::ARENA_BYTES;
/// Staging buffer for a `.dkm` file (and the store directory): files are at most this size in v0.
pub use dkrt_sdk::STAGE_BYTES;

#[repr(C, align(16))]
pub struct Stage(pub [u8; STAGE_BYTES]);

/// The arena and the system package block are `RuntimeMemory`'s (`memory.rs`), claimed at boot; the staging buffer stays static: the recovery path reads it.
#[no_mangle]
pub static mut DKRT_STAGE: Stage = Stage([0; STAGE_BYTES]);

#[no_mangle]
pub static mut DKRT_STATE: State = unsafe { core::mem::zeroed() };
/// The entry of each module record (`ModuleEntry`: the module, its store path, its boot row, its menu and the runtime version it needs), null where the module has none. The
/// entries are in the modules' arena blocks; the system package writes the slots and the resident core reads them after it checks them (`ModuleEntries`).
#[no_mangle]
pub static mut DKRT_INDEX: [*mut ModuleEntry; REC_CEIL] = [core::ptr::null_mut(); REC_CEIL];

pub use dkrt_abi::runtime_state::{runtime_accepts, FLAG_TRACE};
#[no_mangle]
pub static mut DKRT_MAILBOX: Mailbox = Mailbox {
    cmd: 0,
    seq: 0,
    result: 0,
    arg: [0; 96],
};

/// Functions of `dkrt_poll_add`, called once per UI-loop pass (the DIGIKIT menu's HEALTH page and `core/ui`'s `dk_ui_tick` timers). The
/// proofs read the table.
pub const POLLS: usize = 4;
#[no_mangle]
pub static mut DKRT_POLLS: [usize; POLLS] = [0; POLLS];
/// The owner of each poll slot, set by `dkrt_poll_add`: the module record whose loaded range holds the function, or `POLL_OWNER_RUNTIME` for a
/// function outside every module (the firmware image: the patched-in core modules). Meaningful while the slot's function is not 0.
#[no_mangle]
pub static mut DKRT_POLL_OWNER: [u8; POLLS] = [POLL_OWNER_RUNTIME; POLLS];
pub const POLL_OWNER_RUNTIME: u8 = 0xff;

/// Functions of `dkrt_unload_observer_add`: called with the owner of each record, content module or service file, that is unloaded, after its `fini`.
pub const OBSERVERS: usize = 4;
#[no_mangle]
pub static mut DKRT_UNLOAD_OBSERVERS: [usize; OBSERVERS] = [0; OBSERVERS];

pub unsafe fn log(msg: *const u8, value: u32) {
    log_at(logk::L_INFO as u32, msg, value);
}

/// `log` at `level` (0 is an error event; above 4 is 4).
pub unsafe fn log_at(level: u32, msg: *const u8, value: u32) {
    let level = if level > logk::L_TRACE as u32 {
        logk::L_TRACE
    } else {
        level as u16
    };
    let s = st();
    let e = &mut s.log[(s.log_next as usize) % LOG_ENTRIES];
    let mut i = 0;
    while i < 23 && *msg.add(i) != 0 {
        e.msg[i] = *msg.add(i);
        i += 1;
    }
    while i < 24 {
        e.msg[i] = 0;
        i += 1;
    }
    e.value = value;
    s.log_next = s.log_next.wrapping_add(1);
    dlog::ev(
        logk::MOD_LOG,
        (level << logk::LEVEL_SHIFT)
            | if level == logk::L_ERROR {
                logk::F_ERROR
            } else {
                0
            },
        [
            dlog::word_of(e.msg.as_ptr(), 0, 24),
            dlog::word_of(e.msg.as_ptr(), 4, 24),
            dlog::word_of(e.msg.as_ptr(), 8, 24),
            dlog::word_of(e.msg.as_ptr(), 12, 24),
            value,
        ],
    );
}

/// First-use setup: magic. The arena's free list is set up by the boot, once `RuntimeMemory` has claimed its block (`RealBootEnv::claim_memory`).
pub unsafe extern "C" fn init_once() {
    let s = st();
    if s.magic == STATE_MAGIC {
        return;
    }
    crate::dev::valid(); // checks and keeps the device object's validity (an invalid object has no capability)
                         // the package is attached later, by `boot::run`, once the level of the boot is known: a core-only boot runs none of its code
    s.runtime = crate::build_identity::version();
    s.magic = STATE_MAGIC;
}

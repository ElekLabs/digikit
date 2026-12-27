//! Named statics the hooks of the effect pages read and write (the `DKRT_FXP_*` symbols).

use super::*;
use core::sync::atomic::{AtomicU32, AtomicU8};
use dkrt_abi::dsp::MAX_FX;

// ---- the state of the hooks: in this file's bss; the asm of the hooks (`fx.dks`) names these symbols, and `bind_table` puts their addresses into `DKRT_FXP_TAB` ----------
/// The table as this service reads it (`info`), and as the hooks read the constants they need.
#[no_mangle]
pub static mut DKRT_FXP_TAB: [u32; TAB_WORDS] = [0; TAB_WORDS];
/// The page rows of the effect pages (`ROW_BYTES` each: name, title, 9 codes), and the send page's row after them.
#[no_mangle]
pub static mut DKRT_FXP_ROWS: [u8; ROW_BYTES * MAX_FX] = [0; ROW_BYTES * MAX_FX];
/// The empty firmware string (`make_rep` of "": length 0, capacity 0, refcount -1, NUL) that the name and title words of a released page row point to.
pub static mut DKRT_FXP_EMPTY: Aligned16 = Aligned16([0; 16]);
#[no_mangle]
pub static mut DKRT_FXP_SEND_ROW: [u8; ROW_BYTES] = [0; ROW_BYTES];
#[no_mangle]
pub static mut DKRT_FXP_NSOUND: u32 = 0;
/// The effect ID of each row and the default raw values (halfwords), written when an effect is registered.
#[no_mangle]
pub static mut DKRT_FXP_IDS: [u16; IDS_MAX] = [0; IDS_MAX];
#[no_mangle]
pub static mut DKRT_FXP_DEFS: [u16; DEFS_MAX] = [0; DEFS_MAX];
/// Counters and pointers of the kit hooks, for tests and the debugger.
#[no_mangle]
pub static mut DKRT_FXP_LAST_LOAD: u32 = 0;
#[no_mangle]
pub static mut DKRT_FXP_NLOAD: u32 = 0;
#[no_mangle]
pub static mut DKRT_FXP_NINIT: u32 = 0;
/// Assignments of a kit to the live kit (Load Kit from the +Drive, the SysEx kit load): the assignment hook counts them.
#[no_mangle]
pub static DKRT_FXP_NFILE: AtomicU32 = AtomicU32::new(0);
/// The kits the stock loader ran on since the fx pass last looked: bit `k` of the 17 bytes is kit `k` (0 to 128). The loader hook sets a bit, the pass of the project takes the set (`project_part/kits_loaded.rs`).
#[no_mangle]
pub static mut DKRT_FXP_KITS: [u8; 17] = [0; 17];
/// The kits of empty patterns that a kit from the +Drive was copied into since the fx pass last looked, as the set above. The copy hook sets a bit.
#[no_mangle]
pub static DKRT_FXP_FILE_KITS: [AtomicU8; 17] = [const { AtomicU8::new(0) }; 17];

/// Four-byte alignment for a buffer that `make_rep` writes in words.
#[repr(C, align(4))]
pub struct Aligned16(pub [u8; 16]);

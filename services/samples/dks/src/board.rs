//! `Board`: the link port and the reply copy of a running unit, the DSP end of the sound memory.
use core::ptr::{read_volatile, write_volatile};
use dkrt_sdk::reply;
use dkrt_sound_memory::{send_frame, Link, Lp0Port};

#[cfg(target_arch = "m68k")]
extern "C" {
    /// The literal of the block handler's first `pea`: the address of the copy of the DSP's reply record.
    static memory_reply_lit: u32;
    fn memory_stock_sleep(us: u32);
    fn dk_time_blocks() -> u32;
}

/// The link port and the reply copy of a running unit. A host build has neither: it reads nothing and sends nothing.
pub struct Board;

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

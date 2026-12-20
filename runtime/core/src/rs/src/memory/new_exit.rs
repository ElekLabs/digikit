//! `dkrt_new_exit`: the hook at the exit of the firmware's operator new (`cf.mem.hook.new.exit`, trampoline `dkrt_new_hook` in core/platform).
//!
//! The stock boot clears bss and heap once; its allocator never zeroes, and stock objects rely on it (the Digitakt II Project constructor leaves the recorder state to it; finding 218).
//! The runtime's claims and modules change which block each allocation gets, so once `RuntimeMemory` has switched it on (`guarantee_zeroed_allocations`, before its first claim) this
//! hook zeroes the requested size of every block given. A request the heap refused (block 0) and a request above the limit (`ZeroLimit`: only one place in the heap holds it) are left alone, and before the switch the hook does nothing: the memory is stock.

use super::runtime_memory::zeroes_new_allocation;
#[cfg(test)]
use dkrt_abi::dev_addr::DevAddr;

#[cfg(not(test))]
extern "C" {
    /// `src/cf/tramp.s`: clear `bytes` rounded up to 16 from `block`, 16 bytes per `movem`; the block of operator new is 16-byte aligned and a multiple of 16 long, so it stays inside.
    fn dkrt_zero_block(block: u32, bytes: u32);
}

/// Called by the trampoline after the allocator has released its mutex, in the allocating task: `block` is what operator new returns (0: none), `size` what was asked.
#[no_mangle]
pub unsafe extern "C" fn dkrt_new_exit(block: u32, size: u32) {
    if zeroes_new_allocation(block, size) {
        #[cfg(not(test))]
        dkrt_zero_block(block, size);
        #[cfg(test)]
        core::ptr::write_bytes(
            DevAddr::new(block).ptr::<u8>(),
            0,
            (size as usize + 15) & !15,
        );
    }
}

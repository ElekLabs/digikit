//! `dkrt_new_exit`: the hook at the exit of the firmware's operator new (`cf.mem.hook.new.exit`, trampoline `dkrt_new_hook` in core/platform).
//!
//! The stock boot clears bss and heap once; its allocator never zeroes, and stock objects rely on it (the Digitakt II Project constructor leaves the recorder state to it; finding 212).
//! The runtime's claims and modules change which block each allocation gets, so once `RuntimeMemory` has switched it on (`guarantee_zeroed_allocations`, before its first claim) this
//! hook zeroes the requested size of every block given. A request the heap refused (block 0) is left alone, and before the switch the hook does nothing: the memory is stock.

use super::runtime_memory::zeroes_new_allocations;
use dkrt_abi::dev_addr::DevAddr;

/// Called by the trampoline after the allocator has released its mutex, in the allocating task: `block` is what operator new returns (0: none), `size` what was asked.
#[no_mangle]
pub unsafe extern "C" fn dkrt_new_exit(block: u32, size: u32) {
    if block != 0 && zeroes_new_allocations() {
        core::ptr::write_bytes(DevAddr::new(block).ptr::<u8>(), 0, size as usize);
    }
}

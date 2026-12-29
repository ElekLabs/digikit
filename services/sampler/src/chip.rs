//! What the owner needs of the device it runs on, beyond the core: the registers, the two addresses of the interrupt and memory.
use crate::capture::Capture;
use crate::pit::Regs;

pub trait Chip: Regs {
    /// The address of the vector table.
    fn vector_table(&self) -> u32;
    /// The address of the interrupt handler; none: this build has no handler, and no run can start.
    fn handler(&self) -> Option<u32>;
    /// Memory for a capture; null when there is none.
    fn alloc(&self, bytes: u32) -> *mut u8;
    /// # Safety
    /// `block` is one of `alloc` that is not freed yet, and nothing reads it any more.
    unsafe fn free(&self, block: *mut u8);
    /// The capture that the handler writes from now on; null: none.
    fn publish(&self, capture: *const Capture);
}

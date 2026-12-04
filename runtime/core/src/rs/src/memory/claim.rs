//! The claim of the device: `RuntimeMemory` over the firmware's heap. The boot is the only caller of `claim_for_device` (it claims the arena); the package block is claimed later by
//! stage 1's placer, which the boot hands the same `RuntimeMemory` (`boot_memory()`). A refusal leaves the memory empty and the boot runs core-only.

use super::runtime_memory::boot_memory;
use super::MemoryRefusal;

/// Claim the arena from the firmware's heap. Once, at boot.
pub(crate) unsafe fn claim_for_device() -> Result<(), MemoryRefusal> {
    boot_memory().claim_arena()
}

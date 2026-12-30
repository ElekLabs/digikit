//! The runtime's own memory: the module arena and the system package block, claimed from one `MemorySource`: the arena at boot, the
//! package block by the package's need when stage 1 has read its header.
//!
//! `RuntimeMemory` (`runtime_memory.rs`) is the one owner. A source (`source.rs`) is the seam: `FirmwareHeap` is a never-freed block of the firmware's heap per claim, on every device
//! (`claim_for_device`); a fake stands in for it in a test. The rest of the runtime reads the blocks from `RuntimeMemory` (a pointer and a length), never from a link-time symbol. The staging buffer, the upload buffer, the recovery
//! path and the resident code stay static: they must not depend on an allocation.

mod audit;
mod claim;
mod firmware_heap;
mod guarded_block;
mod heap_scrub;
mod new_exit;
mod refusal;
mod runtime_memory;
mod source;
mod zero_limit;

#[cfg(test)]
pub(crate) mod fake_source;
#[cfg(test)]
pub(crate) mod test_claim;

pub(crate) use audit::audit;
pub(crate) use claim::{claim_for_device, claim_relay_pool};
pub(crate) use firmware_heap::FirmwareHeap;
#[cfg(test)]
pub(crate) use guarded_block::GuardedBlock;
#[cfg(not(test))]
pub(crate) use heap_scrub::scrub_firmware_heap;
pub(crate) use refusal::MemoryRefusal;
pub use runtime_memory::RuntimeMemory;
pub(crate) use runtime_memory::{boot_memory, runtime_memory, MemoryState};
pub use source::MemorySource;
#[cfg(test)]
pub(crate) use source::Span;

//! `MemorySource`: where `RuntimeMemory` gets its blocks. The seam a fake stands in for.

use dkrt_abi::dev_addr::DevAddr;

/// A span of device memory a source gave: its device address and its size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub base: DevAddr,
    pub len: u32,
}

/// Which block of the runtime a claim is for. A source may answer by it; the firmware's heap gives each block the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// The module arena.
    Arena,
    /// The system package block.
    Package,
    /// The relay pool: the thunk and descriptor of each relay hook site (docs/plans/site-relay.md).
    Relay,
}

/// A place the runtime's blocks can come from. A span is 16-byte aligned (the ColdFire cache line), at least `bytes` long, and the runtime keeps it for the whole run: a source
/// gives nothing back.
pub trait MemorySource {
    /// A span of at least `bytes` (more than 0) for `block`, or `None` when the source has none.
    unsafe fn claim(&mut self, block: Block, bytes: u32) -> Option<Span>;

    /// The size in bytes of the heap the blocks come from, `None` when the source does not know it (or has no heap to size).
    fn heap_bytes(&self) -> Option<u32> {
        None
    }
}

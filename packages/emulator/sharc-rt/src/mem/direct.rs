//! [`DirectMap`]: per 4 KiB block of the byte address space, the host address
//! for a plain load and for a plain store, or null.
//!
//! An entry is non-null only when the full rules give that host address for
//! EVERY byte of the block: every byte is present; no peripheral page,
//! DDR-monitored page or normal-word range covers the block; and for a store
//! also: every byte is already an overlay (dirty) byte and no watched code span
//! or decoded unit lies in the block. Everything else is null and takes the
//! full rules. `Mem::direct_rule` decides; this type only holds the answers.

pub const BLOCK_BITS: u32 = 12;
pub const BLOCK_SIZE: usize = 1 << BLOCK_BITS;
pub(super) const PAGE_BLOCKS: usize = 1 << (super::PAGE_BITS - BLOCK_BITS);
const NBLOCKS: usize = 1 << (32 - BLOCK_BITS);

pub struct DirectMap {
    // Host address of the block's first byte minus the block's guest address,
    // so that `entry + a` is byte A; null: use the rules.
    load: Box<[*mut u8; NBLOCKS]>,
    store: Box<[*mut u8; NBLOCKS]>,
}

fn table() -> Box<[*mut u8; NBLOCKS]> {
    // Lazily zeroed: blocks never set cost no host memory.
    vec![std::ptr::null_mut(); NBLOCKS]
        .into_boxed_slice()
        .try_into()
        .expect("NBLOCKS entries")
}

impl DirectMap {
    pub(super) fn new() -> DirectMap {
        DirectMap {
            load: table(),
            store: table(),
        }
    }

    /// Set the block at BLOCK_START: LOAD and STORE are the host addresses of
    /// its first byte, or null.
    pub(super) fn set(&mut self, block_start: u32, load: *mut u8, store: *mut u8) {
        let bias = |p: *mut u8| {
            if p.is_null() {
                p
            } else {
                p.wrapping_sub(block_start as usize)
            }
        };
        let i = (block_start >> BLOCK_BITS) as usize;
        self.load[i] = bias(load);
        self.store[i] = bias(store);
    }

    /// The host address of byte A for a load, or null.
    #[inline(always)]
    pub(super) fn load(&self, a: u32) -> *mut u8 {
        Self::at(&self.load, a)
    }

    /// The host address of byte A for a store, or null.
    #[inline(always)]
    pub(super) fn store(&self, a: u32) -> *mut u8 {
        Self::at(&self.store, a)
    }

    #[inline(always)]
    fn at(table: &[*mut u8; NBLOCKS], a: u32) -> *mut u8 {
        let e = table[(a >> BLOCK_BITS) as usize];
        if e.is_null() {
            e
        } else {
            e.wrapping_add(a as usize)
        }
    }

    /// The addresses of the load and the store table.
    pub(super) fn tables(&self) -> (usize, usize) {
        (self.load.as_ptr() as usize, self.store.as_ptr() as usize)
    }
}

#[cfg(test)]
mod tests;

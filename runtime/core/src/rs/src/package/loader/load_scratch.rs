//! `LoadScratch`: the arena block one module load lends to the services' builder calls (`Records::scratch_bytes`, `Records::begin`).
//!
//! The block is placed before the module's `init` and given back when the last phase of the commit returns, when a phase refuses, or when `init` fails: the one owner of the
//! block is the loader's `init_and_commit`, which holds the value over exactly that span. It is placed as the `Collect` block is (`Images::alloc_tail`, the top of the arena).
use super::{Block, Images, Loader, Registry};
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_sdk::{BOOT_ROWS, E_NOMEM};

/// The block of one module load; none when no service asked for scratch.
pub(crate) struct LoadScratch {
    block: Option<Block>,
    len: usize,
}

impl LoadScratch {
    /// Place `bytes` of scratch through `images`: no block for 0 bytes, `E_NOMEM` when the arena has no block of that size (nothing is placed then).
    pub(crate) unsafe fn place<M: Images>(
        images: &mut M,
        bytes: usize,
    ) -> Result<LoadScratch, i32> {
        if bytes == 0 {
            return Ok(LoadScratch {
                block: None,
                len: 0,
            });
        }
        let n = u32::try_from(bytes).map_err(|_| E_NOMEM)?;
        match images.alloc_tail(n) {
            Some(block) => Ok(LoadScratch {
                block: Some(block),
                len: bytes,
            }),
            None => Err(E_NOMEM),
        }
    }

    /// The bytes the services share between them: empty when no block was placed. They are not zeroed (arena memory is not).
    pub(crate) unsafe fn lend(&mut self) -> &mut [u8] {
        match self.block {
            Some(b) => core::slice::from_raw_parts_mut(b.ptr, self.len),
            None => &mut [],
        }
    }

    /// Give the block back to the arena. Every end of the load calls it once; the services hold no reference past their collection's `end`.
    pub(crate) unsafe fn release<M: Images>(self, images: &mut M) {
        if let Some(b) = self.block {
            images.free(b.addr);
        }
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// The bytes of load scratch the module whose header table is kept at index `k` needs (the services' `scratch_bytes` over its keys), rounded to what the arena takes for the
    /// block. 0 for a table the keys cannot be read from (the load refuses it for that reason) or a module no service asks scratch for. The fit adds it, and the settle block's bytes, to the module's arena need.
    pub(crate) unsafe fn scratch_need(&mut self, k: usize) -> u32 {
        if k >= BOOT_ROWS {
            return 0;
        }
        let table = self.tables.table(k);
        let Ok(keys) = crate::package::collect::KeysCopy::from_bytes(table) else {
            return 0;
        };
        let bytes = u32::try_from(self.r.module_scratch_bytes(&keys)).unwrap_or(u32::MAX);
        // the settle block of the load (`settle_services`) is taken from the same arena before the module's own blocks, so the verdict counts it
        bytes.saturating_add(Self::settle_bytes())
    }
}

//! The block of the arena that holds the key groups of a `settle` (`SettleCtx`): short-lived, from the top of the arena (`Images::alloc_tail`), so the call keeps them off the stack.
use super::*;
use dkrt_abi::service::{SettleCtx, SettleList};
use dkrt_sdk::{E_NOMEM, OK};

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Hand the services the key groups of the first `n` accepted rows (`HeaderTables::settle_ctx`), or of the rows in `live` (`live_settle_ctx`), through a block of the arena that
    /// is freed when they have answered. With no room the call is not made and the answer is `E_NOMEM`: a live load or reload refuses before it commits anything, and the boot
    /// and a service's return log it (`settle_logged`), so a settle that did not happen is never silent. `OK` once the services have answered.
    pub(super) unsafe fn settle_services(
        &mut self,
        live: Option<&[bool; BOOT_ROWS]>,
        n: usize,
    ) -> i32 {
        // the boot's settle uses the block it reserved before its first module block; every other settle takes one for the call
        let Some(blk) = self
            .boot_settle
            .take()
            .or_else(|| self.m.alloc_tail(Self::settle_bytes()))
        else {
            return E_NOMEM;
        };
        let lists = blk.ptr as *mut [SettleList; SettleCtx::LISTS_MAX];
        let sel = match live {
            Some(live) => self.tables.live_settle_ctx(live, lists),
            None => self.tables.settle_ctx(n, lists),
        };
        services().settle(&sel);
        self.m.free(blk.addr);
        OK
    }

    /// The bytes of the settle block (`settle_services`): the fit of a live load counts them, since the block is taken before the module's own blocks.
    pub(crate) fn settle_bytes() -> u32 {
        SettleCtx::backing_bytes(BOOT_ROWS) as u32
    }

    /// Take the settle block of the boot's numbering once, at the start of the boot's plan and before the first module block is placed (from the top of the arena, so the
    /// modules' blocks keep the free space in one piece). `settle_services` uses and frees it. With no room for about 1 KB the boot's settle cannot be made: that is
    /// logged at once as `(set` with `E_NOMEM`, and the settle then tries again for a block of its own.
    pub unsafe fn reserve_boot_settle(&mut self) {
        self.release_boot_settle();
        self.boot_settle = self.m.alloc_tail(Self::settle_bytes());
        if self.boot_settle.is_none() {
            crate::package::resident::boot::report_provider(b"(set", E_NOMEM, 0, 0);
        }
    }

    /// Give back a reserved settle block that no settle used (a boot that planned again).
    unsafe fn release_boot_settle(&mut self) {
        if let Some(blk) = self.boot_settle.take() {
            self.m.free(blk.addr);
        }
    }

    /// A settle for the paths that cannot refuse (the boot's numbering, a service's return): a missing block is logged as `(set` with `E_NOMEM`.
    pub(super) unsafe fn settle_logged(&mut self, live: Option<&[bool; BOOT_ROWS]>, n: usize) {
        if self.settle_services(live, n) != OK {
            crate::package::resident::boot::report_provider(b"(set", E_NOMEM, 0, 0);
        }
    }
}

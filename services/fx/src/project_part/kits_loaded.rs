//! The kits a stock path changed since the last pass, as the sets the hooks fill (bit `k` for kit `k`) and the pass takes: the kits the loader ran on (`DKRT_FXP_KITS`) and the
//! kits of empty patterns that a kit from the +Drive was copied into (`DKRT_FXP_FILE_KITS`).
use super::kit_words::ALL_KITS;
use crate::image::{DKRT_FXP_FILE_KITS, DKRT_FXP_KITS};
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;

/// A copy of the set of kits taken from the hook.
pub(crate) struct KitSet([u8; 17]);

impl KitSet {
    pub(crate) fn any(&self) -> bool {
        self.0.iter().any(|b| *b != 0)
    }

    pub(crate) fn has(&self, kit: usize) -> bool {
        kit < ALL_KITS && self.0[kit / 8] & (1 << (kit % 8)) != 0
    }
}

/// The kits the loader ran on.
pub(crate) fn take<C: CoreApi>(core: &C) -> KitSet {
    // SAFETY: the static is this crate's
    take_set(core, unsafe { addr_of_mut!(DKRT_FXP_KITS) } as *mut u8)
}

/// The kits that a kit from a file was copied into.
pub(crate) fn take_copied<C: CoreApi>(core: &C) -> KitSet {
    take_set(core, DKRT_FXP_FILE_KITS.as_ptr().cast::<u8>().cast_mut())
}

/// Take the set at `at` and leave it empty. The hook runs on another task, so the copy and the clearing are one step with the interrupts masked.
fn take_set<C: CoreApi>(core: &C, at: *mut u8) -> KitSet {
    let mut set = [0u8; 17];
    // SAFETY: the static is this crate's; the mask keeps the hook out of the two loops
    unsafe {
        let sr = core.irq_mask();
        for (i, b) in set.iter_mut().enumerate() {
            *b = read_volatile(at.add(i));
            write_volatile(at.add(i), 0);
        }
        core.irq_restore(sr);
    }
    KitSet(set)
}

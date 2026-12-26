//! The kits the stock loader ran on since the last pass: the set the loader hook fills (`DKRT_FXP_KITS`, bit `k` for kit `k`) and the pass takes.
use super::kit_words::ALL_KITS;
use crate::image::DKRT_FXP_KITS;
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

/// Take the set and leave it empty. The hook runs on another task, so the copy and the clearing are one step with the interrupts masked.
pub(crate) fn take<C: CoreApi>(core: &C) -> KitSet {
    let mut set = [0u8; 17];
    // SAFETY: the static is this crate's; the mask keeps the hook out of the two loops
    unsafe {
        let sr = core.irq_mask();
        let at = addr_of_mut!(DKRT_FXP_KITS) as *mut u8;
        for (i, b) in set.iter_mut().enumerate() {
            *b = read_volatile(at.add(i));
            write_volatile(at.add(i), 0);
        }
        core.irq_restore(sr);
    }
    KitSet(set)
}

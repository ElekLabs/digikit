//! `poll` and `used`: the once-per-pass questions.

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::view_firmware::ViewFirmware;
use crate::view_slot::{SlotState, ViewSlot};

impl ViewPool {
    /// Once per UI pass while any view is open, with the clock reading `now` of the pass (`per_s` units make a second, the clock may wrap): runs the `tick` of each open view that is due, as its owner, and asks the firmware to
    /// redraw each open view, as the firmware draws only after a request. A view that is not open (closing, or its module unloaded) is not ticked.
    pub fn poll(&self, now: u32, per_s: u32) {
        let Some((fw, _)) = self.link() else {
            return;
        };
        for slot in SlotIndex::ALL {
            let view = self.slot(slot);
            if view.state() != SlotState::Open {
                continue;
            }
            Self::tick(fw, view, now, per_s);
            if view.state() == SlotState::Open {
                fw.invalidate(view.fw_view());
            }
        }
    }

    /// The page's own timer: the first poll of an open view starts it, then `tick` runs once a period has passed.
    fn tick(fw: &ViewFirmware, view: &ViewSlot, now: u32, per_s: u32) {
        let desc = view.desc();
        if !desc.has_tick() {
            return;
        }
        let Some(last) = view.tick_last() else {
            view.set_tick_last(now);
            return;
        };
        if now.wrapping_sub(last) >= desc.tick_units(per_s) {
            view.set_tick_last(now);
            desc.call_tick(fw, view.owner());
        }
    }

    /// The views that are OPEN or CLOSING (and those OPENING: a slot that is not free).
    pub fn used(&self) -> u32 {
        let mut used = 0;
        for slot in SlotIndex::ALL {
            if !self.slot(slot).is_free() {
                used += 1;
            }
        }
        used
    }
}

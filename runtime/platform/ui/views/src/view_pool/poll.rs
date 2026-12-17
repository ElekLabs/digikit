//! `poll` and `used`: the once-per-pass questions.

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;

impl ViewPool {
    /// Once per UI pass while any view is open: asks the firmware to redraw each open view, as the firmware draws only after a request.
    pub fn poll(&self) {
        let Some((fw, _)) = self.link() else {
            return;
        };
        for slot in SlotIndex::ALL {
            let view = self.slot(slot);
            if view.state() == SlotState::Open {
                fw.invalidate(view.fw_view());
            }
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

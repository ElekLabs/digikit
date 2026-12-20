//! `draw`: the firmware draws a view.

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;
use core::ffi::c_void;

impl ViewPool {
    /// The view of `slot` is on screen this frame; `canvas` is the `dk_canvas` that its draw callback gets.
    pub fn draw(&self, slot: u32, canvas: *const c_void) {
        let Some(slot) = SlotIndex::from_number(slot) else {
            return;
        };
        let Some((fw, _)) = self.link() else {
            return;
        };
        let view = self.slot(slot);
        if view.state() == SlotState::Open {
            view.desc().call_draw(fw, view.owner(), canvas);
        }
    }

    /// Whether the view of `slot` is an overlay, which core/ui does not clear before `draw`. False for a slot that is not in use.
    pub fn is_overlay(&self, slot: u32) -> bool {
        SlotIndex::from_number(slot).is_some_and(|slot| {
            let view = self.slot(slot);
            !view.is_free() && view.is_overlay()
        })
    }
}

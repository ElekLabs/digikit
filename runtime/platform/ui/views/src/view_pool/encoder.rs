//! `encoder`: the firmware offers an encoder turn to a view.

use super::ViewPool;
use crate::input_event::InputEvent;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;

impl ViewPool {
    /// An encoder turn (`encoder` 0 to 7, `delta` detents, `coarse` the coarse flag). True when the turn is used and must not go on to the views below: a full-screen view that has an input callback takes
    /// every turn (it calls it), and one that is closing takes it without a call; false for an overlay and for an open view without a callback.
    pub fn encoder(&self, slot: u32, encoder: u32, delta: i32, coarse: u32) -> bool {
        let Some(slot) = SlotIndex::from_number(slot) else {
            return false;
        };
        let view = self.slot(slot);
        if matches!(view.state(), SlotState::Free | SlotState::Opening) || view.is_overlay()
        {
            return false;
        }
        if view.state() == SlotState::Closing {
            return true; // as a key: a full-screen view that is still on the stack covers the screen
        }
        let Some(input) = view.input() else {
            return false;
        };
        view.desc()
            .call_input(input, &InputEvent::encoder(encoder, delta, coarse));
        true
    }
}

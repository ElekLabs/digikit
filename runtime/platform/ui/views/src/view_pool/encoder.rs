//! `encoder`: the firmware offers an encoder turn to a view.

use super::ViewPool;
use crate::input_event::InputEvent;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;
use dkrt_sdk::keys;

impl ViewPool {
    /// An encoder turn (`encoder` 0 to 7, `delta` detents, `coarse` the coarse flag). True when the turn is used and must not go on to the views below: a full-screen view that has an input callback takes
    /// every turn: it calls the input callback when it has one; false for an overlay and for a view that waits for its push.
    pub fn encoder(&self, slot: u32, encoder: u32, delta: i32, coarse: u32) -> bool {
        let Some(slot) = SlotIndex::from_number(slot) else {
            return false;
        };
        let view = self.slot(slot);
        if matches!(view.state(), SlotState::Free | SlotState::Opening) || view.is_overlay() {
            return false;
        }
        // a full-screen view that is on the stack covers the screen: a closing one takes the turn without a call
        if view.state() == SlotState::Open {
            if let Some(input) = view.input() {
                // the firmware's encoder event has no FUNC: ask the capture whether the FUNC key is down
                let Some((fw, _)) = self.link() else {
                    return true;
                };
                let func = fw.key_down(keys::FUNC);
                view.desc().call_input(fw, view.owner(), input, &InputEvent::encoder(encoder, delta, coarse, func));
            }
        }
        true
    }
}

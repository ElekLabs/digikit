//! `set_input`: the input callback of a view.

use super::ViewPool;
use crate::view_desc::InputFn;
use crate::view_handle::ViewHandle;
use crate::view_slot::SlotState;

impl ViewPool {
    /// The input callback of the view of `handle` (none takes it away). No effect on a handle that is closed or not valid, or on an overlay (it gets no events).
    pub fn set_input(&self, handle: ViewHandle, input: Option<InputFn>) {
        let Some((_, view)) = self.view_of(handle) else {
            return;
        };
        if matches!(view.state(), SlotState::Opening | SlotState::Open)
            && view.has_draw()
            && !view.is_overlay()
        {
            view.set_input(input);
        }
    }
}

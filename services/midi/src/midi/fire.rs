//! Running the actions that the MIDI task asked for, in the UI task.
use super::{Host, Midi};
use crate::mappings::SLOTS;
use dkrt_abi::core_api::CoreApi;

impl<H: Host> Midi<H> {
    /// Run the actions that the MIDI task asked for: a press and its release, once for each mapping however often its source came since the last pass.
    pub(super) fn fire<C: CoreApi>(&self, core: &C) {
        let mappings = self.host.mappings();
        let mut slot = 0;
        while slot < SLOTS {
            if mappings.take_fired(slot) && mappings.live(slot) != 0 {
                let target = mappings.record(slot).param;
                core.fire(target, 0, true);
                core.fire(target, 0, false);
            }
            slot += 1;
        }
    }
}

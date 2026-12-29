//! PROBE, lane led-probe only, never merged: the LED entry of the view of a slot.

use super::ViewPool;
use crate::slot_index::SlotIndex;
use crate::view_slot::SlotState;

/// The `kind` of the chord entry that is no chord: `control` is `int (*can)(void)`, `group` the LED id, `set` the value.
const PROBE_KIND: u32 = 0x7f;

impl ViewPool {
    /// `(owner, can, LED id, value)` of the view of `slot`: an open view on top of the stack whose chord list has the probe entry. The caller runs `can` as `owner`.
    pub fn probe_led(&self, slot: u32) -> Option<(usize, u32, u32, u32)> {
        let slot = SlotIndex::from_number(slot)?;
        let (fw, _) = self.link()?;
        let view = self.slot(slot);
        // only the top view: whatever is above takes NO first, so a light of ours under it would be wrong
        if view.state() != SlotState::Open || fw.top_view() != view.fw_view() {
            return None;
        }
        let chords = view.chords();
        (0..chords.count() as usize).find_map(|i| {
            // SAFETY: the list is static memory of the module of `count` entries of five words, on a 2-byte boundary.
            let entry = unsafe {
                chords
                    .chords()
                    .add(i * 20)
                    .cast::<[u32; 5]>()
                    .read_unaligned()
            };
            (entry[0] == PROBE_KIND).then(|| (view.owner(), entry[1], entry[2], entry[3]))
        })
    }
}

//! A stock save as a fact of the moment of its exit.
use crate::current_project::{ImageMark, LIVE_MIRROR};
use crate::env::{Env, SlotRecord};

/// What the pass that took the save hook's record read at once: the slot that was saved, the live project's record (its name and the live stamp, which is the stamp the slot gets,
/// finding 236 section 7), the clock and the image the project had. It owns all of them from then on: a later load changes the live mirror, and a write that waits for a busy store
/// or for the work before it still writes this name and stamp, and `save_exit_to_file_ms` counts from this clock. `None` for the record: the firmware's list had no live record.
#[derive(Clone, Copy)]
pub struct SaveFact {
    slot: u32,
    record: Option<SlotRecord>,
    since: u32,
    image: ImageMark,
}

impl SaveFact {
    /// The save of `slot`, as the pass that takes the hook's record sees it now; `image` is the current project's image at that moment.
    pub fn taken<E: Env + ?Sized>(env: &E, slot: u32, image: ImageMark) -> SaveFact {
        SaveFact {
            slot,
            record: env.slot_record(LIVE_MIRROR),
            since: env.now_ms(),
            image,
        }
    }
    pub fn slot(&self) -> u32 {
        self.slot
    }
    /// Did the save go to `slot`?
    pub fn is_of(&self, slot: u32) -> bool {
        self.slot == slot
    }
    pub fn record(&self) -> Option<SlotRecord> {
        self.record
    }
    pub fn since(&self) -> u32 {
        self.since
    }
    /// Did `other` see the same image as this save did (no install and no put between them)?
    pub fn same_image_as(&self, other: &SaveFact) -> bool {
        self.image == other.image
    }
}

//! A stock save as a fact of the moment of its exit.
use crate::current_project::LIVE_MIRROR;
use crate::dkp::{Ignore, TOAST_SAVE_FAILED};
use crate::env::{Env, SlotRecord};
use dkrt_sdk::logk;

/// A stock save of `slot` is dropped and writes nothing: one IGNORED event with the reason (and `detail`, a second fact of it) and the toast that the project data is not saved. The one place
/// that says so, whatever the reason.
pub fn refuse<E: Env + ?Sized>(env: &mut E, slot: u32, reason: Ignore, detail: u32) {
    env.log(logk::PROJECT_IGNORED, [slot, reason as u32, detail, 0, 0]);
    env.toast(TOAST_SAVE_FAILED);
}

/// What the pass that took the save hook's record read at once: the slot that was saved, the live project's record (its name and the live stamp, which is the stamp the slot gets,
/// finding 236 section 7) and the clock. It owns all of them from then on: a later load changes the live mirror, and a write that waits for a busy store
/// or for the work before it still writes this name and stamp, and `save_exit_to_file_ms` counts from this clock. `None` for the record: the firmware's list had no live record.
#[derive(Clone, Copy)]
pub struct SaveFact {
    slot: u32,
    record: Option<SlotRecord>,
    since: u32,
}

impl SaveFact {
    /// The save of `slot`, as the pass that takes the hook's record sees it now.
    pub fn taken<E: Env + ?Sized>(env: &E, slot: u32) -> SaveFact {
        SaveFact {
            slot,
            record: env.slot_record(LIVE_MIRROR),
            since: env.now_ms(),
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
}

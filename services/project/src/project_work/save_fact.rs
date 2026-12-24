//! A stock save as a fact of the moment of its exit.
use crate::current_project::LIVE_MIRROR;
use crate::dkp::{Ignore, TOAST_SAVE_FAILED};
use crate::env::{Env, SlotRecord};
use crate::open_project::Pair;
use dkrt_sdk::logk;

/// A stock save of `slot` is dropped and writes nothing: one IGNORED event with the reason (and `detail`, a second fact of it) and the toast that the project data is not saved. The one place
/// that says so, whatever the reason.
pub fn refuse<E: Env + ?Sized>(env: &mut E, slot: u32, reason: Ignore, detail: u32) {
    env.log(logk::PROJECT_IGNORED, [slot, reason as u32, detail, 0, 0]);
    env.toast(TOAST_SAVE_FAILED);
}

/// The live mirror's record when it is the project of `stamp` (0: unknown, any).
fn live_record<E: Env + ?Sized>(env: &E, stamp: u32) -> Option<SlotRecord> {
    env.slot_record(LIVE_MIRROR)
        .filter(|mirror| stamp == 0 || mirror.stamp == stamp)
}

/// What the pass that took the save hook's record read at once: the slot that was saved with the live stamp of the save exit (the stamp the slot gets, finding 236 section 7; the hook
/// read it, so it is the saved project's whatever was loaded since), the live project's record (its name) and the clock. It owns all of them from then on: a later load changes the live mirror, and a write that waits for a busy store
/// or for the work before it still writes this name and stamp, and `save_exit_to_file_ms` counts from this clock. `None` for the record: the firmware's list had no live record.
#[derive(Clone, Copy)]
pub struct SaveFact {
    slot: u32,
    /// The live stamp at the exit of the save (0: the hook could not read it).
    stamp: u32,
    record: Option<SlotRecord>,
    since: u32,
}

impl SaveFact {
    /// The save of the project `saved` (its slot and the live stamp of the exit), as the pass that takes the hook's record sees it now. The live mirror's record gives the name; it
    /// is kept only when it is the saved project's (its stamp is the hook's): when a load came before this pass the mirror is the other project's, and the save writes nothing.
    pub fn taken<E: Env + ?Sized>(env: &E, saved: Pair) -> SaveFact {
        let stamp = saved.stamp();
        SaveFact {
            slot: saved.slot_value(),
            stamp,
            record: live_record(env, stamp),
            since: env.now_ms(),
        }
    }
    /// The live stamp at the exit of the save (0: unknown).
    /// The fact with the live record read again, when it could not be taken at first (the record of the live mirror lags behind the stamp the hook read).
    pub fn read_again<E: Env + ?Sized>(mut self, env: &E) -> SaveFact {
        if self.record.is_none() {
            self.record = live_record(env, self.stamp);
        }
        self
    }
    pub fn stamp(&self) -> u32 {
        self.stamp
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
    /// The fact of a save of the image's project that stock has already left (its load is behind the save in the queue): the live mirror is the other project's, so the name
    /// comes from the slot's record (which may still hold the name of before the save).
    pub fn named_by_its_slot<E: Env + ?Sized>(mut self, env: &E) -> SaveFact {
        if self.record.is_none() {
            let stamp = self.stamp;
            self.record = env
                .slot_record(self.slot)
                .map(|listed| SlotRecord { stamp, ..listed });
        }
        self
    }
    pub fn since(&self) -> u32 {
        self.since
    }
}

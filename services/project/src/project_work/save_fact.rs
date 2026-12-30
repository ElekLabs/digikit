//! A stock save as a fact of the moment of its exit.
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

/// What the hook read at the save's exit, one fact of one moment from the live project: the slot that was saved, the live stamp (the stamp the slot gets, finding 236 section 7) and the
/// live name; and the clock of the pass that took it. It owns all of them from then on: a later load changes the live project, and a write that waits for a busy store or for the work
/// before it still writes this name and stamp, and `save_exit_to_file_ms` counts from this clock. The firmware's records are no source: after a menu rename the live mirror's record
/// keeps the old name until the save writes it (finding 229), and the slot's record holds the stamp of before the save. `None` for the record: the hook could not read the project.
#[derive(Clone, Copy)]
pub struct SaveFact {
    slot: u32,
    /// The live stamp at the exit of the save (0: the hook could not read the project).
    stamp: u32,
    record: Option<SlotRecord>,
    since: u32,
}

impl SaveFact {
    /// The save of the project `saved` (its slot and the live stamp of the exit) with the live name `name`, as the pass that takes the hook's record gets it. The name is a string: the
    /// bytes from its first NUL on are left over in the firmware's field and are dropped here.
    pub fn taken<E: Env + ?Sized>(env: &E, saved: Pair, mut name: [u8; 16]) -> SaveFact {
        if let Some(end) = name.iter().position(|&byte| byte == 0) {
            name[end..].fill(0);
        }
        let stamp = saved.stamp();
        SaveFact {
            slot: saved.slot_value(),
            stamp,
            record: (stamp != 0).then_some(SlotRecord { name, stamp }),
            since: env.now_ms(),
        }
    }
    /// The live stamp at the exit of the save (0: the hook could not read the project).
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
    pub fn since(&self) -> u32 {
        self.since
    }
}

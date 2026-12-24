//! `ProjectWork::add`: what the hooks recorded becomes work.
use super::{ProjectWork, Start};
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::open_project::Pair;
use crate::project_work::pending::HookRecords;

impl ProjectWork {
    /// Take what the hooks recorded in the queue. The pair that the setter recorded (slot and live stamp) is compared with the pair the image belongs to (`OpenProject`): it says whether
    /// it is a load, the end of the project, a save into another slot or nothing. A start without carry has no setter call to wait for: the firmware's own pair is read once, when its
    /// records are listed, and goes through the same comparison.
    pub fn add<E: Env + ?Sized>(
        &mut self,
        records: &HookRecords,
        current: &mut CurrentProject,
        env: &mut E,
    ) {
        // the image is the project of the pair known so far, unless a load is on its way
        if !self.load_pending() {
            self.image_stamp = current.open().known().map_or(0, |pair| pair.stamp());
        }
        if let Some(start) = records.starting {
            self.start = Start::Seen(start);
        }
        let mut change = records.slot_set.map(|pair| current.open().recorded(pair));
        if change.is_none() && current.open().wants_start_pair() {
            if let Some(pair) = Self::firmware_pair(env) {
                change = Some((current.open().start_pair(pair), None));
            }
        }
        if let Some(fact) = records.saved {
            current
                .open()
                .save_recorded(Pair::new(fact.slot(), fact.stamp()));
        }
        current.open().slots_changed(&records.cleared);
        current.open().slots_changed(&records.pasted);
        self.queue.add(records, change, env);
    }

    /// The firmware's own pair: its slot byte (none for a project in no slot) and the live stamp, when the record of the live mirror, and of the slot when there is one, is listed.
    fn firmware_pair<E: Env + ?Sized>(env: &E) -> Option<Pair> {
        let slot = env.firmware_slot();
        if let Some(slot) = slot {
            env.slot_record(slot)?;
        }
        let stamp = env.slot_record(crate::current_project::LIVE_MIRROR)?.stamp;
        Some(Pair::new(slot.unwrap_or(u32::MAX), stamp))
    }
}

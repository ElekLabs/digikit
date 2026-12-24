//! `ProjectWork::add`: what the hooks recorded becomes work.
use super::ProjectWork;
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::open_project::Pair;
use crate::project_work::pending::HookRecords;

impl ProjectWork {
    /// Take what the hooks recorded in the queue. The pair that the setter recorded (slot and live stamp) is compared with the pair the image belongs to (`OpenProject`): it says whether
    /// it is a load, the end of the project, a save-as or nothing. A start in a live bring-up has no setter call to wait for: the firmware's own pair is read once, when the slot's
    /// record is listed, and goes through the same comparison.
    pub fn add<E: Env + ?Sized>(
        &mut self,
        records: &HookRecords,
        current: &mut CurrentProject,
        env: &mut E,
    ) {
        let mut change = records.slot_set.map(|pair| current.open().recorded(pair));
        if change.is_none() && current.open().wants_start_pair() {
            if let Some(pair) = Self::firmware_pair(env) {
                change = Some((current.open().start_pair(pair), None));
            }
        }
        self.queue.add(records, change, env);
    }

    /// The firmware's own pair: its slot byte and the live stamp, when the slot's record is listed.
    fn firmware_pair<E: Env + ?Sized>(env: &E) -> Option<Pair> {
        let slot = env.firmware_slot()?;
        env.slot_record(slot)?;
        let stamp = env.slot_record(crate::current_project::LIVE_MIRROR)?.stamp;
        Some(Pair::new(slot, stamp))
    }
}

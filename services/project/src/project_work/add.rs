//! `ProjectWork::add`: what the hooks recorded becomes work.
use super::ProjectWork;
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::project_work::pending::HookRecords;

impl ProjectWork {
    /// Take what the hooks recorded in the queue. A slot the stock setter was called with is first bound by the current project, which says whether its file must be read.
    pub fn add<E: Env + ?Sized>(
        &mut self,
        records: &HookRecords,
        current: &mut CurrentProject,
        env: &mut E,
    ) {
        if let Some(slot) = current.start_slot(env, records.slot_set) {
            self.queue.add_load(slot, env);
        }
        self.queue.add(records, env);
    }
}

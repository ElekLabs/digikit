//! `RemovalScope`: which project the runtime keeps the user's removals of modules for (`Env::module_removals_of`). It names the open project when that changes, so that a removal is
//! of the project that was open, and it has them forgotten when another image is installed: a load, also of the same project again, gives up what was not saved. The first
//! install of a copy of the service forgets nothing: after a restart it is the project that was open before.
use crate::current_project::CurrentProject;
use crate::env::Env;

/// All-zero bytes are its start state.
pub struct RemovalScope {
    /// `CurrentProject::epoch` of the last pass.
    epoch: u32,
    /// The number the runtime was given for that epoch; 0: none yet.
    named: u32,
}

impl RemovalScope {
    pub const fn new() -> RemovalScope {
        RemovalScope { epoch: 0, named: 0 }
    }

    pub fn pass<E: Env + ?Sized>(&mut self, env: &mut E, current: &CurrentProject) {
        if current.epoch() != self.epoch {
            if self.named != 0 {
                env.module_removals_of(0);
            }
            self.epoch = current.epoch();
            self.named = 0;
        }
        let number = current.removal_number().unwrap_or(0);
        if number != 0 && number != self.named {
            env.module_removals_of(number);
            self.named = number;
        }
    }
}

impl Default for RemovalScope {
    fn default() -> Self {
        Self::new()
    }
}

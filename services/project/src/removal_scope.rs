//! `RemovalScope`: which project the runtime keeps the user's removals of modules for (`Env::module_removed`). It names the open project once a pass, so that a removal is of the
//! project that was open, and it has them forgotten when another image is installed: a load, also of the same project again, gives up what was not saved. The first install of
//! a copy of the service forgets nothing: after a restart it is the project that was open before.
use crate::current_project::CurrentProject;
use crate::env::Env;

/// All-zero bytes are its start state.
pub struct RemovalScope {
    /// `CurrentProject::epoch` of the last pass.
    epoch: u32,
    /// The project of that epoch was named.
    named: bool,
}

impl RemovalScope {
    pub const fn new() -> RemovalScope {
        RemovalScope {
            epoch: 0,
            named: false,
        }
    }

    pub fn pass<E: Env + ?Sized>(&mut self, env: &mut E, current: &CurrentProject) {
        if current.epoch() != self.epoch {
            if self.named {
                env.module_removed(0, b"");
            }
            self.epoch = current.epoch();
            self.named = false;
        }
        if let Some(number) = current.removal_number() {
            env.module_removed(number, b"");
            self.named = true;
        }
    }
}

impl Default for RemovalScope {
    fn default() -> Self {
        Self::new()
    }
}

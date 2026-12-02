use super::pending_take_down::{Op, PendingTakeDown};
use super::{LifecycleError, OperationReport, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::steps::Steps;
use crate::PackageId;

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// Takes `id` and its live consumers down (consumers first) and brings them up again (services first): reloading a service reloads its consumers.
    /// The services `id` needs stay up, so a reload touches no orphan, and pins stay as they were. Every service in the set is asked `can_stop` first.
    /// A restore that answers busy stops it with [`LifecycleError::Busy`]; finish it with [`PackageManager::retry_pending`].
    pub fn reload(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.check_reload_fit(&order)?;
        self.ask_can_stop(&order)?;
        self.pending_take_down = Some(PendingTakeDown {
            op: Op::Reload,
            todo: order,
            rebuild: order,
            down: Steps::new(),
            retained: Steps::new(),
            by_manager: false,
        });
        self.run_pending_take_down()
    }
}

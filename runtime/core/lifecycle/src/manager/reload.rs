use super::pending_take_down::{Op, PendingTakeDown};
use super::{LifecycleError, OperationReport, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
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
    /// A step that answers "not yet" stops it with [`LifecycleError::Busy`];
    /// [`PackageManager::step`] goes on with it.
    pub fn reload(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.refuse_held(&order)?;
        self.check_reload_fit(&order)?;
        self.ask_can_stop(&order)?;
        self.take_down(PendingTakeDown {
            op: Op::Reload,
            rebuild: order,
            ..PendingTakeDown::unload(order)
        })
    }
}

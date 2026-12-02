//! The ledger's verdict on a closure before anything is touched: the reload of a closure (its pools and claims returned first) and the load of a package.
use super::refused::RefusedList;
use super::resources::owner_id;
use super::{LifecycleError, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::steps::Steps;
use crate::{PackageId, MAX_PACKAGES};
use dkrt_fit::ledger::OwnerId;

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// Whether `reload(id)` would pass the fit: the manifest's pools and claims of the closure (the tables it reads now) against the ledger with the closure's own pools and
    /// claims returned. Nothing is touched. A shortage is [`LifecycleError::Short`].
    pub fn check_reload_fit_of(&self, id: PackageId) -> Result<(), LifecycleError> {
        self.check_reload_fit(&self.graph.reload_order(id, &self.live))
    }

    /// Whether `load(id)` would pass the fit: `id` and the services it needs that are not up, against the ledger as it is. Nothing is touched.
    pub fn check_load_fit(&self, id: PackageId) -> Result<(), LifecycleError> {
        let order = self
            .graph
            .bring_up_order(&[id], &self.live)
            .map_err(LifecycleError::Graph)?;
        let mut refused = RefusedList::new();
        self.plan_fit(&order, &[id], &[], &mut refused);
        first_refusal(&refused)
    }

    /// Whether the closure fits when it comes back: its new pools and claims against the ledger with the closure's own pools and claims returned. Nothing
    /// is touched.
    pub(super) fn check_reload_fit(&self, closure: &Steps) -> Result<(), LifecycleError> {
        let mut after = self.live;
        let mut owners = [OwnerId(0); MAX_PACKAGES];
        for (i, &p) in closure.as_slice().iter().enumerate() {
            after.remove(p);
            owners[i] = owner_id(p);
        }
        let order = self
            .graph
            .bring_up_order(closure.as_slice(), &after)
            .map_err(LifecycleError::Graph)?;
        let mut refused = RefusedList::new();
        self.plan_fit(
            &order,
            closure.as_slice(),
            &owners[..closure.len()],
            &mut refused,
        );
        first_refusal(&refused)
    }
}

fn first_refusal(refused: &RefusedList) -> Result<(), LifecycleError> {
    match refused.as_slice().first() {
        Some(first) => Err(first.reason),
        None => Ok(()),
    }
}

//! The figures of a service's pool in the resource ledger, as CAPACITY reads them (docs/plans/extensibility.md section 6.4): the one place outside the lifecycle that looks
//! into the manager's ledger. The lifecycle owns the ledger; this asks one pool at a time and builds no table of rows, so it is safe on a small task stack.

use super::rt::get;
use dkrt_abi::package::PackageId;
use dkrt_abi::REC_MAX;
use dkrt_fit::ledger::{Owner, OwnerId, PoolKey};

/// `(limit, used)` of the pool `name` (`name_hash`) of the service `service` (`name_hash`), when the service is loaded and declared it. `None`: no lifecycle yet, no such
/// service up, or the service declares no such pool.
pub(crate) fn service_pool(service: u32, name: u32) -> Option<(u32, u32)> {
    let manager = get()?.manager()?;
    let mut id = 0;
    while id < REC_MAX {
        let provides = manager
            .graph()
            .node(PackageId(id as u8))
            .and_then(|n| n.provides());
        if provides.is_some_and(|api| api.name() == service) {
            let key = PoolKey::new(Owner::Package(OwnerId(id as u8)), name);
            if let Some(r) = manager.ledger().pool_report(key) {
                return Some((r.limit(), r.used()));
            }
        }
        id += 1;
    }
    None
}

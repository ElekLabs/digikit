//! The figures of a service's pool in the resource ledger, as CAPACITY reads them (docs/plans/extensibility.md section 6.4): the one place outside the lifecycle that looks
//! into the manager's ledger. The lifecycle owns the ledger; this asks one pool at a time and builds no table of rows, so it is safe on a small task stack.

use super::rt::get;
use dkrt_abi::package::PackageId;
use dkrt_abi::plan::{CORE, POOL_DSP_COST};
use dkrt_abi::REC_MAX;
use dkrt_fit::ledger::{Owner, OwnerId, PoolKey, PoolReport};

/// The figures of the pool `name` (`name_hash`) of the service `service` (`name_hash`), when the service is loaded and declared it. `None`: no lifecycle yet, no such service up, or
/// the service declares no such pool.
fn service_report(service: u32, name: u32) -> Option<PoolReport> {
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
                return Some(r);
            }
        }
        id += 1;
    }
    None
}

/// The DSP load the loaded packages hold, as CAPACITY's `DSP_COST` entry reports it: `used` of the core pool `core.dsp_cost` (`max(per-voice machine cost) * voices + sum(effect
/// costs)`, which the pools that draw from it add up), and the largest per-voice machine cost (the largest claim of the machines' `voice_cost` pool). `(0, 0)`: no lifecycle yet.
pub(crate) fn dsp_load() -> (u32, u32) {
    let used = get()
        .and_then(|rt| rt.manager())
        .and_then(|m| {
            m.ledger()
                .pool_report(PoolKey::new(Owner::Core, POOL_DSP_COST))
        })
        .map_or(0, |r| r.used());
    let (service, name) = dkheader::POOL_DSP_COST_VOICE;
    let top = service_report(service, name).map_or(0, |r| r.largest());
    (used, top)
}

/// The row of the ledger pool in declaration slot `slot`, with the owner hash the CAPACITY reply names it by: `core` for a platform pool, the service name for a pool of a service. `None`:
/// the slot is empty, no lifecycle yet, or the pool belongs to a package that provides no service (a pool is named by its service). Walks no table of rows.
pub(crate) fn pool_row_at(slot: usize) -> Option<(u32, PoolReport)> {
    let manager = get()?.manager()?;
    let row = manager.ledger().row_at(slot)?;
    let owner = match row.pool().owner() {
        // no pool of an absent service is ever declared
        Owner::Absent(_) => return None,
        Owner::Core => CORE,
        Owner::Package(id) => manager
            .graph()
            .node(PackageId(id.0))
            .and_then(|n| n.provides())?
            .name(),
    };
    Some((owner, row))
}

/// How the pool in ledger slot `slot` adds up and what it draws from, as the fit takes it: the scale of a pool that counts its largest claim for every unit, and the parent pool by owner
/// and name hash. `None`: the slot is empty, or no lifecycle yet.
pub(crate) fn pool_shape_at(slot: usize) -> Option<dkrt_fit::Shape> {
    let manager = get()?.manager()?;
    let (scale, parent) = manager.ledger().shape_at(slot)?;
    let (parent_owner, parent_name) = match parent {
        None => (0, 0),
        Some(key) => {
            let owner = match key.owner() {
                Owner::Absent(_) => return None,
                Owner::Core => CORE,
                Owner::Package(id) => manager
                    .graph()
                    .node(PackageId(id.0))
                    .and_then(|n| n.provides())?
                    .name(),
            };
            (owner, key.name())
        }
    };
    Some(dkrt_fit::Shape {
        scale,
        parent_owner,
        parent_name,
    })
}

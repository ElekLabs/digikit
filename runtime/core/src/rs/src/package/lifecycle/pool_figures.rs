//! The figures of a service's pool in the resource ledger, as CAPACITY reads them (docs/plans/extensibility.md section 6.4): the one place outside the lifecycle that looks
//! into the manager's ledger. The lifecycle owns the ledger; this asks one pool at a time and builds no table of rows, so it is safe on a small task stack.

use super::rt::get;
use dkrt_abi::package::PackageId;
use dkrt_abi::plan::POOL_DSP_COST;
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

/// `(limit, used)` of the pool `name` of the service `service` (both `name_hash`), when the service is loaded and declared it.
pub(crate) fn service_pool(service: u32, name: u32) -> Option<(u32, u32)> {
    service_report(service, name).map(|r| (r.limit(), r.used()))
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

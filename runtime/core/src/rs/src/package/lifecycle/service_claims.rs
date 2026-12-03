//! The units a service takes of its own pools while it runs (the CoreApi verbs `pool_claim` and `pool_release`): a send cell, say, that no record of a module claims because a
//! route is chosen at run time. The service is named by its name hash; the claim is the service's own consumer claim in the ledger, so CAPACITY reads it like any other
//! claim, a service that stops returns it with the rest (`release_resources`), and a claim past the pool's limit is refused.

use super::rt::get;

/// `dkc_pool_claim`: take `units` of the pool `pool` (a name hash) of the service `service`, as that service. 0, `E_MISSING` (no lifecycle, or the service is not up), or
/// `E_PLAN_FIT` (the pool's limit is spent).
pub(crate) fn claim(service: u32, pool: u32, units: u32) -> i32 {
    match get()
        .and_then(|rt| rt.manager())
        .and_then(|m| m.claim_service_units(service, pool, units))
    {
        None => dkrt_sdk::E_MISSING,
        Some(Ok(())) => dkrt_sdk::OK,
        Some(Err(_)) => dkrt_sdk::E_PLAN_FIT,
    }
}

/// `dkc_pool_release`: return `units` of what `service` took of its pool `pool`. 0, or `E_MISSING` as for [`claim`].
pub(crate) fn release(service: u32, pool: u32, units: u32) -> i32 {
    match get()
        .and_then(|rt| rt.manager())
        .map(|m| m.release_service_units(service, pool, units))
    {
        Some(true) => dkrt_sdk::OK,
        _ => dkrt_sdk::E_MISSING,
    }
}

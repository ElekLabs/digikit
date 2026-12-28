//! The units a module holds of a service's pool because of what the device chose while it runs (the CoreApi verbs `pool_claim` and `pool_release`): a send cell, say,
//! that no record of the module claims because its route is a setting. The service is named by its name hash and the module by its owner byte (record + 1). The claim is
//! the module's in the ledger, so CAPACITY reads it like any other claim and it goes back with the module's take-down (`release_resources`) whatever the service does.

use super::rt::get;
use dkrt_abi::package::PackageId;

/// `dkc_pool_claim`: take one unit of the pool `pool` (a name hash) of the service `service` for the module with owner byte `owner`; `place` is which one, plus one
/// (0: none). 0, `E_MISSING` (no lifecycle, the service is not up or there is no such module), or `E_PLAN_FIT` (the pool's limit is spent).
pub(crate) fn claim(service: u32, pool: u32, owner: u8, place: u8) -> i32 {
    let module = PackageId(owner.wrapping_sub(1));
    match get()
        .and_then(|rt| rt.manager())
        .and_then(|m| m.claim_for(service, pool, module, place))
    {
        None => dkrt_sdk::E_MISSING,
        Some(Ok(())) => dkrt_sdk::OK,
        Some(Err(_)) => dkrt_sdk::E_PLAN_FIT,
    }
}

/// `dkc_pool_release`: return what [`claim`] took with the same arguments. 0, or `E_MISSING` as for [`claim`].
pub(crate) fn release(service: u32, pool: u32, owner: u8, place: u8) -> i32 {
    let module = PackageId(owner.wrapping_sub(1));
    match get()
        .and_then(|rt| rt.manager())
        .map(|m| m.release_for(service, pool, module, place))
    {
        Some(true) => dkrt_sdk::OK,
        _ => dkrt_sdk::E_MISSING,
    }
}

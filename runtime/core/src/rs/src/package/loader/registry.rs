//! What the loader needs of the registry of what a loaded file publishes, as the trait [`Registry`] (docs/plans/runtime-and-services.md section 13.2, R12-4). The real type
//! calls the services; the fakes of the host tests log the calls. One real implementation, so there is no `dyn`.

use crate::package::provider_rows::RowSource;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::service::ModuleCommitCtx;

/// The registry of what a loaded file publishes (R12-4): the rows of a service file, and the rows of a module's records.
pub trait Registry {
    /// Does the runtime accept a service file with this ABI fingerprint (header word 0x3c)? 0: the file uses neither interface B nor C.
    fn abi_ok(&self, fingerprint: u32) -> bool;
    /// Publish the service row that `init` of record `rec` declared (`None`: it declared none, as every module today): a `ProviderRow` that is resolved
    /// against the part versions this core knows (`E_SVC_ABI` for a newer one).
    unsafe fn add(&mut self, rec: usize, row: Option<RowSource<'_>>, order: Option<u32>) -> i32;
    /// Take everything record `rec` published down (idempotent).
    unsafe fn remove(&mut self, rec: usize);
    /// The bytes of load scratch the module with header table `keys` needs, all services together (`Records::scratch_bytes`); 0 for none.
    unsafe fn module_scratch_bytes(&mut self, keys: &KeysCopy) -> usize;
    /// The `init` of record `rec` is about to run: every service forgets what an earlier module collected (`Records::begin`) and takes its share of `scratch`, the block of
    /// `module_scratch_bytes` for the same `keys`.
    unsafe fn module_begin(&mut self, rec: usize, keys: &KeysCopy, scratch: &mut [u8]);
    /// The services' commit of record `rec` (`Records::commit`): the first refusal is the result.
    unsafe fn module_commit(&mut self, rec: usize, c: &ModuleCommitCtx) -> i32;
}

/// The runtime's own registry: the machine, parameter and page rows of a module's records, and the service row of a service file (`provider_rows.rs`).
pub struct RealRegistry;

impl Registry for RealRegistry {
    fn abi_ok(&self, fingerprint: u32) -> bool {
        fingerprint == 0 || fingerprint == dkrt_abi::service::SVC_ABI
    }
    unsafe fn add(&mut self, rec: usize, row: Option<RowSource<'_>>, order: Option<u32>) -> i32 {
        match row {
            None => dkrt_sdk::OK,
            Some(row) => crate::package::provider_rows::add(rec, row, order),
        }
    }
    unsafe fn remove(&mut self, rec: usize) {
        // the registry rows of a module record first (the service's own `remove` runs over the table with its row in), then the service row
        if rec < dkrt_abi::PROVIDER_BASE {
            #[cfg(test)]
            crate::package::cleanup_tests::registry_remove(rec as u8 + 1);
            #[cfg(not(test))]
            crate::package::registry::remove(rec as u8 + 1);
        }
        crate::package::provider_rows::remove(rec);
    }
    unsafe fn module_scratch_bytes(&mut self, keys: &KeysCopy) -> usize {
        crate::package::handlers::services().module_scratch_bytes(keys)
    }
    unsafe fn module_begin(&mut self, rec: usize, keys: &KeysCopy, scratch: &mut [u8]) {
        crate::package::handlers::services().module_begin(rec, keys, scratch)
    }
    unsafe fn module_commit(&mut self, rec: usize, c: &ModuleCommitCtx) -> i32 {
        crate::package::handlers::services().module_commit(rec, c)
    }
}

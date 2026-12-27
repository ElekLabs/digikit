//! The running services that own parameter values: those whose row has the parameter store part. No service is named.
use core::ffi::c_void;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{ParameterInfo, Row, RowCode, Track};
use dkrt_abi::provider::{ProviderHandle, Status};
use dkrt_abi::service::ServiceTable;
use dkrt_sdk::E_NOT_FOUND;

/// The service table as the store of parameters. A service that is not in it (not loaded, or gone) has no parameters.
pub struct Stores {
    table: ServiceTable,
}

/// One service that owns parameters: its row of the table, not a copy of it.
#[derive(Clone, Copy)]
pub struct Store {
    row: &'static ProviderHandle,
    core: *const c_void,
}

impl Stores {
    /// Over the rows of `table`, whose handles are valid while their service is loaded.
    pub fn new(table: ServiceTable) -> Stores {
        Stores { table }
    }

    /// The services that have parameters, in table order.
    pub fn each(&self) -> impl Iterator<Item = Store> {
        let core = self.table.core;
        self.table
            .rows
            .iter()
            .filter(|row| row.has_parameters())
            .map(move |row| Store { row, core })
    }

    /// The service that owns `id` and its number there. `E_NOT_FOUND` for a parameter of no running service; a service's own refusal (it is busy) when no other one has it.
    pub fn owner_of(&self, id: TargetId) -> Result<(Store, Row), Status> {
        let mut refused = E_NOT_FOUND;
        for store in self.each() {
            // SAFETY: a row of the table: its tables and instance are those of a loaded service
            match unsafe { store.row.parameter_find(self.table.core, id) } {
                Ok(Some(row)) => return Ok((store, row)),
                Ok(None) => {}
                Err(status) => refused = status,
            }
        }
        Err(refused)
    }
}

impl Store {
    /// The `index`th parameter of the service; `None` past the last.
    #[inline(always)]
    pub fn id_at(&self, index: u32) -> Result<Option<TargetId>, Status> {
        // SAFETY: as in `Stores::owner_of`
        unsafe { self.row.parameter_id_at(self.core, index) }
    }

    /// The facts of `row`, written to `out`.
    #[inline(always)]
    pub fn info(&self, row: Row, out: &mut ParameterInfo) -> Result<(), Status> {
        // SAFETY: as in `Stores::owner_of`
        unsafe { self.row.parameter_info(self.core, row, out) }
    }

    /// The firmware's number of the parameter on `track`, or why it has none there.
    #[inline(always)]
    pub fn row_code(&self, row: Row, track: Track) -> Result<RowCode, Status> {
        // SAFETY: as in `Stores::owner_of`; `core` is the table's, which every call of a row gets
        unsafe { self.row.parameter_row_code(self.core, row, track) }
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;

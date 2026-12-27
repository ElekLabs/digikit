//! The running services that own parameter values: those whose row has the parameter store part. No service is named.
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode, Track};
use dkrt_abi::provider::Status;
use dkrt_abi::service::ServiceTable;
use dkrt_sdk::E_NOT_FOUND;

/// The service table as the store of parameters. A service that is not in it (not loaded, or gone) has no parameters.
pub struct Stores {
    table: ServiceTable,
}

impl Stores {
    /// Over the rows of `table`, whose handles are valid while their service is loaded.
    pub fn new(table: ServiceTable) -> Stores {
        Stores { table }
    }

    /// `ParameterStore::row_code` of the service that owns `at`. `E_NOT_FOUND` when no running service holds it (on `track`); a service's own refusal (it is busy) when no
    /// other one has it.
    #[inline(never)]
    pub fn row_code(
        &self,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        let mut refused = E_NOT_FOUND;
        for row in self.table.rows.iter().filter(|row| row.has_parameters()) {
            // SAFETY: a row of the table: its tables and instance are those of a loaded service, and `core` is the table's, which every call of a row gets
            match unsafe { row.parameter_row_code(self.table.core, at, track, range) } {
                Ok(code) => return Ok(code),
                Err(E_NOT_FOUND) => {}
                Err(status) => refused = status,
            }
        }
        Err(refused)
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;

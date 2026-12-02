//! The least runtime a service file declares for the header-table features it uses: [`RegistrationFloor`] holds the facts the packer found in the file and
//! [`RegistrationFloor::runtime`] picks the version. An older runtime refuses the tags and words a newer one wrote, so the file names the runtime that knows them.

use crate::sdkgen::{processor_part_runtime, resident_query_runtime, service_registration_runtime};

/// What the file uses of the header table beyond the base format.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RegistrationFloor {
    /// An export marked as a resident query facet.
    pub query_export: bool,
    /// The file registers record owners, has a callback order, or has an export bound to its service.
    pub registers_service: bool,
    /// The file carries the processor part, a tag an older header parser refuses.
    pub processor_part: bool,
}

impl RegistrationFloor {
    /// The runtime version the file declares for these facts (0: none beyond the table's own): the resident query facet over service registration, and the processor
    /// part over both, because each later feature is a newer runtime.
    pub(crate) fn runtime(&self) -> u32 {
        let registration = if self.query_export {
            resident_query_runtime()
        } else if self.registers_service {
            service_registration_runtime()
        } else {
            0
        };
        if self.processor_part {
            registration.max(processor_part_runtime())
        } else {
            registration
        }
    }
}

#[cfg(test)]
mod tests;

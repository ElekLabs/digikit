//! The least runtime a file declares for the header-table features it uses: [`RegistrationFloor`] holds the facts the packer found in the file (a service file's registration, its
//! processor part, a content module's exports and default bindings) and [`RegistrationFloor::runtime`] picks the version. An older runtime refuses the tags, words and exports a newer one wrote, so the
//! file names the runtime that knows them.

use crate::sdkgen::{
    command_part_runtime, declaration_tables_runtime, declaration_tables_services,
    module_bindings_runtime, module_exports_runtime, processor_part_runtime, resident_query_runtime,
    service_registration_runtime,
};

/// What the file uses of the header table beyond the base format.
#[derive(Clone, Copy, Debug, Default)]
pub struct RegistrationFloor {
    /// An export marked as a resident query facet.
    pub query_export: bool,
    /// The file registers record owners, has a callback order, or has an export bound to its service.
    pub registers_service: bool,
    /// The file carries the processor part, a tag an older header parser refuses.
    pub processor_part: bool,
    /// The file carries the command part (`PART_COMMAND`), a tag an older header parser refuses.
    pub command_part: bool,
    /// The file is a content module and has at least one export (its shortcut tables): an older runtime refuses it.
    pub module_exports: bool,
    /// The file carries the `IDENTITY` entry (tag 21): an older runtime refuses the tag. The entry came with the module exports, in the same release, so it has the same floor.
    pub module_identity: bool,
    /// The file is a content module with default bindings: an older runtime would accept it and not read them.
    pub module_bindings: bool,
    /// The file is a content module with declaration tables: an older runtime would load it and read none of them.
    pub declaration_tables: bool,
}

/// The services a content module's declaration tables require, each at the first version that takes them (an older one would load the module with nothing in it):
/// `machines` for a module that declares a machine, `fx` for one that declares an effect.
pub fn declaration_needs(machines: bool, effects: bool) -> impl Iterator<Item = (&'static str, u32)> {
    let (machines_floor, fx_floor) = declaration_tables_services();
    [
        machines.then_some(("machines", machines_floor)),
        effects.then_some(("fx", fx_floor)),
    ]
    .into_iter()
    .flatten()
}

impl RegistrationFloor {
    /// The runtime version the file declares for these facts (0: none beyond the table's own): the highest of the floors of the facts that hold. The resident query facet
    /// is above service registration, because each later feature is a newer runtime.
    pub fn runtime(&self) -> u32 {
        let registration = if self.query_export {
            resident_query_runtime()
        } else if self.registers_service {
            service_registration_runtime()
        } else {
            0
        };
        let processor = if self.processor_part {
            processor_part_runtime()
        } else {
            0
        };
        let command = if self.command_part {
            command_part_runtime()
        } else {
            0
        };
        let exports = if self.module_exports || self.module_identity {
            module_exports_runtime()
        } else {
            0
        };
        let bindings = if self.module_bindings {
            module_bindings_runtime()
        } else {
            0
        };
        let tables = if self.declaration_tables {
            declaration_tables_runtime()
        } else {
            0
        };
        registration
            .max(tables)
            .max(processor)
            .max(command)
            .max(exports)
            .max(bindings)
    }
}

#[cfg(test)]
mod tests;

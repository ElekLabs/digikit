//! `[[service.record]]` of a service manifest: a record kind the service owns, and what one record of it claims (docs/plans/extensibility.md section 6.1).
//! `patchkit gen` reads it for the kind tables of the generated code and the catalogue; the packer derives the claims of a module from its records. Not the
//! top-level `[[record]]` of a module, which names one record a module emits.

use serde::Deserialize;
use std::collections::BTreeMap;

/// One `[[service.record]]`: the packed kind is (service hash, `kind`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServiceRecord {
    pub name: String,
    /// The kind. The numbers of all services stay different from one another in the generated code, so a kind number alone names its record (a kind local to
    /// its service is a later step: it needs the service in every key of the generated tables).
    pub kind: u16,
    /// The record body in bytes, the 8-byte head included.
    pub len: u32,
    /// What one record claims: units of a pool of this service, by pool name. The packer sums them over the records of a module into its `USES`.
    #[serde(default)]
    pub claims: BTreeMap<String, u32>,
    /// A module emits the record with `dk_record_add` (the typed kinds have their builders).
    #[serde(default)]
    pub generic: bool,
}

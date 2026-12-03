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
    /// The record carries the DSP code of its service: `"voice"` (a module's DSP voices bind to the keys of this kind) or `"fx"` (its DSP effect records match the ids of this
    /// kind). The runtime names no service: it reads the role from the kind the service declares (`KIND_DSP_VOICE`, `KIND_DSP_FX`).
    #[serde(default)]
    pub dsp: Option<DspRole>,
}

/// What a DSP section binds to a record kind (`dsp = "..."` in `[[service.record]]`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DspRole {
    /// The voice records of the section name a key of this kind.
    Voice,
    /// The section has one effect record for each key of this kind, in the table's order.
    Fx,
}

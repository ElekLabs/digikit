//! `[[service.resource]]` of a service manifest (docs/plans/extensibility.md section 6.1): a pool the service owns. Parsed and validated here; `service_pools` lowers it
//! to the `RESOURCES` and `LABELS` items of the header table.

use serde::Deserialize;

/// A number in the manifest or a name that the check resolves: `limit` is a number, `"profile:<key>"`, `"device:<key>"`, `"table:<name>"` or `"init"`; `scale` is a number or `"profile:<key>"`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Quantity {
    Number(u64),
    Text(String),
}

/// How the units of one resource add up.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Aggregate {
    /// The units of all packages add up (the default).
    #[default]
    Sum,
    /// The largest unit counts, times `scale`.
    Max,
}

/// Why a limit is what it is (docs/plans/extensibility.md section 6.3); the `limit_kind` byte of a `RESOURCES` item.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LimitKind {
    /// A number saved in projects, kits or records.
    Format,
    /// DSP voices and time.
    Physical,
    /// Device memory.
    Budget,
    /// A firmware slot count that a shared table or a hook replaces.
    Slots,
}

impl LimitKind {
    /// The byte of the `RESOURCES` item.
    pub fn byte(self) -> u8 {
        match self {
            LimitKind::Format => dkheader::limit_kind::FORMAT,
            LimitKind::Physical => dkheader::limit_kind::PHYSICAL,
            LimitKind::Budget => dkheader::limit_kind::BUDGET,
            LimitKind::Slots => dkheader::limit_kind::SLOTS,
        }
    }
}

/// One `[[service.resource]]`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServiceResource {
    pub name: String,
    /// The capacity: a number, `"profile:<key>"` (a key of `[limits]` or `[digikit]` in `devices/*.toml`, read from the image's profile: for what the image holds),
    /// `"device:<key>"` (the same key, written as a number into the file packed for a device: for what the service itself holds, so that it is right on any image),
    /// `"table:<name>"` (the capacity of a platform table in the flashed
    /// image) or `"init"` (the service declares it in `start`). None: the pool has no limit of its own and draws from another.
    #[serde(default)]
    pub limit: Option<Quantity>,
    /// Why the limit is what it is. Required, except for a pool that draws from `core.dsp_cost` (physical).
    #[serde(default)]
    pub limit_kind: Option<LimitKind>,
    /// The text the menu shows for the pool: 1 to 4 printable ASCII characters (written to `LABELS`).
    #[serde(default)]
    pub label: Option<String>,
    /// What a person calls the pool (Workbench, the module's needs): a few plain words. Required by `patchkit gen` of every service of the repository, with the unit.
    #[serde(default)]
    pub title: Option<String>,
    /// What one unit of the pool is, in the words of a person ("rows", "effects", "bytes"): the catalogue shows it beside the numbers. `patchkit gen` requires it
    /// of every service of the repository.
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub aggregate: Aggregate,
    /// Only with `aggregate = "max"`: the factor of the largest unit.
    #[serde(default)]
    pub scale: Option<Quantity>,
    /// `"core.<name>"` or another resource of the same service: the units also count against it.
    #[serde(default)]
    pub draws_from: Option<String>,
}

/// The resources of the core that a service resource can draw from (section 6.5).
pub const CORE_RESOURCES: [&str; 7] = [
    "modules", "arena", "stage", "dsp_area", "dsp_cost", "store", "settings",
];

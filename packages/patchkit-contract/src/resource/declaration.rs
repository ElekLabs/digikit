//! `Resource`: one `[[service.resource]]` of a service manifest, the one declaration of a limited thing the service owns (docs/plans/extensible-architecture.md
//! section 4.5). Read and checked here; `service_pools` lowers it to the `RESOURCES` and `LABELS` items of the header table.

use crate::resource::aggregate::Aggregate;
use crate::resource::device_limits::DeviceLimits;
use crate::resource::image_table::ImageTable;
use crate::resource::limit::Limit;
use crate::resource::limit_kind::LimitKind;
use serde::Deserialize;

/// The resources of the core that a service resource can draw from (section 6.5).
pub const CORE_RESOURCES: [&str; 7] = [
    "modules", "arena", "stage", "dsp_area", "dsp_cost", "store", "settings",
];

/// One `[[service.resource]]`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub name: String,
    /// The capacity ([`Limit`]). None: the pool has no limit of its own and draws from another.
    #[serde(default)]
    pub limit: Option<Limit>,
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
    /// Only with `aggregate = "max"`: the factor of the largest unit, a number or `"device:NAME"`.
    #[serde(default)]
    pub scale: Option<Limit>,
    /// `"core.<name>"` or another resource of the same service: the units also count against it.
    #[serde(default)]
    pub draws_from: Option<String>,
}

impl Resource {
    /// That `device` has the numbers of the limit and of the scale ([`Limit::require`]).
    pub fn require(&self, device: &DeviceLimits, tables: &[ImageTable]) -> crate::error::Result<()> {
        for limit in [&self.limit, &self.scale].into_iter().flatten() {
            limit.require(device, tables)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
